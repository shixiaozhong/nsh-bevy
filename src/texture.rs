//! The scene retains texture handles by path and usage. Bevy owns background
//! loading and asset lifetimes, including references held by the last valid scene.
use bevy::{
    asset::{LoadState, RenderAssetUsages},
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::{EnvironmentMapLight, GeneratedEnvironmentMapLight, Skybox},
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};
use image::{DynamicImage, ImageReader, Limits};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
pub enum Usage {
    Color,
    Data,
    Panorama,
}

pub fn validate(path: &str, sky: bool) -> Result<(), String> {
    let path = path
        .strip_prefix("asset:/")
        .map(|rest| rest.trim_start_matches('/'))
        .unwrap_or(path);
    let ext = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    if path.len() > 512
        || path.contains([':', '#', '?', '\\', '\0'])
        || path
            .split('/')
            .any(|p| matches!(p, "" | "." | "..") || p.ends_with([' ', '.']))
        || !(matches!(ext.as_str(), "png" | "jpg" | "jpeg") || sky && ext == "hdr")
    {
        return Err(format!("Invalid texture path or format: {path}"));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panorama {
    src: String,
    intensity: f32,
    rotation: f32,
    brightness: f32,
    #[serde(skip)]
    image: Option<Handle<Image>>,
}

impl Panorama {
    pub fn validate(&self) -> Result<(), String> {
        validate(&self.src, true)?;
        if !(0.0..=100_000.).contains(&self.intensity)
            || !(0.0..=100_000.).contains(&self.brightness)
            || !self.rotation.is_finite()
        {
            return Err("Invalid EnvironmentMap illuminance, brightness, or rotation".into());
        }
        Ok(())
    }

    pub fn bind(&mut self, cache: &mut Cache, world: &mut World) -> Result<(), String> {
        self.image = cache.get(world, &self.src, Usage::Panorama)?;
        Ok(())
    }

    pub fn apply(
        world: &mut World,
        camera: Entity,
        previous: &mut Option<Self>,
        next: Option<Self>,
    ) {
        if *previous == next {
            return;
        }
        let mut entity = world.entity_mut(camera);
        if let Some(map) = &next {
            let image = map.image.clone().expect("loaded panorama");
            let rotation = Quat::from_rotation_y(map.rotation);
            if previous.as_ref().is_none_or(|m| m.image != map.image) {
                entity.remove::<EnvironmentMapLight>();
            }
            entity.insert(GeneratedEnvironmentMapLight {
                environment_map: image.clone(),
                intensity: map.intensity,
                rotation,
                ..default()
            });
            if let Some(mut light) = entity.get_mut::<EnvironmentMapLight>() {
                light.intensity = map.intensity;
                light.rotation = rotation;
            }
            if map.brightness > 0. {
                entity.insert(Skybox {
                    image: Some(image),
                    brightness: map.brightness,
                    rotation,
                });
            } else {
                entity.remove::<Skybox>();
            }
        } else {
            entity.remove::<(GeneratedEnvironmentMapLight, EnvironmentMapLight, Skybox)>();
        }
        *previous = next;
    }
}

type Key = (String, Usage);

#[derive(Default)]
pub struct Cache {
    entries: HashMap<Key, Handle<Image>>,
    used: HashSet<Key>,
    waiting: bool,
    limit: Option<usize>,
}

impl Cache {
    pub fn set_limit(&mut self, n: usize) {
        self.limit = Some(n.min(32));
    }
    pub fn begin(&mut self) {
        self.used.clear();
        self.waiting = false;
    }
    pub fn finish(&mut self) -> bool {
        self.entries.retain(|key, _| self.used.contains(key));
        !self.waiting
    }
    pub fn get(
        &mut self,
        world: &mut World,
        path: &str,
        usage: Usage,
    ) -> Result<Option<Handle<Image>>, String> {
        let handle = self.reserve(world, path, usage)?;
        if ready(world, &handle, path)? {
            Ok(Some(handle))
        } else {
            self.waiting = true;
            Ok(None)
        }
    }

    pub fn reserve(
        &mut self,
        world: &World,
        path: &str,
        usage: Usage,
    ) -> Result<Handle<Image>, String> {
        let key = (path.to_owned(), usage);
        self.used.insert(key.clone());
        if self.used.len() > self.limit.unwrap_or(32) {
            return Err(format!(
                "Texture budget exceeded (at most {} textures)",
                self.limit.unwrap_or(32)
            ));
        }
        let server = world.resource::<AssetServer>();
        // A single path may need both linear and sRGB images. Use distinct assets
        // and keep the bounded decoder rather than sharing one path's load settings.
        let handle = self.entries.entry(key).or_insert_with(|| {
            let path = path.to_owned();
            #[cfg(not(target_arch = "wasm32"))]
            {
                server.add_async(async move {
                    std::panic::catch_unwind(|| decode(&path, usage))
                        .unwrap_or_else(|_| Err("Texture decoder exited unexpectedly".into()))
                        .map_err(std::io::Error::other)
                })
            }
            #[cfg(target_arch = "wasm32")]
            {
                server.add_async(WasmSendFuture(async move {
                    load_web(&path, usage).await.map_err(std::io::Error::other)
                }))
            }
        });
        Ok(handle.clone())
    }
}

pub(crate) fn ready(world: &World, handle: &Handle<Image>, path: &str) -> Result<bool, String> {
    match world.resource::<AssetServer>().load_state(handle.id()) {
        LoadState::Loaded => Ok(true),
        LoadState::Loading => Ok(false),
        LoadState::Failed(error) => Err(format!("Failed to load texture {path}: {error}")),
        LoadState::NotLoaded => Err(format!(
            "Failed to load texture {path}: asset not registered"
        )),
    }
}

#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
struct WasmSendFuture<F>(F);

#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
// SAFETY: wasm32 without atomics runs on a single thread; AssetServer::add_async
// requires Send even on single-threaded wasm targets.
unsafe impl<F> Send for WasmSendFuture<F> {}

#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
impl<F: std::future::Future> std::future::Future for WasmSendFuture<F> {
    type Output = F::Output;
    fn poll(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        // SAFETY: structural pin projection of the sole inner future field.
        unsafe { self.map_unchecked_mut(|s| &mut s.0) }.poll(cx)
    }
}

#[cfg(target_arch = "wasm32")]
async fn load_web(path: &str, usage: Usage) -> Result<Image, String> {
    use bevy::asset::io::{AssetReader, Reader, wasm::HttpWasmAssetReader};
    let resolved = crate::model::resolve_path(path);
    let reader = HttpWasmAssetReader::new("/assets");
    let mut stream = reader
        .read(Path::new(resolved))
        .await
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    stream
        .read_to_end(&mut bytes)
        .await
        .map_err(|e| e.to_string())?;
    let cursor = std::io::Cursor::new(bytes);
    let image_reader = match image::ImageFormat::from_path(resolved) {
        Ok(format) => ImageReader::with_format(cursor, format),
        Err(_) => ImageReader::new(cursor)
            .with_guessed_format()
            .map_err(|e| e.to_string())?,
    };
    decode_reader(image_reader, usage)
}

#[cfg(not(target_arch = "wasm32"))]
fn decode(path: &str, usage: Usage) -> Result<Image, String> {
    let resolved = crate::model::resolve_path(path);
    let root = Path::new("assets")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let file = root
        .join(resolved)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !file.starts_with(root) || !file.is_file() {
        return Err("Texture path is outside assets or not a file".into());
    }
    let reader = ImageReader::open(file).map_err(|e| e.to_string())?;
    decode_reader(reader, usage)
}

fn decode_reader<R: std::io::BufRead + std::io::Seek>(
    mut reader: ImageReader<R>,
    usage: Usage,
) -> Result<Image, String> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().map_err(|e| e.to_string())?;
    if usage == Usage::Panorama {
        return panorama(decoded);
    }
    let mut image = Image::from_dynamic(
        DynamicImage::ImageRgba8(decoded.into_rgba8()),
        usage == Usage::Color,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    Ok(image)
}

fn panorama(source: DynamicImage) -> Result<Image, String> {
    let (w, h) = (source.width(), source.height());
    if w != 2 * h || h < 32 {
        return Err(
            "EnvironmentMap requires a 2:1 equirectangular panorama of at least 64x32".into(),
        );
    }
    let linear = matches!(
        source,
        DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_)
    );
    let mut pixels = source.into_rgb32f();
    for c in pixels.as_mut().iter_mut() {
        if !c.is_finite() {
            return Err("EnvironmentMap contains invalid pixels".into());
        }
        *c = if linear {
            c.clamp(0., 65504.)
        } else {
            Srgba::gamma_function(*c)
        };
    }
    let size = (w / 4).next_power_of_two().clamp(64, 512);
    let mut data = Vec::with_capacity((size * size * 48) as usize);
    let sample = |x: i32, y: i32| {
        Vec3::from(
            pixels
                .get_pixel(
                    x.rem_euclid(w as i32) as u32,
                    y.clamp(0, h as i32 - 1) as u32,
                )
                .0,
        )
    };
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let u = (x as f32 + 0.5) * 2. / size as f32 - 1.;
                let v = (y as f32 + 0.5) * 2. / size as f32 - 1.;
                // WebGPU cube face order +X, -X, +Y, -Y, +Z, -Z.
                let dir = Vec3::from(match face {
                    0 => [1., -v, -u],
                    1 => [-1., -v, u],
                    2 => [u, 1., v],
                    3 => [u, -1., -v],
                    4 => [u, -v, 1.],
                    _ => [-u, -v, -1.],
                })
                .normalize();
                let s = (dir.z.atan2(dir.x) / std::f32::consts::TAU + 0.5) * w as f32 - 0.5;
                let t = (0.5 - dir.y.asin() / std::f32::consts::PI) * h as f32 - 0.5;
                let (i, j) = (s.floor() as i32, t.floor() as i32);
                let row = |y| sample(i, y).lerp(sample(i + 1, y), s - i as f32);
                let color = row(j).lerp(row(j + 1), t - j as f32);
                for value in [color.x, color.y, color.z, 1.] {
                    data.extend(half::f16::from_f32(value).to_le_bytes());
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::default(),
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricts_paths_and_formats() {
        for path in [
            "../tile.png",
            "d:/tile.jpg",
            "a\\b.png",
            "/a.png",
            "a/../b.png",
            "a.png#foo",
            "a.hdr",
            "a.webp",
        ] {
            assert!(validate(path, false).is_err(), "{path}");
        }
        assert!(validate("images/texture_01.PNG", false).is_ok());
        assert!(validate("light.hdr", true).is_ok());
        assert!(validate("asset:/assets/weave.png", false).is_ok());
        assert!(validate("asset:/assets/softbox.hdr", true).is_ok());
        assert!(validate("asset:/../weave.png", false).is_err());
    }
    #[test]
    fn cache_reuses_color_but_separates_data_and_releases_unused_maps() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let mut cache = Cache::default();
        let path = "tile.png";
        for usage in [Usage::Color, Usage::Data] {
            let handle = app.world().resource::<AssetServer>().add(Image::default());
            cache.entries.insert((path.into(), usage), handle);
        }
        app.update();
        let world = app.world_mut();
        cache.begin();
        let color = cache.get(world, path, Usage::Color).unwrap().unwrap();
        let data = cache.get(world, path, Usage::Data).unwrap().unwrap();
        assert_ne!(color, data);
        assert!(cache.finish());
        cache.begin();
        assert_eq!(cache.get(world, path, Usage::Color).unwrap(), Some(color));
        assert!(cache.finish());
        assert_eq!(cache.entries.len(), 1);
        cache.begin();
        assert!(cache.finish());
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn failed_async_texture_does_not_block_the_next_scene() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let mut cache = Cache::default();
        let path = "missing/nsh-bevy-test.png";
        let mut preload: crate::preload::Preload =
            serde_json::from_value(serde_json::json!({"id":1, "src":path, "kind":"color"}))
                .unwrap();
        cache.begin();
        preload.bind(&mut cache, app.world()).unwrap();
        assert!(
            cache.finish(),
            "preloading must not delay the current scene"
        );
        let start = std::time::Instant::now();
        loop {
            cache.begin();
            match cache.get(app.world_mut(), path, Usage::Color) {
                Ok(None) => assert!(!cache.finish()),
                Ok(Some(_)) => panic!("unexpected texture"),
                Err(error) => {
                    assert!(error.contains(path));
                    break;
                }
            }
            assert!(start.elapsed().as_secs() < 5, "texture load did not finish");
            app.update();
            std::thread::yield_now();
        }
        let mut events = Vec::new();
        assert!(!preload.poll(app.world(), &mut events));
        assert!(!preload.poll(app.world(), &mut events));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["state"], "error");
        assert!(events[0]["error"].as_str().unwrap().contains(path));
        cache.begin();
        assert!(cache.finish());
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn panorama_keeps_hdr_radiance_in_six_square_faces() {
        let source = image::Rgb32FImage::from_pixel(64, 32, image::Rgb([3.5, 1., 0.5]));
        let image = panorama(DynamicImage::ImageRgb32F(source)).unwrap();
        let desc = image.texture_descriptor;
        assert_eq!(desc.size.depth_or_array_layers, 6);
        assert_eq!(desc.size.width, desc.size.height);
        assert_eq!(desc.format, TextureFormat::Rgba16Float);
        let bytes = image.data.unwrap();
        assert_eq!(half::f16::from_le_bytes([bytes[0], bytes[1]]).to_f32(), 3.5);
        assert!(panorama(DynamicImage::new_rgb8(32, 32)).is_err());
    }
}
