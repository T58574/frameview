# ADR 0001: GUI and Rendering Stack

To achieve instant response times, zero WebView overhead, direct GPU texture sharing for GStreamer video playback, and custom compute passes for HDR tone mapping and gigapixel tile rendering, we chose `winit` + `wgpu` + `egui` over WebView or declarative UI frameworks. Egui allows immediate-mode control over rendering passes while WGPU provides native DirectX 12/DirectX 11 swapchain interoperability on Windows.
