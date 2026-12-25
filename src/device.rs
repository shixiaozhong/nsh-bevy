//! Bevy installs per-world callbacks even on a borrowed device. Rebind them
//! after each RenderPlugin::finish so the last canvas cannot own all errors.
use nsh_gpu::{GpuContext, GpuWaker, wgpu};
use std::{
    cell::RefCell,
    sync::{Arc, Mutex, OnceLock, Weak},
};

#[derive(Default)]
struct Signals {
    lost: OnceLock<String>,
    listeners: Mutex<Vec<Weak<Inbox>>>,
}

struct Inbox {
    wake: GpuWaker,
    failure: OnceLock<String>,
}

impl Signals {
    fn subscribe(&self, wake: GpuWaker) -> Arc<Inbox> {
        let view = Arc::new(Inbox {
            wake,
            failure: OnceLock::new(),
        });
        let mut listeners = self.listeners.lock().unwrap();
        listeners.retain(|v| v.strong_count() > 0);
        listeners.push(Arc::downgrade(&view));
        view
    }

    fn lost(&self, message: String) {
        if self.lost.set(message).is_ok() {
            let views: Vec<_> = self
                .listeners
                .lock()
                .unwrap()
                .iter()
                .filter_map(Weak::upgrade)
                .collect();
            for view in views {
                view.wake.wake();
            }
        }
    }
}

// NSH renders views serially. Only assign synchronous errors to the view
// currently submitting on this thread and device. Unattributed errors are logged.
thread_local! {
    static CURRENT: RefCell<Option<(Weak<Signals>,Weak<Inbox>)>> = const { RefCell::new(None) };
}
pub struct Active;
impl Drop for Active {
    fn drop(&mut self) {
        CURRENT.with(|v| v.take());
    }
}

struct Shared {
    device: wgpu::Device,
    signals: Arc<Signals>,
}

pub struct Connection {
    shared: Arc<Shared>,
    inbox: Arc<Inbox>,
}

// wgpu-core IDs are scoped to the Instance. Two successive hosts can
// allocate the same ID, even when the old device is still alive.
#[cfg(not(target_arch = "wasm32"))]
fn same_hal<A: wgpu::hal::Api>(a: &wgpu::Device, b: &wgpu::Device) -> Option<bool> {
    // SAFETY: only compare object identity while both HAL guards are held.
    // Neither the raw address nor a backend resource escapes this call.
    unsafe {
        match (a.as_hal::<A>(), b.as_hal::<A>()) {
            (Some(a), Some(b)) => Some(std::ptr::eq(&*a, &*b)),
            (None, None) => None,
            _ => Some(false),
        }
    }
}

pub(crate) fn same_device(a: &wgpu::Device, b: &wgpu::Device) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        a == b
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if a != b {
            return false;
        }
        match a.adapter_info().backend {
            #[cfg(target_os = "windows")]
            wgpu::Backend::Dx12 => same_hal::<wgpu::hal::api::Dx12>(a, b).unwrap_or(true),
            #[cfg(target_vendor = "apple")]
            wgpu::Backend::Metal => same_hal::<wgpu::hal::api::Metal>(a, b).unwrap_or(true),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            wgpu::Backend::Vulkan => same_hal::<wgpu::hal::api::Vulkan>(a, b).unwrap_or(true),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            wgpu::Backend::Gl => same_hal::<wgpu::hal::api::Gles>(a, b).unwrap_or(true),
            _ => true,
        }
    }
}

impl Connection {
    pub fn new(cx: &GpuContext) -> Self {
        static DEVICES: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());
        let mut devices = DEVICES.lock().unwrap();
        devices.retain(|d| d.strong_count() > 0);
        let shared = devices
            .iter()
            .filter_map(Weak::upgrade)
            .find(|d| same_device(&d.device, cx.device()))
            .unwrap_or_else(|| {
                let shared = Arc::new(Shared {
                    device: cx.device().clone(),
                    signals: Arc::default(),
                });
                devices.push(Arc::downgrade(&shared));
                shared
            });
        let inbox = shared.signals.subscribe(cx.waker());
        Self { shared, inbox }
    }

    pub fn matches(&self, device: &wgpu::Device) -> bool {
        same_device(&self.shared.device, device)
    }
    pub fn lost(&self) -> Option<&String> {
        self.shared.signals.lost.get()
    }
    pub fn failure(&self) -> Option<&String> {
        self.inbox.failure.get()
    }
    pub fn activate(&self) -> Active {
        CURRENT.with(|v| {
            v.replace(Some((
                Arc::downgrade(&self.shared.signals),
                Arc::downgrade(&self.inbox),
            )))
        });
        Active
    }

    pub fn install(&self) {
        // Callbacks must not own a strong device reference or a live view.
        let signals = self.shared.signals.clone();
        self.shared
            .device
            .set_device_lost_callback(move |reason, detail| {
                let message = format!("GPU device lost ({reason:?}) {detail}");
                log::error!("{message}");
                signals.lost(message);
            });
        let signals = Arc::downgrade(&self.shared.signals);
        self.shared
            .device
            .on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
                log::error!("NSH GPU: {e}");
                CURRENT.with(|current| {
                    let current = current.borrow();
                    if let Some((group, view)) = current.as_ref()
                        && group.ptr_eq(&signals)
                        && let Some(view) = view.upgrade()
                        && view
                            .failure
                            .set(format!("GPU rendering failed: {e}"))
                            .is_ok()
                    {
                        view.wake.wake();
                    }
                });
            }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[test]
    fn wakes_only_live_views_of_one_device_once() {
        let signals = Signals::default();
        let count = Arc::new(AtomicUsize::new(0));
        let subscribe = |s: &Signals| {
            let n = count.clone();
            s.subscribe(GpuWaker::new(move || {
                n.fetch_add(1, Ordering::Relaxed);
            }))
        };
        let _a = subscribe(&signals);
        let _b = subscribe(&signals);
        let other = Signals::default();
        let _c = subscribe(&other);
        drop(subscribe(&signals));
        signals.lost("lost".into());
        signals.lost("again".into());
        assert_eq!(count.load(Ordering::Relaxed), 2);
        assert!(other.lost.get().is_none());
    }
}
