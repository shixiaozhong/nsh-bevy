//! A per-canvas cache. File decoding and panorama conversion stay off the
//! render thread. Only the current scene may promote results to Bevy assets.
use bevy::{
    asset::RenderAssetUsages,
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
    sync::{Arc, Mutex, Weak, mpsc},
};

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
pub enum Usage {
    Color,
    Data,
    Panorama,
}

pub fn validate(path: &str, sky: bool) -> Result<(), String> {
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
        return Err(format!("纹理路径或格式无效：{path}"));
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
            return Err("EnvironmentMap 光照、背景亮度或旋转无效".into());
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
type ResultSlot = Mutex<Option<Result<Image, String>>>;
struct Job {
    key: Key,
    slot: Weak<ResultSlot>,
}
enum Entry {
    Loading(Arc<ResultSlot>),
    Ready(Handle<Image>),
}

#[derive(Default)]
pub struct Cache {
    worker: Option<mpsc::SyncSender<Job>>,
    entries: HashMap<Key, Entry>,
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
        let key = (path.to_owned(), usage);
        self.used.insert(key.clone());
        if self.used.len() > self.limit.unwrap_or(32) {
            return Err(format!(
                "超出纹理预算，最多 {} 张",
                self.limit.unwrap_or(32)
            ));
        }
        if !self.entries.contains_key(&key) {
            if self.worker.is_none() {
                let (tx, rx) = mpsc::sync_channel::<Job>(32);
                std::thread::Builder::new()
                    .name("nsh-bevy-textures".into())
                    .spawn(move || {
                        for job in rx {
                            let Some(slot) = job.slot.upgrade() else {
                                continue;
                            };
                            let (path, usage) = job.key;
                            let result = std::panic::catch_unwind(|| decode(&path, usage))
                                .unwrap_or_else(|_| Err("解码器异常退出".into()))
                                .map_err(|e| format!("纹理加载失败 {path}：{e}"));
                            *slot.lock().unwrap() = Some(result);
                        }
                    })
                    .map_err(|e| e.to_string())?;
                self.worker = Some(tx);
            }
            let slot = Arc::default();
            let job = Job {
                key: key.clone(),
                slot: Arc::downgrade(&slot),
            };
            match self.worker.as_ref().unwrap().try_send(job) {
                Ok(()) => {}
                // A newer scene can supersede queued work. Retry without blocking the renderer.
                Err(mpsc::TrySendError::Full(_)) => {
                    self.waiting = true;
                    return Ok(None);
                }
                Err(mpsc::TrySendError::Disconnected(_)) => return Err("纹理加载线程已退出".into()),
            }
            self.entries.insert(key.clone(), Entry::Loading(slot));
        }
        let entry = self.entries.get_mut(&key).unwrap();
        if let Entry::Loading(slot) = entry {
            let Some(result) = slot.lock().unwrap().take() else {
                self.waiting = true;
                return Ok(None);
            };
            match result {
                Ok(image) => {
                    *entry = Entry::Ready(world.resource_mut::<Assets<Image>>().add(image))
                }
                Err(e) => {
                    self.entries.remove(&key);
                    return Err(e);
                }
            }
        }
        match entry {
            Entry::Ready(handle) => Ok(Some(handle.clone())),
            _ => unreachable!(),
        }
    }
}

fn decode(path: &str, usage: Usage) -> Result<Image, String> {
    let root = Path::new("assets")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let file = root.join(path).canonicalize().map_err(|e| e.to_string())?;
    if !file.starts_with(root) || !file.is_file() {
        return Err("路径超出 assets 或不是文件".into());
    }
    let mut reader = ImageReader::open(file).map_err(|e| e.to_string())?;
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
        return Err("环境贴图需要 2:1 等距柱状全景图，至少 64 × 32".into());
    }
    let linear = matches!(
        source,
        DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_)
    );
    let mut pixels = source.into_rgb32f();
    for c in pixels.as_mut().iter_mut() {
        if !c.is_finite() {
            return Err("环境贴图含无效像素".into());
        }
        *c = if linear {
            c.clamp(0., 65504.)
        } else if *c <= 0.04045 {
            *c / 12.92
        } else {
            ((*c + 0.055) / 1.055).powf(2.4)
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
        assert!(validate("images/纹理.PNG", false).is_ok());
        assert!(validate("light.hdr", true).is_ok());
    }
    #[test]
    fn cache_reuses_color_but_separates_data_and_releases_unused_maps() {
        let mut world = World::default();
        world.init_resource::<Assets<Image>>();
        let mut cache = Cache::default();
        let path = "tile.png";
        for usage in [Usage::Color, Usage::Data] {
            let slot = Mutex::new(Some(Ok(Image::default())));
            cache
                .entries
                .insert((path.into(), usage), Entry::Loading(Arc::new(slot)));
        }
        cache.begin();
        let color = cache.get(&mut world, path, Usage::Color).unwrap().unwrap();
        let data = cache.get(&mut world, path, Usage::Data).unwrap().unwrap();
        assert_ne!(color, data);
        assert!(cache.finish());
        cache.begin();
        assert_eq!(
            cache.get(&mut world, path, Usage::Color).unwrap(),
            Some(color)
        );
        assert!(cache.finish());
        assert_eq!(cache.entries.len(), 1);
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
