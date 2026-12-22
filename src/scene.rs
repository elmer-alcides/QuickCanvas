use std::collections::HashMap;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use iced::widget::image;
use iced::{Point, Rectangle, Vector};
use serde::{Deserialize, Serialize};

use crate::domain::camera::Camera;
use crate::domain::element::{
    rects_intersect, CanvasElement, ImageElement, ShapeElement, ShapeKind, TextElement,
};
use crate::domain::stroke::{DrawTool, FreehandStroke, InkColor};
use crate::theme::InkId;

const MAX_CACHED_IMAGES: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum PersistedElement {
    Freehand {
        tool: String,
        ink: String,
        width: f32,
        points: Vec<[f32; 2]>,
    },
    Shape {
        shape: String,
        ink: String,
        width: f32,
        start: [f32; 2],
        end: [f32; 2],
    },
    Text {
        ink: String,
        font_size: f32,
        pos: [f32; 2],
        content: String,
    },
    Image {
        media_id: String,
        pos: [f32; 2],
        width: f32,
        height: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SceneFile {
    camera_offset: [f32; 2],
    camera_zoom: f32,
    elements: Vec<PersistedElement>,
}

fn encode_ink(ink: InkColor) -> String {
    match ink {
        InkColor::Preset(InkId::Neutral) => "neutral".into(),
        InkColor::Preset(InkId::Pink) => "pink".into(),
        InkColor::Preset(InkId::Green) => "green".into(),
        InkColor::Preset(InkId::Blue) => "blue".into(),
        InkColor::Preset(InkId::Violet) => "violet".into(),
        InkColor::Custom(rgb) => InkColor::format_hex(rgb),
    }
}

fn decode_ink(s: &str) -> InkColor {
    match s {
        "neutral" => InkColor::Preset(InkId::Neutral),
        "pink" => InkColor::Preset(InkId::Pink),
        "green" => InkColor::Preset(InkId::Green),
        "blue" => InkColor::Preset(InkId::Blue),
        "violet" => InkColor::Preset(InkId::Violet),
        other => InkColor::parse_hex(other)
            .map(InkColor::Custom)
            .unwrap_or(InkColor::Preset(InkId::Neutral)),
    }
}

fn encode_draw_tool(t: DrawTool) -> &'static str {
    match t {
        DrawTool::Pen => "pen",
        DrawTool::Marker => "marker",
        DrawTool::Highlighter => "highlighter",
    }
}

fn decode_draw_tool(s: &str) -> DrawTool {
    match s {
        "marker" => DrawTool::Marker,
        "highlighter" => DrawTool::Highlighter,
        _ => DrawTool::Pen,
    }
}

fn encode_shape(k: ShapeKind) -> &'static str {
    match k {
        ShapeKind::Arrow => "arrow",
        ShapeKind::Rect => "rect",
        ShapeKind::Circle => "circle",
        ShapeKind::Line => "line",
        ShapeKind::Text => "text",
    }
}

fn decode_shape(s: &str) -> ShapeKind {
    match s {
        "rect" => ShapeKind::Rect,
        "circle" => ShapeKind::Circle,
        "line" => ShapeKind::Line,
        "text" => ShapeKind::Text,
        _ => ShapeKind::Arrow,
    }
}

pub fn data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("QuickCanvas"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("quickcanvas"))
    }
}

pub fn save_scene(elements: &[CanvasElement], camera: &Camera) {
    let Some(dir) = data_dir() else { return };
    save_scene_to_dir(&dir, elements, camera);
}

pub fn save_scene_to_dir(dir: &Path, elements: &[CanvasElement], camera: &Camera) {
    let _ = fs::create_dir_all(dir);
    let persisted: Vec<PersistedElement> = elements
        .iter()
        .map(|el| match el {
            CanvasElement::Freehand(s) => PersistedElement::Freehand {
                tool: encode_draw_tool(s.tool).into(),
                ink: encode_ink(s.ink),
                width: s.width,
                points: s.points.iter().map(|p| [p.x, p.y]).collect(),
            },
            CanvasElement::Shape(s) => PersistedElement::Shape {
                shape: encode_shape(s.kind).into(),
                ink: encode_ink(s.ink),
                width: s.width,
                start: [s.start.x, s.start.y],
                end: [s.end.x, s.end.y],
            },
            CanvasElement::Text(t) => PersistedElement::Text {
                ink: encode_ink(t.ink),
                font_size: t.font_size,
                pos: [t.position.x, t.position.y],
                content: t.content.clone(),
            },
            CanvasElement::Image(img) => PersistedElement::Image {
                media_id: img.media_id.clone(),
                pos: [img.position.x, img.position.y],
                width: img.width,
                height: img.height,
            },
        })
        .collect();

    let file = SceneFile {
        camera_offset: [camera.offset.x, camera.offset.y],
        camera_zoom: camera.zoom,
        elements: persisted,
    };

    if let Ok(json) = serde_json::to_string(&file) {
        let tmp = dir.join("scene.json.tmp");
        let dst = dir.join("scene.json");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &dst);
        }
    }
}

