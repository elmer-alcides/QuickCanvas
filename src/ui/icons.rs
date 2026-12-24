use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use iced::widget::image;
use iced::{Color, Length};
use resvg::usvg;

pub const SELECT: &[u8] = include_bytes!("../../assets/icons/select.svg");
pub const PEN: &[u8] = include_bytes!("../../assets/icons/pen.svg");
pub const MARKER: &[u8] = include_bytes!("../../assets/icons/marker.svg");
pub const HIGHLIGHTER: &[u8] = include_bytes!("../../assets/icons/highlighter.svg");
pub const ERASER: &[u8] = include_bytes!("../../assets/icons/eraser.svg");
pub const HAND: &[u8] = include_bytes!("../../assets/icons/hand.svg");
pub const ARROW: &[u8] = include_bytes!("../../assets/icons/arrow.svg");
pub const RECT: &[u8] = include_bytes!("../../assets/icons/rect.svg");
pub const CIRCLE: &[u8] = include_bytes!("../../assets/icons/circle.svg");
pub const LINE: &[u8] = include_bytes!("../../assets/icons/line.svg");
pub const TYPE: &[u8] = include_bytes!("../../assets/icons/type.svg");
pub const UNDO: &[u8] = include_bytes!("../../assets/icons/undo.svg");
pub const REDO: &[u8] = include_bytes!("../../assets/icons/redo.svg");
pub const TRASH: &[u8] = include_bytes!("../../assets/icons/trash.svg");
pub const SUN: &[u8] = include_bytes!("../../assets/icons/sun.svg");
pub const MOON: &[u8] = include_bytes!("../../assets/icons/moon.svg");
pub const SETTINGS: &[u8] = include_bytes!("../../assets/icons/settings.svg");
pub const PLUS: &[u8] = include_bytes!("../../assets/icons/plus.svg");
pub const MINUS: &[u8] = include_bytes!("../../assets/icons/minus.svg");

/// High-resolution raster size so 14–18px logical icons stay crisp even at 200%–300% DPI.
const ICON_RASTER_PX: u32 = 64;

static ICON_CACHE: OnceLock<Mutex<HashMap<(usize, [u8; 4]), image::Handle>>> = OnceLock::new();

/// Rasterizes a Lucide SVG into a tinted RGBA `image::Handle` and caches it.
///
/// Using `iced::widget::image` instead of `iced::widget::svg` avoids the `iced_tiny_skia` 0.13.0
/// double-scaling bug (`physical_bounds` + scaled `transform`) that pushes SVG widgets off-screen
/// on HiDPI displays (125%, 150%, 200% Windows scaling).
fn rasterize_tinted_rgba(bytes: &'static [u8], rgba: [u8; 4]) -> Vec<u8> {
    let mut pixmap = tiny_skia::Pixmap::new(ICON_RASTER_PX, ICON_RASTER_PX)
        .expect("valid icon pixmap dimensions");

    let options = usvg::Options::default();
    if let Ok(tree) = usvg::Tree::from_data(bytes, &options) {
        let tree_size = tree.size();
        let sx = ICON_RASTER_PX as f32 / tree_size.width().max(1.0);
        let sy = ICON_RASTER_PX as f32 / tree_size.height().max(1.0);
        let scale = sx.min(sy);
        let tx = (ICON_RASTER_PX as f32 - tree_size.width() * scale) * 0.5;
        let ty = (ICON_RASTER_PX as f32 - tree_size.height() * scale) * 0.5;
        let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
    }

    let [r, g, b, target_a] = rgba;
    let alpha_scale = target_a as f32 / 255.0;
    let mut out = vec![0u8; (ICON_RASTER_PX * ICON_RASTER_PX * 4) as usize];
    for (dst, src) in out.chunks_exact_mut(4).zip(pixmap.data().chunks_exact(4)) {
        let a = ((src[3] as f32) * alpha_scale).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
            dst[0] = r;
            dst[1] = g;
            dst[2] = b;
            dst[3] = a;
        }
    }
    out
}

fn cached_handle(bytes: &'static [u8], color: Color) -> image::Handle {
    let rgba = color.into_rgba8();
    let key = (bytes.as_ptr() as usize, rgba);
    let cache = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().expect("icon cache mutex poisoned");
    if let Some(handle) = guard.get(&key) {
        return handle.clone();
    }
    let pixels = rasterize_tinted_rgba(bytes, rgba);
    let handle = image::Handle::from_rgba(ICON_RASTER_PX, ICON_RASTER_PX, pixels);
    guard.insert(key, handle.clone());
    handle
}

pub fn icon(bytes: &'static [u8], size: f32, color: Color) -> image::Image<image::Handle> {
    image(cached_handle(bytes, color))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .filter_method(image::FilterMethod::Linear)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_rasterize_to_non_empty_tinted_rgba() {
        let all = [
            SELECT, PEN, MARKER, HIGHLIGHTER, ERASER, HAND, ARROW, RECT, CIRCLE, LINE, TYPE,
            UNDO, REDO, TRASH, SUN, MOON, SETTINGS, PLUS, MINUS,
        ];
        let tint = [0x81, 0x8C, 0xF8, 0xFF];
        for bytes in all {
            let rgba = rasterize_tinted_rgba(bytes, tint);
            assert_eq!(rgba.len(), (ICON_RASTER_PX * ICON_RASTER_PX * 4) as usize);
            let visible_pixels = rgba.chunks_exact(4).filter(|px| px[3] > 0).count();
            assert!(visible_pixels > 20, "icon rasterized empty");
            for px in rgba.chunks_exact(4).filter(|px| px[3] > 0) {
                assert_eq!(&px[..3], &tint[..3], "tinted RGB mismatch");
            }
        }
    }
}
