use crate::RenderError;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// The graphics card. The window hands over its own; tests and export without a window open one here.
#[derive(Debug, Clone)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Name and driver, for the log.
    pub name: String,
}

/// Kept to the end: drivers may fall over when they are loaded and let go of again by several threads at once.
static WITHOUT_WINDOW: OnceLock<wgpu::Instance> = OnceLock::new();

impl Gpu {
    pub fn without_window() -> Result<Self, RenderError> {
        let none = |e: &dyn std::fmt::Display| RenderError::NoGraphicsCard(e.to_string());
        let instance = WITHOUT_WINDOW.get_or_init(|| {
            // Not OpenGL: just being asked what it has, it falls over when several threads ask at once.
            wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::PRIMARY,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            })
        });
        let wanted = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = pollster::block_on(instance.request_adapter(&wanted)).map_err(|e| none(&e))?;
        let info = adapter.get_info();
        let describe = Self::wanted(&adapter);
        let (device, queue) = pollster::block_on(adapter.request_device(&describe)).map_err(|e| none(&e))?;
        Ok(Self { device, queue, name: format!("{} ({} {})", info.name, info.driver, info.driver_info) })
    }

    /// Everything the card can hold, and what the engine makes use of when it is there. Also for the window's own.
    pub fn wanted(card: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
        wgpu::DeviceDescriptor {
            required_limits: card.limits(),
            required_features: card.features() & wgpu::Features::FLOAT32_BLENDABLE,
            ..Default::default()
        }
    }

    /// Waits for something the card was asked. `None`: it has stopped, and will never say. It is asked again and again
    /// instead of waking us itself, because that holds the window back too.
    pub(crate) fn answer<T>(&self, answer: &Receiver<T>) -> Option<T> {
        while self.device.poll(wgpu::PollType::Poll).is_ok() {
            match answer.try_recv() {
                Ok(answer) => return Some(answer),
                Err(TryRecvError::Disconnected) => return None,
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_micros(300)),
            }
        }
        None
    }

    /// The longest side a picture can have on this card.
    pub(crate) fn longest_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }
}