pub fn load_scene() -> (Vec<CanvasElement>, Camera) {
    let Some(dir) = data_dir() else {
        return (Vec::new(), Camera::default());
    };
    load_scene_from_dir(&dir)
}

pub fn load_scene_from_dir(dir: &Path) -> (Vec<CanvasElement>, Camera) {
    let path = dir.join("scene.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return (Vec::new(), Camera::default());
    };
    let Ok(file) = serde_json::from_str::<SceneFile>(&raw) else {
        return (Vec::new(), Camera::default());
    };

    let mut cam = Camera {
        offset: Vector::new(file.camera_offset[0], file.camera_offset[1]),
        zoom: 1.0,
    };
    cam.set_zoom(file.camera_zoom);

    let elements = file
        .elements
        .into_iter()
        .map(|pe| match pe {
            PersistedElement::Freehand {
                tool,
                ink,
                width,
                points,
            } => CanvasElement::Freehand(FreehandStroke {
                tool: decode_draw_tool(&tool),
                ink: decode_ink(&ink),
                width,
                points: points.into_iter().map(|[x, y]| Point::new(x, y)).collect(),
            }),
            PersistedElement::Shape {
                shape,
                ink,
                width,
                start,
                end,
            } => CanvasElement::Shape(ShapeElement {
                kind: decode_shape(&shape),
                ink: decode_ink(&ink),
                width,
                start: Point::new(start[0], start[1]),
                end: Point::new(end[0], end[1]),
            }),
            PersistedElement::Text {
                ink,
                font_size,
                pos,
                content,
            } => CanvasElement::Text(TextElement {
                ink: decode_ink(&ink),
                font_size,
                position: Point::new(pos[0], pos[1]),
                content,
            }),
            PersistedElement::Image {
                media_id,
                pos,
                width,
                height,
            } => CanvasElement::Image(ImageElement {
                media_id,
                position: Point::new(pos[0], pos[1]),
                width,
                height,
            }),
        })
        .collect();

    (elements, cam)
}

/// Bounded LRU RAM cache for pasted images, backed by compressed PNG files on disk.
/// Images outside the viewport are evicted when over budget and lazily reloaded when panned back into view.
#[derive(Debug)]
pub struct MediaCache {
    media_dir: PathBuf,
    entries: HashMap<String, image::Handle>,
    lru_order: Vec<String>,
    max_entries: usize,
}

impl Default for MediaCache {
    fn default() -> Self {
        let dir = data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("media");
        Self::new(dir, MAX_CACHED_IMAGES)
    }
}

