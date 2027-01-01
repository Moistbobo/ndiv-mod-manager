//! Which graphics API the window and the contact sheets of `ndivmm-cli` are drawn with.

use eframe::wgpu::{self, Backends, DeviceType};

/// DirectX 12 alone on a Windows PC whose graphics hardware has it, otherwise `None` to leave the
/// default. Some Vulkan drivers crash the program as it starts (Intel's `igvk64.dll`), which cannot
/// be caught, so Vulkan must not be loaded at all. Also `None` when `WGPU_BACKEND` is set, so the
/// caller's instance descriptor must read it.
pub fn preferred_backends() -> Option<Backends> {
    if !cfg!(windows) || Backends::from_env().is_some() {
        return None;
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(Backends::DX12));
    only_dx12(adapters.iter().map(|a| a.get_info().device_type))
}

/// Windows always lists a software DirectX 12 adapter, which is no reason to give up a real one on
/// another API.
fn only_dx12(mut dx12_adapters: impl Iterator<Item = DeviceType>) -> Option<Backends> {
    dx12_adapters
        .any(|kind| kind != DeviceType::Cpu)
        .then_some(Backends::DX12)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_hardware_with_directx_12_is_drawn_with_it() {
        let adapters = [DeviceType::IntegratedGpu, DeviceType::Cpu];
        assert_eq!(only_dx12(adapters.into_iter()), Some(Backends::DX12));
    }

    #[test]
    fn the_software_adapter_alone_leaves_the_other_apis() {
        assert_eq!(only_dx12([DeviceType::Cpu].into_iter()), None);
        assert_eq!(only_dx12(std::iter::empty()), None);
    }
}
