//! Procedural video frame generator with film reel borders and animated equalizer.

use std::time::Duration;

/// Generates an animated RGBA8 video frame with film reel borders, moving playhead, and visual equalizer.
#[must_use]
pub fn generate_animated_video_frame(
    width: u32,
    height: u32,
    position: Duration,
    total_duration: Duration,
    _label: &str,
) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    let mut rgba = vec![0u8; w * h * 4];

    let t = position.as_secs_f32();
    let total_secs = total_duration.as_secs_f32().max(1.0);
    let progress = (t / total_secs).clamp(0.0, 1.0);

    // 1. Sleek gradient background (top #1e1e28 to bottom #0d0d12)
    for y in 0..h {
        let factor = y as f32 / h.max(1) as f32;
        let r = (30.0 * (1.0 - factor) + 13.0 * factor) as u8;
        let g = (30.0 * (1.0 - factor) + 13.0 * factor) as u8;
        let b = (40.0 * (1.0 - factor) + 18.0 * factor) as u8;
        let row_start = y * w * 4;
        for x in 0..w {
            let idx = row_start + x * 4;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = 255;
        }
    }

    // 2. Film reel borders (top and bottom)
    let border_h = (h / 16).clamp(20, 44);
    let sprocket_w = (border_h * 2) / 3;
    let sprocket_h = (border_h * 2) / 3;
    let sprocket_spacing = sprocket_w * 2;

    // Top border
    for y in 0..border_h {
        let row_start = y * w * 4;
        for x in 0..w {
            let is_sprocket = (x % sprocket_spacing) < sprocket_w
                && y >= (border_h - sprocket_h) / 2
                && y < (border_h + sprocket_h) / 2;
            let idx = row_start + x * 4;
            if is_sprocket {
                rgba[idx] = 8;
                rgba[idx + 1] = 8;
                rgba[idx + 2] = 10;
            } else {
                rgba[idx] = 24;
                rgba[idx + 1] = 22;
                rgba[idx + 2] = 30;
            }
        }
    }

    // Bottom border
    for y in 0..border_h {
        let y_pos = h - 1 - y;
        let row_start = y_pos * w * 4;
        for x in 0..w {
            let is_sprocket = (x % sprocket_spacing) < sprocket_w
                && y >= (border_h - sprocket_h) / 2
                && y < (border_h + sprocket_h) / 2;
            let idx = row_start + x * 4;
            if is_sprocket {
                rgba[idx] = 8;
                rgba[idx + 1] = 8;
                rgba[idx + 2] = 10;
            } else {
                rgba[idx] = 24;
                rgba[idx + 1] = 22;
                rgba[idx + 2] = 30;
            }
        }
    }

    // 3. Center animated audio/video equalizer bars
    let num_bars = 32;
    let bar_area_w = (w * 3) / 4;
    let bar_area_h = h / 3;
    let bar_start_x = (w - bar_area_w) / 2;
    let bar_base_y = h / 2 + bar_area_h / 2;
    let bar_w = (bar_area_w / num_bars).max(4);
    let bar_gap = (bar_w / 4).max(2);

    for i in 0..num_bars {
        let i_f = i as f32;
        let phase1 = (t * 5.0 + i_f * 0.35).sin();
        let phase2 = (t * 2.5 - i_f * 0.2).cos();
        let amplitude = ((phase1 * 0.6 + phase2 * 0.4).abs() * 0.8 + 0.2).clamp(0.05, 1.0);
        let bar_h = (bar_area_h as f32 * amplitude) as usize;

        let bx_start = bar_start_x + i * bar_w;
        let bx_end = (bx_start + bar_w - bar_gap).min(w);

        for bx in bx_start..bx_end {
            for by in 0..bar_h {
                let py = bar_base_y.saturating_sub(by);
                if py < h {
                    let idx = (py * w + bx) * 4;
                    let c_factor = i_f / num_bars as f32;
                    let r = (20.0 * (1.0 - c_factor) + 160.0 * c_factor) as u8;
                    let g = (180.0 * (1.0 - c_factor) + 40.0 * c_factor) as u8;
                    let b = (255.0 * (1.0 - c_factor) + 240.0 * c_factor) as u8;
                    rgba[idx] = r;
                    rgba[idx + 1] = g;
                    rgba[idx + 2] = b;
                    rgba[idx + 3] = 255;
                }
            }
        }
    }

    // 4. Smooth horizontal playhead timeline track and scrubber indicator
    let track_y = h - border_h - 18;
    let track_h = 4;
    let track_x_start = w / 10;
    let track_x_end = (w * 9) / 10;
    let track_len = track_x_end.saturating_sub(track_x_start);

    for ty in track_y..(track_y + track_h).min(h) {
        for tx in track_x_start..track_x_end.min(w) {
            let idx = (ty * w + tx) * 4;
            rgba[idx] = 60;
            rgba[idx + 1] = 60;
            rgba[idx + 2] = 75;
            rgba[idx + 3] = 255;
        }
    }

    let playhead_x = track_x_start + (progress * track_len as f32) as usize;
    for ty in track_y..(track_y + track_h).min(h) {
        for tx in track_x_start..playhead_x.min(w) {
            let idx = (ty * w + tx) * 4;
            rgba[idx] = 0;
            rgba[idx + 1] = 162;
            rgba[idx + 2] = 237;
            rgba[idx + 3] = 255;
        }
    }

    let cursor_r = 6;
    for dy in -cursor_r..=cursor_r {
        for dx in -cursor_r..=cursor_r {
            if dx * dx + dy * dy <= cursor_r * cursor_r {
                let cx = (playhead_x as isize + dx) as usize;
                let cy = ((track_y + track_h / 2) as isize + dy) as usize;
                if cx < w && cy < h {
                    let idx = (cy * w + cx) * 4;
                    rgba[idx] = 255;
                    rgba[idx + 1] = 255;
                    rgba[idx + 2] = 255;
                    rgba[idx + 3] = 255;
                }
            }
        }
    }

    rgba
}
