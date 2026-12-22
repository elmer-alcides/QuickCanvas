/// Reads an RGBA image from the system clipboard (e.g. Windows Snipping Tool / Win+Shift+S)
/// and returns `(pixel_w, pixel_h, rgba_bytes, world_w, world_h)`.
pub fn read_clipboard_image_rgba() -> Option<(u32, u32, Vec<u8>, f32, f32)> {
    let mut cb = arboard::Clipboard::new().ok()?;
    let img = cb.get_image().ok()?;
    if img.width == 0 || img.height == 0 {
        return None;
    }
    let w = img.width as u32;
    let h = img.height as u32;

    let mut world_w = w as f32;
    let mut world_h = h as f32;
    let max_dim = 480.0_f32;
    if world_w > max_dim || world_h > max_dim {
        let scale = (max_dim / world_w).min(max_dim / world_h);
        world_w *= scale;
        world_h *= scale;
    }

    Some((w, h, img.bytes.into_owned(), world_w, world_h))
}
