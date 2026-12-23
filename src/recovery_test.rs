//! Standalone device recovery test. The test owns both offscreen devices.
//! Never destroy the borrowed NSH device in the renderer itself.
use crate::renderer::Scene;
use nsh_gpu::{GpuContext, GpuEvent, GpuFrame, GpuFrameParts, GpuRenderer, wgpu};
use serde_json::json;
use std::time::Duration;

const EXTENT: wgpu::Extent3d = wgpu::Extent3d {
    width: 128,
    height: 128,
    depth_or_array_layers: 1,
};
struct Host {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    texture: wgpu::Texture,
}

impl Host {
    fn new() -> Self {
        #[cfg(target_os = "windows")]
        let backends = wgpu::Backends::DX12;
        #[cfg(not(target_os = "windows"))]
        let backends = wgpu::Backends::PRIMARY;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            flags: wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let mut features = adapter.features() - wgpu::Features::all_experimental_mask();
        features.remove(wgpu::Features::MAPPABLE_PRIMARY_BUFFERS);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: features,
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .unwrap();
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("recovery test"),
            size: EXTENT,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            instance,
            adapter,
            device,
            queue,
            texture,
        }
    }
    fn draw(&self, scene: &mut Scene, generation: u32) -> Vec<u8> {
        let view = self.texture.create_view(&Default::default());
        let mut events = Vec::new();
        for _ in 0..8 {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            scene.render(&mut GpuFrame::new(GpuFrameParts::new(
                &self.device,
                &self.queue,
                &view,
                self.texture.format(),
                (128, 128),
                1.,
                Duration::ZERO,
                &mut encoder,
                &mut events,
            )));
            self.queue.submit([encoder.finish()]);
            if !scene.animating() {
                break;
            }
        }
        assert!(
            events.iter().any(|e: &GpuEvent| &*e.name == "lifecycle"
                && e.data["state"] == "ready"
                && e.data["generation"] == generation),
            "{events:?}"
        );
        assert!(!events.iter().any(|e| &*e.name == "fault"), "{events:?}");
        let pixels = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 128 * 512,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &pixels,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(512),
                    rows_per_image: None,
                },
            },
            EXTENT,
        );
        self.queue.submit([encoder.finish()]);
        pixels
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let bytes = pixels.slice(..).get_mapped_range().unwrap().to_vec();
        assert!(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p.as_slice() != &bytes[0..4])
                .count()
                > 40,
            "empty frame"
        );
        bytes
    }
}

#[test]
#[ignore = "requires Windows DX12 and two test-owned wgpu devices"]
fn dx12_recovery() {
    let old = Host::new();
    let canvas = |color: &str| {
        let mut scene = Scene::default();
        scene.prepare(
            &GpuContext::new(&old.device, &old.queue).with_origin(&old.adapter, &old.instance),
        );
        let patch = json!({
            "revision":1,"base":0,"removed":[],
            "changed":[{"key":1,"node":{
                "type":"solid","id":1,"shape":"box","local":{},"size":[2,2,2],
                "material":{"color":color,"metalness":0,"roughness":0.55,"opacity":1}
            }}]
        });
        scene.set_prop("scene", Some(&patch));
        scene
    };
    let mut left = canvas("#2288ff");
    let mut right = canvas("#ff6633");
    let a = old.draw(&mut left, 1);
    let b = old.draw(&mut right, 1);
    assert_ne!(a, b);
    // A validation error while rendering the first view must not be routed
    // to the most recently created (right) view.
    {
        let _active = left.connection.as_ref().unwrap().activate();
        let _bad = old.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("intentional invalid usage in isolated test"),
            size: 32,
            usage: wgpu::BufferUsages::empty(),
            mapped_at_creation: false,
        });
    }
    assert!(right.connection.as_ref().unwrap().failure().is_none());
    let view = old.texture.create_view(&Default::default());
    let mut encoder = old.device.create_command_encoder(&Default::default());
    let mut events = Vec::new();
    {
        let mut frame = GpuFrame::new(GpuFrameParts::new(
            &old.device,
            &old.queue,
            &view,
            old.texture.format(),
            (128, 128),
            1.,
            Duration::ZERO,
            &mut encoder,
            &mut events,
        ));
        left.render(&mut frame);
        left.render(&mut frame);
    }
    assert_eq!(events.len(), 2, "report each fault once: {events:?}");
    assert_eq!(events[0].data["state"], "failed");
    assert!(!left.animating());
    left.set_prop("recover", Some(&json!(1)));
    assert!(
        a == old.draw(&mut left, 2),
        "manual rebuild changed the image"
    );

    // Use a frame acquired before destruction. No new commands or submissions
    // are made on the lost device. Simulate NSH delivering its last callback.
    old.device.destroy();
    let _ = old.device.poll(wgpu::PollType::wait_indefinitely());
    for scene in [&mut left, &mut right] {
        events.clear();
        scene.render(&mut GpuFrame::new(GpuFrameParts::new(
            &old.device,
            &old.queue,
            &view,
            old.texture.format(),
            (128, 128),
            1.,
            Duration::ZERO,
            &mut encoder,
            &mut events,
        )));
        assert_eq!(events[0].data["state"], "deviceLost");
        assert!(!scene.animating());
    }
    let next = Host::new();
    assert!(a == next.draw(&mut left, 3), "left image changed");
    assert!(b == next.draw(&mut right, 2), "right image changed");
}
