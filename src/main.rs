#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod clipboard;
mod config;
mod domain;
mod scene;
mod theme;
mod ui;
mod win_frame;

use iced::{window, Point, Size};

fn main() -> iced::Result {
    let cfg = config::AppConfig::load();
    let position = match (cfg.window_x, cfg.window_y) {
        (Some(x), Some(y)) if x > -2000.0 && y > -2000.0 => {
            window::Position::Specific(Point::new(x, y))
        }
        _ => window::Position::Default,
    };

    let window_settings = window::Settings {
        size: Size::new(
            cfg.window_width.clamp(360.0, 3840.0),
            cfg.window_height.clamp(280.0, 2160.0),
        ),
        min_size: Some(Size::new(360.0, 280.0)),
        position,
        icon: ui::app_icon::window_icon(),
        ..window::Settings::default()
    };

    iced::application(app::App::title, app::App::update, app::App::view)
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .default_font(theme::font_regular())
        .window(window_settings)
        .antialiasing(true)
        .run()
}
