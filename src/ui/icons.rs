use iced::widget::svg;
use iced::{Color, Length};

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

pub fn icon<'a>(bytes: &'static [u8], size: f32, color: Color) -> svg::Svg<'a> {
    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}
