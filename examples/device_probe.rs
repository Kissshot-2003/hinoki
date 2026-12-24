//! Probe: can wgpu request a device on each backend/adapter here?
fn main() {
    let which = std::env::args().nth(1).unwrap_or_else(|| "vulkan".into());
    let backends = match which.as_str() {
        "dx12" => wgpu::Backends::DX12,
        "gl" => wgpu::Backends::GL,
        _ => wgpu::Backends::VULKAN,
    };
    let desc = wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    };
    let instance = wgpu::Instance::new(desc);
    let adapters = pollster::block_on(instance.enumerate_adapters(backends));
    eprintln!("adapters: {}", adapters.len());
    for a in &adapters {
        let info = a.get_info();
        eprintln!(
            "- {:?} {:?} {:?} dual={}",
            info.name,
            info.backend,
            info.device_type,
            a.features().contains(wgpu::Features::DUAL_SOURCE_BLENDING)
        );
    }
    let Some(adapter) = adapters
        .into_iter()
        .max_by_key(|a| match a.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => 0,
            wgpu::DeviceType::IntegratedGpu => 1,
            _ => 2,
        })
    else {
        eprintln!("no adapter");
        return;
    };
    let info = adapter.get_info();
    eprintln!(
        "requesting device on {} ({:?}) dual={} ...",
        info.name,
        info.device_type,
        adapter
            .features()
            .contains(wgpu::Features::DUAL_SOURCE_BLENDING)
    );
    pollster::block_on(async {
        let r = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await;
        eprintln!(
            "request_device returned: {:?}",
            r.map(|_| "ok").map_err(|e| e.to_string())
        );
    });
}
