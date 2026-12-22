use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::canvas::PaperStyle;
use crate::domain::element::Tool;
use crate::domain::stroke::InkColor;
use crate::theme::ThemeMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockStyle {
    Bubble,
    Full,
    Compact,
    Autohide,
}

impl DockStyle {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Bubble => "Bubble",
            Self::Full => "Full",
            Self::Compact => "Compact",
            Self::Autohide => "Auto-hide",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockPos {
    Top,
    Bottom,
    Left,
    Right,
}

impl DockPos {
    pub const ALL: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }

    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolSlot {
    pub id: String,
    pub visible: bool,
}

impl ToolSlot {
    pub fn tool(&self) -> Option<Tool> {
        match self.id.as_str() {
            "select" => Some(Tool::Select),
            "pen" => Some(Tool::Pen),
            "marker" => Some(Tool::Marker),
            "highlighter" => Some(Tool::Highlighter),
            "shape" => Some(Tool::Shape),
            "eraser" => Some(Tool::Eraser),
            "hand" => Some(Tool::Hand),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self.id.as_str() {
            "select" => "Select",
            "pen" => "Pen",
            "marker" => "Marker",
            "highlighter" => "Highlighter",
            "shape" => "Shapes",
            "eraser" => "Eraser",
            "hand" => "Pan",
            _ => "Tool",
        }
    }

    pub fn is_secondary(&self) -> bool {
        self.id == "hand"
    }
}

pub fn default_toolbar_slots() -> Vec<ToolSlot> {
    vec![
        ToolSlot { id: "select".into(), visible: true },
        ToolSlot { id: "pen".into(), visible: true },
        ToolSlot { id: "marker".into(), visible: true },
        ToolSlot { id: "highlighter".into(), visible: true },
        ToolSlot { id: "shape".into(), visible: true },
        ToolSlot { id: "eraser".into(), visible: true },
        ToolSlot { id: "hand".into(), visible: true },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub dark_mode: bool,
    pub paper: String,
    pub dock_style: DockStyle,
    pub dock_pos: DockPos,
    pub smoothing: f32,
    pub custom_palette: Vec<String>,
    pub toolbar: Vec<ToolSlot>,
    #[serde(default = "default_win_w")]
    pub window_width: f32,
    #[serde(default = "default_win_h")]
    pub window_height: f32,
    #[serde(default)]
    pub window_x: Option<f32>,
    #[serde(default)]
    pub window_y: Option<f32>,
}

fn default_win_w() -> f32 {
    1180.0
}

fn default_win_h() -> f32 {
    760.0
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            paper: "grid".into(),
            dock_style: DockStyle::Bubble,
            dock_pos: DockPos::Bottom,
            smoothing: 0.65,
            custom_palette: Vec::new(),
            toolbar: default_toolbar_slots(),
            window_width: default_win_w(),
            window_height: default_win_h(),
            window_x: None,
            window_y: None,
        }
    }
}

impl AppConfig {
    pub fn theme_mode(&self) -> ThemeMode {
        if self.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        }
    }

    pub fn paper_style(&self) -> PaperStyle {
        match self.paper.as_str() {
            "notebook" => PaperStyle::Notebook,
            "dots" => PaperStyle::Dots,
            "blank" => PaperStyle::Blank,
            _ => PaperStyle::Grid,
        }
    }

    pub fn set_paper(&mut self, paper: PaperStyle) {
        self.paper = match paper {
            PaperStyle::Grid => "grid",
            PaperStyle::Notebook => "notebook",
            PaperStyle::Dots => "dots",
            PaperStyle::Blank => "blank",
        }
        .into();
    }

    pub fn custom_colors_rgb(&self) -> Vec<[u8; 3]> {
        self.custom_palette
            .iter()
            .filter_map(|hex| InkColor::parse_hex(hex))
            .collect()
    }

    pub fn config_path() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|p| p.join("QuickCanvas").join("config.toml"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
                .map(|p| p.join("quickcanvas").join("config.toml"))
        }
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut cfg: Self = toml::from_str(&raw).unwrap_or_default();
        // Ensure toolbar list always has valid slots
        if cfg.toolbar.is_empty() || cfg.toolbar.iter().all(|t| !t.visible) {
            cfg.toolbar = default_toolbar_slots();
        }
        cfg
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(content) = toml::to_string_pretty(self) {
            let _ = fs::write(path, content);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_preserves_defaults_and_customizations() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.dock_style, DockStyle::Bubble);
        assert_eq!(cfg.dock_pos, DockPos::Bottom);

        cfg.dock_style = DockStyle::Compact;
        cfg.dock_pos = DockPos::Left;
        cfg.dark_mode = false;
        cfg.set_paper(PaperStyle::Notebook);
        cfg.custom_palette.push("#FF6B35".into());
        cfg.toolbar[2].visible = false;

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let parsed: AppConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(parsed.dock_style, DockStyle::Compact);
        assert_eq!(parsed.dock_pos, DockPos::Left);
        assert_eq!(parsed.theme_mode(), ThemeMode::Light);
        assert_eq!(parsed.paper_style(), PaperStyle::Notebook);
        assert_eq!(parsed.custom_colors_rgb(), vec![[0xFF, 0x6B, 0x35]]);
        assert!(!parsed.toolbar[2].visible);
    }
}
