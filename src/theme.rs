use iced::{font, Color, Font};

pub const UI_FONT_FAMILY: &str = "Segoe UI";

pub fn font_regular() -> Font {
    Font {
        family: font::Family::Name(UI_FONT_FAMILY),
        weight: font::Weight::Normal,
        ..Font::DEFAULT
    }
}

pub fn font_medium() -> Font {
    Font {
        family: font::Family::Name(UI_FONT_FAMILY),
        weight: font::Weight::Medium,
        ..Font::DEFAULT
    }
}

pub fn font_semibold() -> Font {
    Font {
        family: font::Family::Name(UI_FONT_FAMILY),
        weight: font::Weight::Semibold,
        ..Font::DEFAULT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InkId {
    Neutral,
    Pink,
    Green,
    Blue,
    Violet,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas_bg: Color,
    pub grid_line: Color,
    pub margin_line: Color,
    pub dot_color: Color,
    pub surface: Color,
    pub surface_popover: Color,
    pub surface_subtle: Color,
    pub surface_hover: Color,
    pub surface_active: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_ring: Color,
}

pub const fn hex(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

impl ThemeMode {
    pub const fn palette(self) -> Palette {
        match self {
            Self::Dark => Palette {
                canvas_bg: hex(0x11, 0x12, 0x15, 1.0),
                grid_line: hex(0x1E, 0x20, 0x27, 1.0),
                margin_line: hex(0x4E, 0x2A, 0x3F, 1.0),
                dot_color: hex(0x34, 0x37, 0x42, 1.0),
                surface: hex(0x1A, 0x1C, 0x23, 1.0),
                surface_popover: hex(0x18, 0x1A, 0x21, 1.0),
                surface_subtle: hex(0x1F, 0x21, 0x2A, 1.0),
                surface_hover: hex(0x26, 0x29, 0x35, 1.0),
                surface_active: hex(0x27, 0x2A, 0x48, 1.0),
                border: hex(0x2B, 0x2E, 0x3B, 1.0),
                border_strong: hex(0x3D, 0x42, 0x54, 1.0),
                text_primary: hex(0xF1, 0xF3, 0xF7, 1.0),
                text_secondary: hex(0x9A, 0xA0, 0xAE, 1.0),
                text_muted: hex(0x68, 0x70, 0x82, 1.0),
                accent: hex(0x81, 0x8C, 0xF8, 1.0),
                accent_ring: hex(0x63, 0x66, 0xF1, 1.0),
            },
            Self::Light => Palette {
                canvas_bg: hex(0xFA, 0xF9, 0xF6, 1.0),
                grid_line: hex(0xE6, 0xE5, 0xE1, 1.0),
                margin_line: hex(0xED, 0xB8, 0xC4, 1.0),
                dot_color: hex(0xB8, 0xBA, 0xC2, 1.0),
                surface: hex(0xFF, 0xFF, 0xFF, 1.0),
                surface_popover: hex(0xFF, 0xFF, 0xFF, 1.0),
                surface_subtle: hex(0xF3, 0xF4, 0xF6, 1.0),
                surface_hover: hex(0xEB, 0xED, 0xF1, 1.0),
                surface_active: hex(0xEA, 0xEC, 0xFD, 1.0),
                border: hex(0xE2, 0xE5, 0xEC, 1.0),
                border_strong: hex(0xCB, 0xD0, 0xDC, 1.0),
                text_primary: hex(0x14, 0x17, 0x1F, 1.0),
                text_secondary: hex(0x52, 0x5A, 0x6A, 1.0),
                text_muted: hex(0x86, 0x8F, 0x9E, 1.0),
                accent: hex(0x4F, 0x46, 0xE5, 1.0),
                accent_ring: hex(0x81, 0x8C, 0xF8, 1.0),
            },
        }
    }

    pub const fn ink_color(self, ink: InkId) -> Color {
        match (self, ink) {
            (Self::Dark, InkId::Neutral) => hex(0xF2, 0xF4, 0xF8, 1.0),
            (Self::Light, InkId::Neutral) => hex(0x18, 0x1A, 0x1F, 1.0),
            (Self::Dark, InkId::Pink) => hex(0xFF, 0x5C, 0xA8, 1.0),
            (Self::Light, InkId::Pink) => hex(0xC8, 0x1E, 0x6E, 1.0),
            (Self::Dark, InkId::Green) => hex(0x6E, 0xE7, 0x55, 1.0),
            (Self::Light, InkId::Green) => hex(0x15, 0x80, 0x3D, 1.0),
            (Self::Dark, InkId::Blue) => hex(0x38, 0xBD, 0xF8, 1.0),
            (Self::Light, InkId::Blue) => hex(0x03, 0x69, 0xA1, 1.0),
            (Self::Dark, InkId::Violet) => hex(0xA7, 0x8B, 0xFA, 1.0),
            (Self::Light, InkId::Violet) => hex(0x6D, 0x28, 0xD9, 1.0),
        }
    }
}
