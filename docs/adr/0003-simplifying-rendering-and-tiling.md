# ADR 0003: Simplifying Rendering and Tiling Pipelines

Custom FP16 DXGI swapchain HDR display tone-mapping shaders and the multi-resolution gigapixel tiled pyramid engine were eliminated from the requirements to avoid over-engineering. High-resolution raster images are decoded and scaled directly to display dimensions with memory safety checks, rendering to standard sRGB swapchains. Fast adjacent-image preloading in background threads is retained for instantaneous single-viewer navigation.
