use iced::{Color, Point};

use crate::theme::{InkId, ThemeMode};

pub const MAX_HISTORY: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawTool {
    Pen,
    Marker,
    Highlighter,
}

impl DrawTool {
    pub const fn stroke_width(self, size: StrokeSize) -> f32 {
        match (self, size) {
            (Self::Pen, StrokeSize::Small) => 2.2,
            (Self::Pen, StrokeSize::Medium) => 3.6,
            (Self::Pen, StrokeSize::Large) => 5.5,
            (Self::Marker, StrokeSize::Small) => 5.0,
            (Self::Marker, StrokeSize::Medium) => 8.5,
            (Self::Marker, StrokeSize::Large) => 13.0,
            (Self::Highlighter, StrokeSize::Small) => 14.0,
            (Self::Highlighter, StrokeSize::Medium) => 22.0,
            (Self::Highlighter, StrokeSize::Large) => 32.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeSize {
    Small,
    Medium,
    Large,
}

impl StrokeSize {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Small => "S",
            Self::Medium => "M",
            Self::Large => "L",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InkColor {
    Preset(InkId),
    Custom([u8; 3]),
}

impl InkColor {
    pub const PRESETS: [InkId; 5] = [
        InkId::Neutral,
        InkId::Pink,
        InkId::Green,
        InkId::Blue,
        InkId::Violet,
    ];

    pub fn resolve(self, mode: ThemeMode) -> Color {
        match self {
            Self::Preset(id) => mode.ink_color(id),
            Self::Custom([r, g, b]) => Color::from_rgb8(r, g, b),
        }
    }

    pub fn parse_hex(input: &str) -> Option<[u8; 3]> {
        let s = input.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some([r, g, b])
    }

    pub fn format_hex(rgb: [u8; 3]) -> String {
        format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
    }
}

#[derive(Debug, Clone)]
pub struct FreehandStroke {
    pub tool: DrawTool,
    pub ink: InkColor,
    pub width: f32,
    pub points: Vec<Point>,
}

impl FreehandStroke {
    pub fn new(tool: DrawTool, ink: InkColor, width: f32, start: Point) -> Self {
        Self {
            tool,
            ink,
            width,
            points: vec![start],
        }
    }

    /// Appends a world point with distance threshold + exponential moving average (EMA)
    /// so drawing with a mouse feels smooth without jitter.
    pub fn push_smoothed(&mut self, world: Point, smoothing: f32, zoom: f32) -> bool {
        let Some(&prev) = self.points.last() else {
            self.points.push(world);
            return true;
        };

        let dist = (world.x - prev.x).hypot(world.y - prev.y);
        let min_step = (1.5 + smoothing * 3.5) / zoom.max(0.25);
        if dist < min_step {
            return false;
        }

        let alpha = 1.0 - smoothing.clamp(0.0, 1.0) * 0.62;
        self.points.push(Point::new(
            prev.x + (world.x - prev.x) * alpha,
            prev.y + (world.y - prev.y) * alpha,
        ));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parsing_and_formatting() {
        assert_eq!(InkColor::parse_hex("#ff6b35"), Some([0xFF, 0x6B, 0x35]));
        assert_eq!(InkColor::parse_hex("38BDF8"), Some([0x38, 0xBD, 0xF8]));
        assert_eq!(InkColor::parse_hex("#123"), None);
        assert_eq!(InkColor::format_hex([0xFF, 0x6B, 0x35]), "#FF6B35");
    }

    #[test]
    fn smoothing_filters_tiny_jitter_and_interpolates() {
        let mut s = FreehandStroke::new(DrawTool::Pen, InkColor::Preset(InkId::Pink), 3.6, Point::ORIGIN);
        assert!(!s.push_smoothed(Point::new(0.5, 0.5), 0.65, 1.0));
        assert!(s.push_smoothed(Point::new(20.0, 0.0), 0.65, 1.0));
        let p = s.points[1];
        assert!(p.x > 0.0 && p.x < 20.0);
    }
}
