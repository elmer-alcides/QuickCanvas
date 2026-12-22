use iced::window;

/// Generates a crisp 4x-supersampled 64x64 RGBA icon with transparent background:
/// Warm ivory folded sheet (#FAF9F6) with indigo corner fold (#6366F1) and vivid magenta freehand stroke (#C81E6E).
pub fn window_icon() -> Option<window::Icon> {
    let (rgba, size) = render_rgba(64);
    window::icon::from_rgba(rgba, size, size).ok()
}

pub fn render_rgba(size: u32) -> (Vec<u8>, u32) {
    let size_usize = size as usize;
    const SS: usize = 4;
    let mut rgba = vec![0u8; size_usize * size_usize * 4];

    for py in 0..size_usize {
        for px in 0..size_usize {
            let mut acc = [0.0_f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = ((px * SS + sx) as f32 + 0.5) * (128.0 / (size_usize * SS) as f32);
                    let y = ((py * SS + sy) as f32 + 0.5) * (128.0 / (size_usize * SS) as f32);
                    let c = sample_sheet_icon(x, y);
                    // Premultiplied accumulation for clean anti-aliased transparent edges
                    acc[0] += c[0] * c[3];
                    acc[1] += c[1] * c[3];
                    acc[2] += c[2] * c[3];
                    acc[3] += c[3];
                }
            }
            let inv = 1.0 / (SS * SS) as f32;
            let a = (acc[3] * inv).clamp(0.0, 1.0);
            let idx = (py * size_usize + px) * 4;
            if a > 1e-4 {
                rgba[idx] = ((acc[0] * inv / a) * 255.0).clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = ((acc[1] * inv / a) * 255.0).clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = ((acc[2] * inv / a) * 255.0).clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = (a * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }

    (rgba, size)
}

fn sd_rounded_rect(x: f32, y: f32, x0: f32, y0: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x0 + w * 0.5;
    let cy = y0 + h * 0.5;
    let qx = (x - cx).abs() - (w * 0.5 - r);
    let qy = (y - cy).abs() - (h * 0.5 - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn dist_segment(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        return (px - x1).hypot(py - y1);
    }
    let t = (((px - x1) * dx + (py - y1) * dy) / len_sq).clamp(0.0, 1.0);
    (px - (x1 + t * dx)).hypot(py - (y1 + t * dy))
}

fn sample_sheet_icon(x: f32, y: f32) -> [f32; 4] {
    // Full-bleed warm ivory sheet with transparent exterior (x: 16..112, y: 8..120)
    // Top-right diagonal fold passes through (80, 8) and (112, 40) -> x - y = 72
    let sheet_d = sd_rounded_rect(x, y, 16.0, 8.0, 96.0, 112.0, 14.0);
    let outside_top_right_cut = (x - y) > 72.0;

    if sheet_d > 0.0 || outside_top_right_cut {
        return [0.0, 0.0, 0.0, 0.0];
    }

    // Subtle crisp outer border (#CFD3DC) so the sheet pops on both dark and light taskbars
    let on_border = sheet_d > -3.0 || (x - y) > 69.0;
    let mut col = if on_border {
        [0xC8 as f32 / 255.0, 0xCC as f32 / 255.0, 0xD6 as f32 / 255.0, 1.0]
    } else {
        [0xFA as f32 / 255.0, 0xF9 as f32 / 255.0, 0xF6 as f32 / 255.0, 1.0]
    };

    // Subtle paper grid lines inside the sheet
    if !on_border && (((x - 16.0) % 24.0).abs() < 1.2 || ((y - 8.0) % 24.0).abs() < 1.2) {
        col = [0xE6 as f32 / 255.0, 0xE5 as f32 / 255.0, 0xE1 as f32 / 255.0, 1.0];
    }

    // Folded indigo corner flap (x >= 80, y <= 40, x - y <= 72)
    if x >= 80.0 && y <= 40.0 {
        col = [0x63 as f32 / 255.0, 0x66 as f32 / 255.0, 0xF1 as f32 / 255.0, 1.0];
    }

    // Subtle top header line
    if dist_segment(x, y, 32.0, 36.0, 62.0, 36.0) <= 3.2 {
        col = [0xB4 as f32 / 255.0, 0xB7 as f32 / 255.0, 0xC2 as f32 / 255.0, 1.0];
    }

    // Vivid magenta cubic Bezier wave stroke (#C81E6E): (30, 84) -> (46, 52) -> (66, 98) -> (94, 58)
    let mut min_d = f32::MAX;
    let mut prev = (30.0_f32, 84.0_f32);
    for i in 1..=18 {
        let t = i as f32 / 18.0;
        let u = 1.0 - t;
        let bx = u * u * u * 30.0
            + 3.0 * u * u * t * 46.0
            + 3.0 * u * t * t * 66.0
            + t * t * t * 94.0;
        let by = u * u * u * 84.0
            + 3.0 * u * u * t * 52.0
            + 3.0 * u * t * t * 98.0
            + t * t * t * 58.0;
        let d = dist_segment(x, y, prev.0, prev.1, bx, by);
        if d < min_d {
            min_d = d;
        }
        prev = (bx, by);
    }
    if min_d <= 5.8 {
        col = [0xC8 as f32 / 255.0, 0x1E as f32 / 255.0, 0x6E as f32 / 255.0, 1.0];
    }

    col
}
