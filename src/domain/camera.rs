use iced::{Point, Size, Vector};

pub const MIN_ZOOM: f32 = 0.25;
pub const MAX_ZOOM: f32 = 4.0;

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    /// World offset applied before zoom, relative to viewport center.
    pub offset: Vector,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            offset: Vector::new(0.0, 0.0),
            zoom: 1.0,
        }
    }
}

impl Camera {
    pub fn screen_to_world(&self, screen: Point, viewport: Size) -> Point {
        Point::new(
            (screen.x - viewport.width * 0.5) / self.zoom - self.offset.x,
            (screen.y - viewport.height * 0.5) / self.zoom - self.offset.y,
        )
    }

    pub fn world_to_screen(&self, world: Point, viewport: Size) -> Point {
        Point::new(
            (world.x + self.offset.x) * self.zoom + viewport.width * 0.5,
            (world.y + self.offset.y) * self.zoom + viewport.height * 0.5,
        )
    }

    pub fn pan_screen_delta(&mut self, delta: Vector) {
        self.offset.x += delta.x / self.zoom;
        self.offset.y += delta.y / self.zoom;
    }

    pub fn set_zoom(&mut self, next_zoom: f32) {
        self.zoom = next_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    }

    pub fn zoom_at(&mut self, factor: f32, cursor: Point, viewport: Size) {
        let before = self.screen_to_world(cursor, viewport);
        self.set_zoom(self.zoom * factor);
        let after = self.screen_to_world(cursor, viewport);
        self.offset.x += after.x - before.x;
        self.offset.y += after.y - before.y;
    }

    pub fn reset(&mut self) {
        self.offset = Vector::new(0.0, 0.0);
        self.zoom = 1.0;
    }

    pub fn zoom_percent(&self) -> u32 {
        (self.zoom * 100.0).round() as u32
    }

    /// Normalized 0.0..=1.0 bar fill (logarithmic so 100% sits right at 0.5).
    pub fn zoom_bar_ratio(&self) -> f32 {
        ((self.zoom.log2() + 2.0) / 4.0).clamp(0.04, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_world_roundtrip() {
        let cam = Camera {
            offset: Vector::new(42.5, -18.0),
            zoom: 1.75,
        };
        let vp = Size::new(1200.0, 800.0);
        let p = Point::new(731.0, 290.0);
        let w = cam.screen_to_world(p, vp);
        let s = cam.world_to_screen(w, vp);
        assert!((s.x - p.x).abs() < 1e-3);
        assert!((s.y - p.y).abs() < 1e-3);
    }

    #[test]
    fn zoom_clamps_to_bounds() {
        let mut cam = Camera::default();
        cam.set_zoom(10.0);
        assert_eq!(cam.zoom, MAX_ZOOM);
        cam.set_zoom(0.01);
        assert_eq!(cam.zoom, MIN_ZOOM);
    }

    #[test]
    fn zoom_at_keeps_cursor_world_point_fixed() {
        let mut cam = Camera::default();
        let vp = Size::new(1000.0, 600.0);
        let cursor = Point::new(720.0, 210.0);
        let before = cam.screen_to_world(cursor, vp);
        cam.zoom_at(1.25, cursor, vp);
        let after = cam.screen_to_world(cursor, vp);
        assert!((before.x - after.x).abs() < 1e-3);
        assert!((before.y - after.y).abs() < 1e-3);
    }
}