impl MediaCache {
    pub fn new(media_dir: PathBuf, max_entries: usize) -> Self {
        Self {
            media_dir,
            entries: HashMap::new(),
            lru_order: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    pub fn get_loaded(&self, media_id: &str) -> Option<&image::Handle> {
        self.entries.get(media_id)
    }

    /// Saves RGBA pixels to `media/<hash>.png` on disk and caches the handle in RAM.
    pub fn store_rgba(&mut self, width: u32, height: u32, rgba: Vec<u8>) -> String {
        let id = fnv1a_hex(&rgba, width, height);
        let _ = fs::create_dir_all(&self.media_dir);
        let path = self.media_dir.join(format!("{id}.png"));
        if !path.exists() {
            let _ = write_rgba_png(&path, width, height, &rgba);
        }
        let handle = image::Handle::from_rgba(width, height, rgba);
        self.insert_handle(id.clone(), handle);
        id
    }

    /// Lazily loads visible images from disk and evicts distant off-screen images when above budget.
    pub fn sync_viewport(&mut self, elements: &[CanvasElement], visible_world: Rectangle) {
        // Add a generous 150px margin around the viewport so nearby images are warm
        let warm_rect = Rectangle {
            x: visible_world.x - 150.0,
            y: visible_world.y - 150.0,
            width: visible_world.width + 300.0,
            height: visible_world.height + 300.0,
        };

        let mut visible_ids: Vec<String> = Vec::new();
        for el in elements {
            if let CanvasElement::Image(img) = el {
                if rects_intersect(warm_rect, el.bounds()) {
                    visible_ids.push(img.media_id.clone());
                }
            }
        }

        for id in &visible_ids {
            if self.entries.contains_key(id) {
                self.touch(id);
            } else if let Some(handle) = self.load_from_disk(id) {
                self.insert_handle(id.clone(), handle);
            }
        }

        // Evict least-recently-used images that are NOT currently visible
        while self.entries.len() > self.max_entries {
            if let Some(pos) = self
                .lru_order
                .iter()
                .position(|id| !visible_ids.contains(id))
            {
                let victim = self.lru_order.remove(pos);
                self.entries.remove(&victim);
            } else {
                break;
            }
        }
    }

    fn insert_handle(&mut self, id: String, handle: image::Handle) {
        self.entries.insert(id.clone(), handle);
        self.touch(&id);
        while self.entries.len() > self.max_entries {
            if let Some(oldest) = self.lru_order.first().cloned() {
                if oldest != id {
                    self.lru_order.remove(0);
                    self.entries.remove(&oldest);
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    fn touch(&mut self, id: &str) {
        if let Some(pos) = self.lru_order.iter().position(|x| x == id) {
            self.lru_order.remove(pos);
        }
        self.lru_order.push(id.to_string());
    }

    fn load_from_disk(&self, id: &str) -> Option<image::Handle> {
        let path = self.media_dir.join(format!("{id}.png"));
        let file = File::open(path).ok()?;
        let mut decoder = png::Decoder::new(file);
        decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::EXPAND);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let raw = &buf[..info.buffer_size()];

        let rgba = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                for px in raw.chunks_exact(3) {
                    out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
                out
            }
            _ => return None,
        };
        Some(image::Handle::from_rgba(info.width, info.height, rgba))
    }
}

fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = File::create(path).map_err(|e| e.to_string())?;
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())
}

fn fnv1a_hex(bytes: &[u8], w: u32, h: u32) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in w.to_le_bytes().into_iter().chain(h.to_le_bytes()) {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    // Sample up to 64KB evenly for fast hashing of huge 4K screenshots
    let step = (bytes.len() / 65536).max(1);
    for &b in bytes.iter().step_by(step) {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_roundtrip_preserves_vectors_shapes_text_and_image_refs() {
        let dir = std::env::temp_dir().join("quickcanvas_test_scene");
        let _ = fs::remove_dir_all(&dir);

        let elements = vec![
            CanvasElement::Freehand(FreehandStroke {
                tool: DrawTool::Pen,
                ink: InkColor::Preset(InkId::Pink),
                width: 3.6,
                points: vec![Point::new(10.0, 20.0), Point::new(40.0, 50.0)],
            }),
            CanvasElement::Shape(ShapeElement {
                kind: ShapeKind::Arrow,
                ink: InkColor::Custom([0xFF, 0x6B, 0x35]),
                width: 3.6,
                start: Point::new(0.0, 0.0),
                end: Point::new(100.0, 50.0),
            }),
            CanvasElement::Text(TextElement {
                ink: InkColor::Preset(InkId::Neutral),
                font_size: 24.0,
                position: Point::new(12.0, 34.0),
                content: "Hello".into(),
            }),
            CanvasElement::Image(ImageElement {
                media_id: "abc123".into(),
                position: Point::new(5.0, 6.0),
                width: 200.0,
                height: 100.0,
            }),
        ];
        let cam = Camera {
            offset: Vector::new(15.0, -25.0),
            zoom: 1.5,
        };

        save_scene_to_dir(&dir, &elements, &cam);
        let (loaded, loaded_cam) = load_scene_from_dir(&dir);
        assert_eq!(loaded.len(), 4);
        assert!((loaded_cam.zoom - 1.5).abs() < 1e-4);
        assert!((loaded_cam.offset.x - 15.0).abs() < 1e-4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn media_cache_saves_png_and_evicts_lru_offscreen_images() {
        let dir = std::env::temp_dir().join("quickcanvas_test_media");
        let _ = fs::remove_dir_all(&dir);
        let mut cache = MediaCache::new(dir.clone(), 1);

        let id1 = cache.store_rgba(2, 2, vec![255, 0, 0, 255].repeat(4));
        let id2 = cache.store_rgba(2, 2, vec![0, 255, 0, 255].repeat(4));
        // Budget is 1, so id1 was evicted from RAM while id2 stayed
        assert!(cache.get_loaded(&id1).is_none());
        assert!(cache.get_loaded(&id2).is_some());

        // Panning to id1 lazily reloads it from disk PNG and evicts id2!
        let els = vec![
            CanvasElement::Image(ImageElement {
                media_id: id1.clone(),
                position: Point::new(0.0, 0.0),
                width: 100.0,
                height: 100.0,
            }),
            CanvasElement::Image(ImageElement {
                media_id: id2.clone(),
                position: Point::new(5000.0, 5000.0),
                width: 100.0,
                height: 100.0,
            }),
        ];
        cache.sync_viewport(
            &els,
            Rectangle {
                x: -50.0,
                y: -50.0,
                width: 300.0,
                height: 300.0,
            },
        );
        assert!(cache.get_loaded(&id1).is_some());
        assert!(cache.get_loaded(&id2).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
