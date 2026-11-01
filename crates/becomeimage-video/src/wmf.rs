//! Windows Media Foundation video decoding driver.

#[cfg(windows)]
pub mod imp {
    use std::path::Path;
    use std::time::Duration;
    use windows::core::HSTRING;
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED,
    };
    use windows::Win32::Media::MediaFoundation::{
        IMFSourceReader, IMFSample,
        MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromURL,
        MFShutdown, MFStartup,
        MFMediaType_Video, MFVideoFormat_RGB32,
        MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
        MF_PD_DURATION, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
        MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READER_ALL_STREAMS,
        MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READER_MEDIASOURCE,
        MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,
        MFSTARTUP_NOSOCKET, MF_VERSION,
    };

    use crate::fallback::DecoderBackend;
    use crate::pipeline::{DEFAULT_FRAME_DURATION, DEFAULT_FRAME_HEIGHT, DEFAULT_FRAME_WIDTH, VideoDecoderDriver, VideoFrame};

    /// Hardware-accelerated Windows Media Foundation video decoder driver.
    pub struct WindowsMediaFoundationDriver {
        reader: IMFSourceReader,
        current_backend: DecoderBackend,
        width: u32,
        height: u32,
        stride: i32,
        total_duration: Option<Duration>,
        current_position: Duration,
        frame_duration: Duration,
    }

    // Safety: IMFSourceReader is an MTA free-threaded COM object, exclusively owned by the worker thread.
    unsafe impl Send for WindowsMediaFoundationDriver {}

    impl WindowsMediaFoundationDriver {
        /// Opens a video file via Windows Media Foundation Source Reader.
        pub fn open(path: &Path) -> Result<Self, String> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let _ = MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET);

                // Configure attributes for DXVA / D3D11 hardware acceleration & video processing
                let mut attributes = None;
                if MFCreateAttributes(&mut attributes, 2).is_ok()
                    && let Some(ref attr) = attributes
                {
                    let _ = attr.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
                    let _ = attr.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
                }

                let url_str = path.to_string_lossy();
                let url = HSTRING::from(url_str.as_ref());

                let reader = MFCreateSourceReaderFromURL(&url, attributes.as_ref())
                    .map_err(|e| format!("Failed to create IMFSourceReader from URL: {e}"))?;

                // Deselect all streams and select first video stream
                let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
                reader
                    .SetStreamSelection(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, true)
                    .map_err(|e| format!("Failed to select first video stream: {e}"))?;

                // Configure output type to uncompressed RGB32
                let media_type = MFCreateMediaType()
                    .map_err(|e| format!("Failed to create media type: {e}"))?;
                media_type
                    .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                    .map_err(|e| format!("Failed to set major type video: {e}"))?;
                media_type
                    .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                    .map_err(|e| format!("Failed to set subtype RGB32: {e}"))?;

                reader
                    .SetCurrentMediaType(
                        MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                        None,
                        &media_type,
                    )
                    .map_err(|e| format!("Failed to set output media type RGB32: {e}"))?;

                // Query negotiated dimensions and stride
                let cur_type = reader
                    .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
                    .map_err(|e| format!("Failed to get current media type: {e}"))?;

                let (width, height) = match cur_type.GetUINT64(&MF_MT_FRAME_SIZE) {
                    Ok(val) => {
                        let w = (val >> 32) as u32;
                        let h = (val & 0xFFFF_FFFF) as u32;
                        if w > 0 && h > 0 {
                            (w, h)
                        } else {
                            (DEFAULT_FRAME_WIDTH, DEFAULT_FRAME_HEIGHT)
                        }
                    }
                    Err(_) => (DEFAULT_FRAME_WIDTH, DEFAULT_FRAME_HEIGHT),
                };

                let stride = cur_type
                    .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                    .map(|s| s as i32)
                    .unwrap_or(width as i32 * 4);

                // Query total presentation duration
                let total_duration = reader
                    .GetPresentationAttribute(
                        MF_SOURCE_READER_MEDIASOURCE.0 as u32,
                        &MF_PD_DURATION,
                    )
                    .ok()
                    .and_then(|var| {
                        u64::try_from(&var)
                            .or_else(|_| i64::try_from(&var).map(|v| v.max(0) as u64))
                            .ok()
                    })
                    .map(|hns| Duration::from_nanos(hns * 100));

                Ok(Self {
                    reader,
                    current_backend: DecoderBackend::D3D11,
                    width,
                    height,
                    stride,
                    total_duration,
                    current_position: Duration::ZERO,
                    frame_duration: DEFAULT_FRAME_DURATION,
                })
            }
        }
    }

    impl VideoDecoderDriver for WindowsMediaFoundationDriver {
        fn init(&mut self, backend: DecoderBackend) -> Result<(), String> {
            self.current_backend = backend;
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            Ok(())
        }

        fn decode_next_frame(&mut self) -> Result<Option<VideoFrame>, String> {
            loop {
                let mut flags = 0u32;
                let mut timestamp_hns = 0i64;
                let mut sample_opt: Option<IMFSample> = None;

                let hr = unsafe {
                    self.reader.ReadSample(
                        MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                        0,
                        None,
                        Some(&mut flags),
                        Some(&mut timestamp_hns),
                        Some(&mut sample_opt),
                    )
                };

                if let Err(e) = hr {
                    return Err(format!("ReadSample error: {e}"));
                }

                if (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                    return Ok(None);
                }

                if let Some(sample) = sample_opt {
                    let buffer = unsafe {
                        sample
                            .ConvertToContiguousBuffer()
                            .map_err(|e| format!("ConvertToContiguousBuffer error: {e}"))?
                    };

                    let mut ptr = std::ptr::null_mut();
                    let mut len = 0u32;
                    unsafe {
                        buffer
                            .Lock(&mut ptr, None, Some(&mut len))
                            .map_err(|e| format!("Buffer Lock error: {e}"))?;
                    }

                    let slice = unsafe { std::slice::from_raw_parts(ptr, len as usize) };

                    let width = self.width as usize;
                    let height = self.height as usize;
                    let stride = self.stride.unsigned_abs() as usize;
                    let is_bottom_up = self.stride < 0;

                    let mut rgba = vec![0u8; width * height * 4];

                    for y in 0..height {
                        let src_row = if is_bottom_up { height - 1 - y } else { y };
                        let src_start = src_row * stride;
                        let dst_start = y * width * 4;

                        if src_start + width * 4 <= slice.len() {
                            for x in 0..width {
                                let s = src_start + x * 4;
                                let d = dst_start + x * 4;
                                let b = slice[s];
                                let g = slice[s + 1];
                                let r = slice[s + 2];
                                rgba[d] = r;
                                rgba[d + 1] = g;
                                rgba[d + 2] = b;
                                rgba[d + 3] = 255;
                            }
                        }
                    }

                    unsafe {
                        let _ = buffer.Unlock();
                    }

                    let timestamp = if timestamp_hns >= 0 {
                        Duration::from_nanos((timestamp_hns as u64) * 100)
                    } else {
                        self.current_position
                    };
                    self.current_position = timestamp;

                    let duration = unsafe {
                        sample
                            .GetSampleDuration()
                            .ok()
                            .map(|hns| Duration::from_nanos((hns.max(0) as u64) * 100))
                    }
                    .or(Some(self.frame_duration));

                    return Ok(Some(VideoFrame {
                        width: self.width,
                        height: self.height,
                        timestamp,
                        duration,
                        rgba,
                        backend: self.current_backend,
                    }));
                }
                // No sample returned but not end-of-stream (e.g. gap or stream tick): read again
            }
        }

        fn seek(&mut self, target: Duration) -> Result<(), String> {
            let hns = (target.as_nanos() / 100) as i64;
            let var = windows::core::PROPVARIANT::from(hns);
            unsafe {
                self.reader
                    .SetCurrentPosition(&windows::core::GUID::zeroed(), &var)
                    .map_err(|e| format!("SetCurrentPosition failed: {e}"))?;
            }
            self.current_position = target;
            Ok(())
        }

        fn duration(&self) -> Option<Duration> {
            self.total_duration
        }
    }

    impl Drop for WindowsMediaFoundationDriver {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
pub use imp::WindowsMediaFoundationDriver;
