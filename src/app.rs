use std::time::{Duration, Instant};

use iced::keyboard::{self, key::Named, Modifiers};
use iced::time;
use iced::window;
use iced::widget::{
    button, canvas, column, container, image, mouse_area, row, scrollable, slider, stack, text,
    text_input, Space,
};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Shadow, Size,
    Subscription, Task, Theme, Vector,
};

use crate::canvas::{CanvasMessage, InfiniteCanvas, PaperStyle};
use crate::clipboard;
use crate::config::{default_toolbar_slots, AppConfig, DockPos, DockStyle, ToolSlot};
use crate::domain::camera::Camera;
use crate::domain::element::{
    find_element_at, hit_test_corner_handle, point_in_rect, rects_intersect, selection_bounds,
    CanvasElement, ElementHistory, ImageElement, ShapeElement, ShapeKind, TextElement, Tool,
};
use crate::domain::stroke::{DrawTool, FreehandStroke, InkColor, StrokeSize};
use crate::scene::{self, MediaCache};
use crate::theme::{font_medium, font_semibold, InkId, ThemeMode};
use crate::ui::icons;
use crate::win_frame;

const TEXT_INPUT_ID: &str = "canvas_inline_text";

#[derive(Debug, Clone)]
pub enum Message {
    Canvas(CanvasMessage),
    ToggleTheme,
    ToggleSettings,
    ToggleQuickMenu,
    TogglePenPopover,
    ToggleShapePopover,
    ToggleCustomPicker,
    ToggleShortcuts,
    SetPaper(PaperStyle),
    SetDockStyle(DockStyle),
    SetDockPos(DockPos),
    DockHover(bool),
    EnterEditToolbar,
    ExitEditToolbar,
    MoveToolSlot(usize, isize),
    SetToolVisible(String, bool),
    ResetToolbar,
    SetTool(Tool),
    SetShapeKind(ShapeKind),
    SetInk(InkColor),
    SetSize(StrokeSize),
    SetSmoothing(f32),
    CustomHexChanged(String),
    SaveCustomColor,
    InlineTextChanged(String),
    CommitInlineText,
    DeleteSelected,
    PasteImage,
    Undo,
    Redo,
    ClearCanvas,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    ZoomHudTick(Instant),
    WindowEvent(window::Event),
    KeyPressed(keyboard::Key, Modifiers),
    KeyReleased(keyboard::Key),
}

#[derive(Debug, Clone)]
struct TextEditSession {
    world_pos: Point,
    edit_index: Option<usize>,
    ink: InkColor,
    font_size: f32,
    draft: String,
}

pub struct App {
    camera: Camera,
    theme_mode: ThemeMode,
    paper: PaperStyle,
    dock_style: DockStyle,
    dock_pos: DockPos,
    dock_hovered: bool,
    toolbar_slots: Vec<ToolSlot>,
    editing_toolbar: bool,
    previous_style_before_edit: Option<DockStyle>,
    tool: Tool,
    shape_kind: ShapeKind,
    ink: InkColor,
    size: StrokeSize,
    smoothing: f32,
    elements: Vec<CanvasElement>,
    media: MediaCache,
    scene_dirty_since: Option<Instant>,
    active_element: Option<CanvasElement>,
    history: ElementHistory,
    selected: Vec<usize>,
    marquee: Option<(Point, Point)>,
    dragging_selection: bool,
    drag_last_world: Option<Point>,
    drag_pushed_history: bool,
    resizing: Option<(Point, f32, Vec<(usize, CanvasElement)>)>,
    hovered_erase: Option<usize>,
    erasing_drag: bool,
    text_edit: Option<TextEditSession>,
    last_viewport: Size,
    window_pos: Option<Point>,
    custom_palette: Vec<[u8; 3]>,
    custom_hex_input: String,
    custom_picker_open: bool,
    settings_open: bool,
    shortcuts_open: bool,
    quick_menu_open: bool,
    quick_menu_pos: Option<Point>,
    pen_popover_open: bool,
    shape_popover_open: bool,
    ui_hidden: bool,
    focus_hint_until: Option<Instant>,
    space_held: bool,
    shift_held: bool,
    zoom_hud_until: Option<Instant>,
    frame_synced: bool,
}

impl Default for App {
    fn default() -> Self {
        let cfg = AppConfig::load();
        let theme_mode = cfg.theme_mode();
        let paper = cfg.paper_style();
        let custom_palette = cfg.custom_colors_rgb();
        let (elements, camera) = scene::load_scene();
        let last_viewport = Size::new(cfg.window_width, cfg.window_height);
        let mut media = MediaCache::default();
        let tl = camera.screen_to_world(Point::ORIGIN, last_viewport);
        let br = camera.screen_to_world(
            Point::new(last_viewport.width, last_viewport.height),
            last_viewport,
        );
        media.sync_viewport(
            &elements,
            Rectangle {
                x: tl.x,
                y: tl.y,
                width: (br.x - tl.x).max(1.0),
                height: (br.y - tl.y).max(1.0),
            },
        );

        Self {
            camera,
            theme_mode,
            paper,
            dock_style: cfg.dock_style,
            dock_pos: cfg.dock_pos,
            dock_hovered: false,
            toolbar_slots: cfg.toolbar,
            editing_toolbar: false,
            previous_style_before_edit: None,
            tool: Tool::Pen,
            shape_kind: ShapeKind::Arrow,
            ink: InkColor::Preset(InkId::Pink),
            size: StrokeSize::Medium,
            smoothing: cfg.smoothing.clamp(0.0, 1.0),
            elements,
            media,
            scene_dirty_since: None,
            active_element: None,
            history: ElementHistory::default(),
            selected: Vec::new(),
            marquee: None,
            dragging_selection: false,
            drag_last_world: None,
            drag_pushed_history: false,
            resizing: None,
            hovered_erase: None,
            erasing_drag: false,
            text_edit: None,
            last_viewport,
            window_pos: cfg.window_x.zip(cfg.window_y).map(|(x, y)| Point::new(x, y)),
            custom_palette,
            custom_hex_input: String::from("#FF6B35"),
            custom_picker_open: false,
            settings_open: false,
            shortcuts_open: false,
            quick_menu_open: false,
            quick_menu_pos: None,
            pen_popover_open: false,
            shape_popover_open: false,
            ui_hidden: false,
            focus_hint_until: None,
            space_held: false,
            shift_held: false,
            zoom_hud_until: None,
            frame_synced: false,
        }
    }
}

impl App {
    pub fn title(&self) -> String {
        String::from("QuickCanvas")
    }

    pub fn theme(&self) -> Theme {
        match self.theme_mode {
            ThemeMode::Dark => Theme::Dark,
            ThemeMode::Light => Theme::Light,
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            keyboard::on_key_press(|key, modifiers| Some(Message::KeyPressed(key, modifiers))),
            keyboard::on_key_release(|key, _modifiers| Some(Message::KeyReleased(key))),
            window::events().map(|(_id, ev)| Message::WindowEvent(ev)),
        ];
        if self.zoom_hud_until.is_some()
            || self.focus_hint_until.is_some()
            || self.scene_dirty_since.is_some()
            || !self.frame_synced
        {
            subs.push(time::every(Duration::from_millis(120)).map(Message::ZoomHudTick));
        }
        Subscription::batch(subs)
    }

    fn mark_scene_dirty(&mut self) {
        self.scene_dirty_since = Some(Instant::now());
    }

    fn sync_media_cache(&mut self) {
        let tl = self.camera.screen_to_world(Point::ORIGIN, self.last_viewport);
        let br = self.camera.screen_to_world(
            Point::new(self.last_viewport.width, self.last_viewport.height),
            self.last_viewport,
        );
        self.media.sync_viewport(
            &self.elements,
            Rectangle {
                x: tl.x,
                y: tl.y,
                width: (br.x - tl.x).max(1.0),
                height: (br.y - tl.y).max(1.0),
            },
        );
    }

    fn save_config(&self) {
        let mut cfg = AppConfig {
            dark_mode: self.theme_mode == ThemeMode::Dark,
            paper: String::new(),
            dock_style: self.previous_style_before_edit.unwrap_or(self.dock_style),
            dock_pos: self.dock_pos,
            smoothing: self.smoothing,
            custom_palette: self
                .custom_palette
                .iter()
                .map(|&rgb| InkColor::format_hex(rgb))
                .collect(),
            toolbar: self.toolbar_slots.clone(),
            window_width: self.last_viewport.width.max(360.0),
            window_height: self.last_viewport.height.max(280.0),
            window_x: self.window_pos.map(|p| p.x),
            window_y: self.window_pos.map(|p| p.y),
        };
        cfg.set_paper(self.paper);
        cfg.save();
    }

    fn trigger_zoom_hud(&mut self) {
        self.zoom_hud_until = Some(Instant::now() + Duration::from_millis(1100));
    }

    fn close_popovers(&mut self) {
        self.settings_open = false;
        self.quick_menu_open = false;
        self.quick_menu_pos = None;
        self.pen_popover_open = false;
        self.shape_popover_open = false;
    }

    fn commit_text_edit(&mut self) {
        let Some(session) = self.text_edit.take() else {
            return;
        };
        let trimmed = session.draft.trim_end().to_string();
        if let Some(idx) = session.edit_index {
            if trimmed.is_empty() {
                if idx < self.elements.len() {
                    self.history.push(self.elements.clone());
                    self.elements.remove(idx);
                    self.selected.clear();
                }
            } else if let Some(CanvasElement::Text(t)) = self.elements.get(idx) {
                if t.content != trimmed {
                    self.history.push(self.elements.clone());
                    if let Some(CanvasElement::Text(t2)) = self.elements.get_mut(idx) {
                        t2.content = trimmed;
                    }
                }
            }
        } else if !trimmed.is_empty() {
            self.history.push(self.elements.clone());
            self.elements.push(CanvasElement::Text(TextElement {
                ink: session.ink,
                font_size: session.font_size,
                position: session.world_pos,
                content: trimmed,
            }));
        }
        self.mark_scene_dirty();
    }

    fn start_text_edit(&mut self, world_pos: Point, edit_index: Option<usize>) -> Task<Message> {
        self.commit_text_edit();
        let (pos, ink, font_size, draft) = if let Some(idx) = edit_index {
            if let Some(CanvasElement::Text(t)) = self.elements.get(idx) {
                (t.position, t.ink, t.font_size, t.content.clone())
            } else {
                (world_pos, self.ink, TextElement::size_for(self.size), String::new())
            }
        } else {
            (world_pos, self.ink, TextElement::size_for(self.size), String::new())
        };

        self.text_edit = Some(TextEditSession {
            world_pos: pos,
            edit_index,
            ink,
            font_size,
            draft,
        });
        text_input::focus(text_input::Id::new(TEXT_INPUT_ID))
    }

    fn delete_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.history.push(self.elements.clone());
        let mut idx = 0;
        self.elements.retain(|_| {
            let keep = !self.selected.contains(&idx);
            idx += 1;
            keep
        });
        self.selected.clear();
        self.mark_scene_dirty();
    }

    fn erase_at(&mut self, world: Point) {
        if let Some(idx) = find_element_at(&self.elements, world, self.camera.zoom) {
            self.history.push(self.elements.clone());
            self.elements.remove(idx);
            self.hovered_erase = None;
            self.selected.clear();
            self.mark_scene_dirty();
        }
    }

    fn exit_edit_toolbar(&mut self) {
        if !self.editing_toolbar {
            return;
        }
        self.editing_toolbar = false;
        if let Some(prev) = self.previous_style_before_edit.take() {
            self.dock_style = prev;
        }
        self.save_config();
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Canvas(CanvasMessage::PanDelta(delta)) => {
                self.camera.pan_screen_delta(delta);
                self.sync_media_cache();
                self.mark_scene_dirty();
            }
            Message::Canvas(CanvasMessage::ZoomAt {
                factor,
                cursor,
                viewport,
            }) => {
                self.last_viewport = viewport;
                self.camera.zoom_at(factor, cursor, viewport);
                self.sync_media_cache();
                self.mark_scene_dirty();
                self.trigger_zoom_hud();
            }
            Message::Canvas(CanvasMessage::DoubleClick { world }) => {
                if self.editing_toolbar {
                    self.exit_edit_toolbar();
                    return Task::none();
                }
                if let Some(idx) = find_element_at(&self.elements, world, self.camera.zoom) {
                    if matches!(self.elements.get(idx), Some(CanvasElement::Text(_))) {
                        self.selected.clear();
                        return self.start_text_edit(world, Some(idx));
                    }
                }
            }
            Message::Canvas(CanvasMessage::PointerDown { world, viewport }) => {
                self.last_viewport = viewport;
                if self.editing_toolbar {
                    self.exit_edit_toolbar();
                    return Task::none();
                }
                self.close_popovers();
                if self.text_edit.is_some() {
                    self.commit_text_edit();
                    return Task::none();
                }

                match self.tool {
                    Tool::Select => {
                        if let Some(sb) = selection_bounds(&self.elements, &self.selected, self.camera.zoom) {
                            if let Some(handle) = hit_test_corner_handle(sb, world, self.camera.zoom) {
                                let anchor = handle.opposite_anchor(sb);
                                let orig_dist = (world.x - anchor.x).hypot(world.y - anchor.y).max(8.0);
                                let orig_items: Vec<(usize, CanvasElement)> = self
                                    .selected
                                    .iter()
                                    .filter_map(|&i| self.elements.get(i).cloned().map(|e| (i, e)))
                                    .collect();
                                self.history.push(self.elements.clone());
                                self.resizing = Some((anchor, orig_dist, orig_items));
                                return Task::none();
                            }
                            if point_in_rect(world, sb, 0.0) {
                                self.dragging_selection = true;
                                self.drag_last_world = Some(world);
                                self.drag_pushed_history = false;
                                return Task::none();
                            }
                        }
                        if let Some(hit) = find_element_at(&self.elements, world, self.camera.zoom) {
                            self.selected = vec![hit];
                            self.dragging_selection = true;
                            self.drag_last_world = Some(world);
                            self.drag_pushed_history = false;
                        } else {
                            self.selected.clear();
                            self.marquee = Some((world, world));
                        }
                    }
                    Tool::Eraser => {
                        self.erasing_drag = true;
                        self.erase_at(world);
                    }
                    Tool::Shape => {
                        self.selected.clear();
                        if self.shape_kind == ShapeKind::Text {
                            let existing = find_element_at(&self.elements, world, self.camera.zoom)
                                .filter(|&i| matches!(self.elements.get(i), Some(CanvasElement::Text(_))));
                            return self.start_text_edit(world, existing);
                        }
                        let width = DrawTool::Pen.stroke_width(self.size);
                        self.active_element = Some(CanvasElement::Shape(ShapeElement {
                            kind: self.shape_kind,
                            ink: self.ink,
                            width,
                            start: world,
                            end: world,
                        }));
                    }
                    Tool::Pen | Tool::Marker | Tool::Highlighter => {
                        self.selected.clear();
                        if let Some(draw_tool) = self.tool.as_draw_tool() {
                            let width = draw_tool.stroke_width(self.size);
                            self.active_element = Some(CanvasElement::Freehand(
                                FreehandStroke::new(draw_tool, self.ink, width, world),
                            ));
                        }
                    }
                    Tool::Hand => {}
                }
            }
            Message::Canvas(CanvasMessage::PointerMove { world }) => match self.tool {
                Tool::Select => {
                    if let Some((anchor, orig_dist, orig_items)) = &self.resizing {
                        let curr_dist = (world.x - anchor.x).hypot(world.y - anchor.y).max(6.0);
                        let factor = curr_dist / *orig_dist;
                        for (idx, orig_el) in orig_items {
                            if let Some(slot) = self.elements.get_mut(*idx) {
                                let mut scaled = orig_el.clone();
                                scaled.scale_from_anchor(*anchor, factor);
                                *slot = scaled;
                            }
                        }
                    } else if self.dragging_selection {
                        if let Some(prev) = self.drag_last_world {
                            let delta = Vector::new(world.x - prev.x, world.y - prev.y);
                            if !self.drag_pushed_history && (delta.x.abs() > 0.4 || delta.y.abs() > 0.4) {
                                self.history.push(self.elements.clone());
                                self.drag_pushed_history = true;
                            }
                            for &idx in &self.selected {
                                if let Some(el) = self.elements.get_mut(idx) {
                                    el.translate(delta);
                                }
                            }
                            self.drag_last_world = Some(world);
                        }
                    } else if let Some((start, _)) = self.marquee {
                        self.marquee = Some((start, world));
                        let box_rect = Rectangle {
                            x: start.x.min(world.x),
                            y: start.y.min(world.y),
                            width: (world.x - start.x).abs(),
                            height: (world.y - start.y).abs(),
                        };
                        self.selected = self
                            .elements
                            .iter()
                            .enumerate()
                            .filter(|(_, el)| rects_intersect(box_rect, el.bounds()))
                            .map(|(i, _)| i)
                            .collect();
                    }
                }
                Tool::Eraser => {
                    if self.erasing_drag {
                        self.erase_at(world);
                    } else {
                        self.hovered_erase = find_element_at(&self.elements, world, self.camera.zoom);
                    }
                }
                Tool::Shape => {
                    if let Some(CanvasElement::Shape(s)) = &mut self.active_element {
                        s.update_end(world, self.shift_held);
                    }
                }
                Tool::Pen | Tool::Marker | Tool::Highlighter => {
                    if let Some(CanvasElement::Freehand(s)) = &mut self.active_element {
                        s.push_smoothed(world, self.smoothing, self.camera.zoom);
                    }
                }
                Tool::Hand => {}
            },
            Message::Canvas(CanvasMessage::PointerUp) => {
                let mutated = self.drag_pushed_history || self.resizing.is_some();
                self.dragging_selection = false;
                self.drag_last_world = None;
                self.drag_pushed_history = false;
                self.resizing = None;
                self.marquee = None;
                self.erasing_drag = false;
                if let Some(el) = self.active_element.take() {
                    let keep = match &el {
                        CanvasElement::Shape(s) => {
                            (s.end.x - s.start.x).hypot(s.end.y - s.start.y) >= 3.0
                        }
                        _ => true,
                    };
                    if keep {
                        self.history.push(self.elements.clone());
                        self.elements.push(el);
                        self.mark_scene_dirty();
                    }
                } else if mutated {
                    self.mark_scene_dirty();
                }
            }
            Message::Canvas(CanvasMessage::OpenQuickMenu { screen, viewport }) => {
                if !self.editing_toolbar {
                    self.last_viewport = viewport;
                    self.settings_open = false;
                    self.pen_popover_open = false;
                    self.shape_popover_open = false;
                    let menu_w = 256.0_f32;
                    let menu_h = 265.0_f32;
                    let pad = 12.0_f32;
                    let x = (screen.x - menu_w * 0.5).clamp(pad, (viewport.width - menu_w - pad).max(pad));
                    let y = (screen.y + 10.0).clamp(pad, (viewport.height - menu_h - pad).max(pad));
                    self.quick_menu_open = true;
                    self.quick_menu_pos = Some(Point::new(x, y));
                }
            }
            Message::ToggleTheme => {
                self.theme_mode = self.theme_mode.toggle();
                win_frame::apply_window_theme(self.theme_mode);
                self.save_config();
            }
            Message::ToggleSettings => {
                self.exit_edit_toolbar();
                let next = !self.settings_open;
                self.close_popovers();
                self.settings_open = next;
            }
            Message::ToggleQuickMenu => {
                let next = !(self.quick_menu_open && self.quick_menu_pos.is_none());
                self.close_popovers();
                self.quick_menu_open = next;
                self.quick_menu_pos = None;
            }
            Message::TogglePenPopover => {
                let next = !self.pen_popover_open;
                self.close_popovers();
                self.pen_popover_open = next;
            }
            Message::ToggleShapePopover => {
                let already_shape = self.tool == Tool::Shape;
                self.tool = Tool::Shape;
                self.selected.clear();
                let next = !(already_shape && self.shape_popover_open);
                self.close_popovers();
                self.shape_popover_open = next;
            }
            Message::ToggleCustomPicker => {
                self.custom_picker_open = !self.custom_picker_open;
            }
            Message::ToggleShortcuts => {
                self.shortcuts_open = !self.shortcuts_open;
            }
            Message::SetPaper(paper) => {
                self.paper = paper;
                self.save_config();
            }
            Message::SetDockStyle(style) => {
                self.dock_style = style;
                self.pen_popover_open = false;
                self.shape_popover_open = false;
                self.quick_menu_open = false;
                self.save_config();
            }
            Message::SetDockPos(pos) => {
                self.dock_pos = pos;
                self.save_config();
            }
            Message::DockHover(hovered) => {
                self.dock_hovered = hovered;
            }
            Message::EnterEditToolbar => {
                self.close_popovers();
                if self.dock_style == DockStyle::Bubble {
                    self.previous_style_before_edit = Some(DockStyle::Bubble);
                    self.dock_style = DockStyle::Full;
                }
                self.editing_toolbar = true;
            }
            Message::ExitEditToolbar => {
                self.exit_edit_toolbar();
            }
            Message::MoveToolSlot(idx, delta) => {
                let target = idx as isize + delta;
                if target >= 0 && (target as usize) < self.toolbar_slots.len() {
                    self.toolbar_slots.swap(idx, target as usize);
                    self.save_config();
                }
            }
            Message::SetToolVisible(id, visible) => {
                let visible_count = self.toolbar_slots.iter().filter(|t| t.visible).count();
                if !visible && visible_count <= 1 {
                    return Task::none();
                }
                if let Some(slot) = self.toolbar_slots.iter_mut().find(|t| t.id == id) {
                    slot.visible = visible;
                    if !visible && slot.tool() == Some(self.tool) {
                        if let Some(fallback) = self
                            .toolbar_slots
                            .iter()
                            .find(|t| t.visible)
                            .and_then(|t| t.tool())
                        {
                            self.tool = fallback;
                        }
                    }
                }
                self.save_config();
            }
            Message::ResetToolbar => {
                self.toolbar_slots = default_toolbar_slots();
                self.save_config();
            }
            Message::SetTool(tool) => {
                self.commit_text_edit();
                self.tool = tool;
                self.hovered_erase = None;
                if tool != Tool::Select {
                    self.selected.clear();
                }
                self.pen_popover_open = false;
                self.shape_popover_open = false;
            }
            Message::SetShapeKind(kind) => {
                self.commit_text_edit();
                self.shape_kind = kind;
                self.tool = Tool::Shape;
                self.selected.clear();
                self.shape_popover_open = false;
            }
            Message::SetInk(ink) => {
                self.ink = ink;
                if matches!(self.tool, Tool::Select | Tool::Eraser | Tool::Hand) {
                    self.tool = Tool::Pen;
                }
            }
            Message::SetSize(size) => {
                self.size = size;
            }
            Message::SetSmoothing(val) => {
                self.smoothing = val.clamp(0.0, 1.0);
                self.save_config();
            }
            Message::CustomHexChanged(val) => {
                self.custom_hex_input = val;
                if let Some(rgb) = InkColor::parse_hex(&self.custom_hex_input) {
                    self.ink = InkColor::Custom(rgb);
                }
            }
            Message::SaveCustomColor => {
                if let Some(rgb) = InkColor::parse_hex(&self.custom_hex_input) {
                    if !self.custom_palette.contains(&rgb) {
                        self.custom_palette.push(rgb);
                    }
                    self.ink = InkColor::Custom(rgb);
                    self.custom_hex_input = InkColor::format_hex(rgb);
                    self.save_config();
                }
            }
            Message::InlineTextChanged(val) => {
                if let Some(session) = &mut self.text_edit {
                    session.draft = val;
                }
            }
            Message::CommitInlineText => {
                self.commit_text_edit();
            }
            Message::DeleteSelected => {
                self.delete_selected();
            }
            Message::PasteImage => {
                if let Some((pw, ph, rgba, w, h)) = clipboard::read_clipboard_image_rgba() {
                    let media_id = self.media.store_rgba(pw, ph, rgba);
                    let center = self.camera.screen_to_world(
                        Point::new(
                            self.last_viewport.width * 0.5,
                            self.last_viewport.height * 0.5,
                        ),
                        self.last_viewport,
                    );
                    self.history.push(self.elements.clone());
                    let idx = self.elements.len();
                    self.elements.push(CanvasElement::Image(ImageElement {
                        media_id,
                        position: Point::new(center.x - w * 0.5, center.y - h * 0.5),
                        width: w,
                        height: h,
                    }));
                    self.tool = Tool::Select;
                    self.selected = vec![idx];
                    self.mark_scene_dirty();
                }
            }
            Message::Undo => {
                if let Some(prev) = self.history.undo(self.elements.clone()) {
                    self.elements = prev;
                    self.selected.clear();
                    self.sync_media_cache();
                    self.mark_scene_dirty();
                }
            }
            Message::Redo => {
                if let Some(next) = self.history.redo(self.elements.clone()) {
                    self.elements = next;
                    self.selected.clear();
                    self.sync_media_cache();
                    self.mark_scene_dirty();
                }
            }
            Message::ClearCanvas => {
                if !self.elements.is_empty() {
                    self.history.push(self.elements.clone());
                    self.elements.clear();
                    self.selected.clear();
                    self.mark_scene_dirty();
                }
                self.quick_menu_open = false;
            }
            Message::ZoomIn => {
                self.camera.set_zoom(self.camera.zoom * 1.15);
                self.sync_media_cache();
                self.mark_scene_dirty();
                self.trigger_zoom_hud();
            }
            Message::ZoomOut => {
                self.camera.set_zoom(self.camera.zoom / 1.15);
                self.sync_media_cache();
                self.mark_scene_dirty();
                self.trigger_zoom_hud();
            }
            Message::ResetZoom => {
                self.camera.reset();
                self.sync_media_cache();
                self.mark_scene_dirty();
                self.trigger_zoom_hud();
            }
            Message::ZoomHudTick(now) => {
                if !self.frame_synced {
                    win_frame::apply_window_theme(self.theme_mode);
                    self.frame_synced = true;
                }
                if let Some(until) = self.zoom_hud_until {
                    if now >= until {
                        self.zoom_hud_until = None;
                    }
                }
                if let Some(until) = self.focus_hint_until {
                    if now >= until {
                        self.focus_hint_until = None;
                    }
                }
                if let Some(since) = self.scene_dirty_since {
                    if now.duration_since(since) >= Duration::from_millis(500) {
                        scene::save_scene(&self.elements, &self.camera);
                        self.scene_dirty_since = None;
                    }
                }
            }
            Message::WindowEvent(ev) => match ev {
                window::Event::Resized(size) => {
                    if size.width >= 360.0 && size.height >= 280.0 {
                        self.last_viewport = size;
                        self.sync_media_cache();
                        self.save_config();
                    }
                }
                window::Event::Moved(pos) => {
                    if pos.x > -2000.0 && pos.y > -2000.0 {
                        self.window_pos = Some(pos);
                        self.save_config();
                    }
                }
                window::Event::CloseRequested => {
                    if self.scene_dirty_since.is_some() {
                        scene::save_scene(&self.elements, &self.camera);
                        self.scene_dirty_since = None;
                    }
                }
                _ => {}
            },
            Message::KeyPressed(key, modifiers) => {
                if key == keyboard::Key::Named(Named::Shift) {
                    self.shift_held = true;
                }
                if self.text_edit.is_some() {
                    if key == keyboard::Key::Named(Named::Escape) {
                        self.commit_text_edit();
                    }
                    return Task::none();
                }
                if key == keyboard::Key::Named(Named::Space) {
                    self.space_held = true;
                } else if key == keyboard::Key::Named(Named::Escape) {
                    if self.editing_toolbar {
                        self.exit_edit_toolbar();
                    } else if self.ui_hidden {
                        self.ui_hidden = false;
                        self.focus_hint_until = None;
                    } else {
                        self.close_popovers();
                        self.selected.clear();
                    }
                } else if matches!(
                    key,
                    keyboard::Key::Named(Named::Delete | Named::Backspace)
                ) && !self.selected.is_empty()
                {
                    self.delete_selected();
                } else if modifiers.command() {
                    if let keyboard::Key::Character(ref c) = key {
                        match c.to_lowercase().as_str() {
                            "z" if modifiers.shift() => {
                                if let Some(next) = self.history.redo(self.elements.clone()) {
                                    self.elements = next;
                                    self.selected.clear();
                                    self.sync_media_cache();
                                    self.mark_scene_dirty();
                                }
                            }
                            "z" => {
                                if let Some(prev) = self.history.undo(self.elements.clone()) {
                                    self.elements = prev;
                                    self.selected.clear();
                                    self.sync_media_cache();
                                    self.mark_scene_dirty();
                                }
                            }
                            "y" => {
                                if let Some(next) = self.history.redo(self.elements.clone()) {
                                    self.elements = next;
                                    self.selected.clear();
                                    self.sync_media_cache();
                                    self.mark_scene_dirty();
                                }
                            }
                            "v" => return self.update(Message::PasteImage),
                            "h" => {
                                self.ui_hidden = !self.ui_hidden;
                                self.close_popovers();
                                self.exit_edit_toolbar();
                                self.focus_hint_until = if self.ui_hidden {
                                    Some(Instant::now() + Duration::from_millis(1800))
                                } else {
                                    None
                                };
                            }
                            _ => {}
                        }
                    }
                } else if !self.custom_picker_open {
                    if let keyboard::Key::Character(ref c) = key {
                        let ch = c.to_lowercase();
                        if let Ok(num) = ch.parse::<usize>() {
                            if (1..=9).contains(&num) {
                                let numbered: Vec<Tool> = self
                                    .toolbar_slots
                                    .iter()
                                    .filter(|s| s.visible && s.id != "hand")
                                    .filter_map(|s| s.tool())
                                    .collect();
                                if let Some(&t) = numbered.get(num - 1) {
                                    self.tool = t;
                                }
                            }
                        } else if ch == "e" {
                            self.tool = Tool::Eraser;
                        } else if ch == "t" {
                            self.shape_kind = ShapeKind::Text;
                            self.tool = Tool::Shape;
                        }
                    }
                }
            }
            Message::KeyReleased(key) => {
                if key == keyboard::Key::Named(Named::Space) {
                    self.space_held = false;
                } else if key == keyboard::Key::Named(Named::Shift) {
                    self.shift_held = false;
                }
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let pal = self.theme_mode.palette();

        let main_canvas = canvas(InfiniteCanvas {
            camera: &self.camera,
            theme_mode: self.theme_mode,
            paper: self.paper,
            tool: self.tool,
            shape_kind: self.shape_kind,
            space_held: self.space_held,
            elements: &self.elements,
            media: &self.media,
            active_element: self.active_element.as_ref(),
            selected: &self.selected,
            hovered_erase: self.hovered_erase,
            marquee: self.marquee,
            editing_text_idx: self.text_edit.as_ref().and_then(|s| s.edit_index),
        })
        .width(Length::Fill)
        .height(Length::Fill);

        let canvas_layer: Element<'_, CanvasMessage> = main_canvas.into();
        let canvas_layer: Element<'_, Message> = canvas_layer.map(Message::Canvas);

        let mut layers = stack![canvas_layer];

        if !self.ui_hidden {
            // Top-right pill: Theme + Settings
            let theme_icon = match self.theme_mode {
                ThemeMode::Dark => icons::icon(icons::SUN, 18.0, pal.text_secondary),
                ThemeMode::Light => icons::icon(icons::MOON, 18.0, pal.text_secondary),
            };
            let settings_icon = icons::icon(
                icons::SETTINGS,
                18.0,
                if self.settings_open {
                    pal.accent
                } else {
                    pal.text_secondary
                },
            );

            let top_right_pill = container(
                row![
                    icon_button(theme_icon, false, true, 32.0, pal, Message::ToggleTheme),
                    icon_button(
                        settings_icon,
                        self.settings_open,
                        true,
                        32.0,
                        pal,
                        Message::ToggleSettings
                    ),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding(5)
            .style(move |_| pill_style(pal.surface, pal.border));

            let mut right_col = column![top_right_pill]
                .align_x(Alignment::End)
                .spacing(10);
            if self.settings_open {
                right_col = right_col.push(self.view_settings_popover(pal));
            }

            let top_right_overlay = container(right_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::End)
                .align_y(Alignment::Start)
                .padding(Padding::from(16));

            // Dock renders below Settings so Settings popover never gets covered when dock is on Right
            layers = layers
                .push(self.view_dock_overlay(pal))
                .push(top_right_overlay);

            // Right-click Quick Menu positioned directly at the cursor
            if self.quick_menu_open {
                if let Some(pos) = self.quick_menu_pos {
                    let floating_menu = container(self.view_quick_menu(pal))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .padding(Padding {
                            top: pos.y,
                            left: pos.x,
                            right: 0.0,
                            bottom: 0.0,
                        });
                    layers = layers.push(floating_menu);
                }
            }

            // Floating Selection Action Pill (top-center when items are selected)
            if !self.selected.is_empty() && self.marquee.is_none() {
                let n = self.selected.len();
                let label = if n == 1 {
                    String::from("1 item")
                } else {
                    format!("{n} items")
                };
                let sel_pill = container(
                    row![
                        text(label)
                            .size(12)
                            .font(font_medium())
                            .color(pal.text_secondary),
                        icon_button(
                            icons::icon(icons::TRASH, 15.0, pal.text_secondary),
                            false,
                            true,
                            28.0,
                            pal,
                            Message::DeleteSelected,
                        ),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding(Padding {
                    top: 4.0,
                    right: 6.0,
                    bottom: 4.0,
                    left: 12.0,
                })
                .style(move |_| pill_style(pal.surface, pal.border));

                let sel_overlay = container(sel_pill)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(if self.dock_pos == DockPos::Top {
                        Alignment::End
                    } else {
                        Alignment::Start
                    })
                    .padding(Padding::from(16));
                layers = layers.push(sel_overlay);
            }
        } else if self.focus_hint_until.is_some() {
            // Ephemeral toast on entering Focus Mode — clean divider + keycap badge, no middle dot
            let esc_chip = container(
                text("Esc")
                    .size(10.5)
                    .font(font_semibold())
                    .color(pal.text_primary),
            )
            .padding([2, 6])
            .style(move |_| container::Style {
                background: Some(Background::Color(pal.surface_subtle)),
                border: Border {
                    color: pal.border_strong,
                    width: 1.0,
                    radius: 5.0.into(),
                },
                ..container::Style::default()
            });

            let toast = container(
                row![
                    text("Focus Mode")
                        .size(12)
                        .font(font_medium())
                        .color(pal.text_primary),
                    container(Space::new(1.0, 14.0)).style(move |_| container::Style {
                        background: Some(Background::Color(pal.border_strong)),
                        ..container::Style::default()
                    }),
                    esc_chip,
                    text("to exit")
                        .size(11.5)
                        .color(pal.text_muted),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([7, 13])
            .style(move |_| pill_style(pal.surface_popover, pal.border));

            layers = layers.push(
                container(toast)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Start)
                    .padding(Padding::from(18)),
            );
        }

        // Frameless inline Text Input overlay (matching index.html design)
        if let Some(session) = &self.text_edit {
            let screen = self
                .camera
                .world_to_screen(session.world_pos, self.last_viewport);
            let input_x = screen.x.max(12.0);
            let input_y = screen.y.max(12.0);
            let font_px = (session.font_size * self.camera.zoom).clamp(12.0, 48.0);
            let ink_col = session.ink.resolve(self.theme_mode);
            let dynamic_w = ((session.draft.chars().count().max(5) as f32) * font_px * 0.64 + 26.0)
                .clamp(96.0, 480.0);

            let editor = text_input("Type...", &session.draft)
                .id(text_input::Id::new(TEXT_INPUT_ID))
                .on_input(Message::InlineTextChanged)
                .on_submit(Message::CommitInlineText)
                .font(font_medium())
                .size(font_px)
                .padding([2, 6])
                .width(Length::Fixed(dynamic_w))
                .style(move |_, _| text_input::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border {
                        color: Color { a: 0.55, ..pal.accent },
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    icon: pal.text_muted,
                    placeholder: pal.text_muted,
                    value: ink_col,
                    selection: pal.surface_active,
                });

            let text_overlay = container(editor)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: input_y,
                    left: input_x,
                    right: 0.0,
                    bottom: 0.0,
                });
            layers = layers.push(text_overlay);
        }

        // Frameless ephemeral Zoom HUD in bottom-right corner
        if self.zoom_hud_until.is_some() {
            let pct = self.camera.zoom_percent();
            let fill_w = 52.0 * self.camera.zoom_bar_ratio();

            let readout = row![
                text(format!("{pct}"))
                    .size(22)
                    .font(font_medium())
                    .color(pal.text_primary),
                text("%").size(12).font(font_medium()).color(pal.text_muted),
            ]
            .spacing(1)
            .align_y(Alignment::End);

            let bar_fill = container(Space::new(fill_w, 2.0)).style(move |_| container::Style {
                background: Some(Background::Color(pal.accent)),
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            });

            let bar_track = container(bar_fill)
                .width(Length::Fixed(52.0))
                .height(Length::Fixed(2.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(pal.border_strong)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                });

            let hud = container(
                column![readout, bar_track]
                    .align_x(Alignment::End)
                    .spacing(5),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 26.0,
                bottom: 22.0,
                left: 0.0,
            });

            layers = layers.push(hud);
        }

        layers.into()
    }

    fn view_dock_overlay(&self, pal: crate::theme::Palette) -> Element<'_, Message> {
        let vertical = self.dock_pos.is_vertical();
        let show_dock = match self.dock_style {
            DockStyle::Autohide => {
                self.dock_hovered
                    || self.editing_toolbar
                    || self.pen_popover_open
                    || self.shape_popover_open
                    || self.quick_menu_open
            }
            _ => true,
        };

        let dock_widget: Element<'_, Message> = if !show_dock {
            // Sleek edge peek handle for Auto-hide
            let (w, h) = if vertical { (4.0, 44.0) } else { (44.0, 4.0) };
            container(Space::new(w, h))
                .style(move |_| container::Style {
                    background: Some(Background::Color(pal.border_strong)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into()
        } else if self.dock_style == DockStyle::Bubble && !self.editing_toolbar {
            self.view_bubble_pill(pal, vertical)
        } else {
            self.view_toolbar_pill(pal, vertical)
        };

        let popover_widget: Option<Element<'_, Message>> = if self.editing_toolbar {
            Some(self.view_edit_tray(pal))
        } else if self.quick_menu_open && self.quick_menu_pos.is_none() {
            Some(self.view_quick_menu(pal))
        } else if self.pen_popover_open {
            Some(self.view_pen_popover(pal))
        } else if self.shape_popover_open {
            Some(self.view_shape_popover(pal, vertical))
        } else {
            None
        };

        let combined: Element<'_, Message> = match (self.dock_pos, popover_widget) {
            (DockPos::Bottom, Some(pop)) => column![pop, dock_widget]
                .spacing(10)
                .align_x(Alignment::Center)
                .into(),
            (DockPos::Top, Some(pop)) => column![dock_widget, pop]
                .spacing(10)
                .align_x(Alignment::Center)
                .into(),
            (DockPos::Left, Some(pop)) => row![dock_widget, pop]
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            (DockPos::Right, Some(pop)) => row![pop, dock_widget]
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            (_, None) => dock_widget,
        };

        let interactive: Element<'_, Message> = if self.dock_style == DockStyle::Autohide {
            mouse_area(container(combined).padding(6))
                .on_enter(Message::DockHover(true))
                .on_exit(Message::DockHover(false))
                .into()
        } else {
            combined
        };

        let (align_x, align_y) = match self.dock_pos {
            DockPos::Top => (Alignment::Center, Alignment::Start),
            DockPos::Bottom => (Alignment::Center, Alignment::End),
            DockPos::Left => (Alignment::Start, Alignment::Center),
            DockPos::Right => (Alignment::End, Alignment::Center),
        };

        container(interactive)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(align_x)
            .align_y(align_y)
            .padding(Padding::from(16))
            .into()
    }

    fn view_bubble_pill(&self, pal: crate::theme::Palette, vertical: bool) -> Element<'_, Message> {
        let active_ink_color = self.ink.resolve(self.theme_mode);
        let active_tool_bytes = tool_icon_bytes(self.tool, self.shape_kind);

        let bubble_main = button(stack![
            container(icons::icon(active_tool_bytes, 18.0, pal.text_primary))
                .width(Length::Fixed(38.0))
                .height(Length::Fixed(38.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
            container(
                container(Space::new(10.0, 10.0)).style(move |_| container::Style {
                    background: Some(Background::Color(active_ink_color)),
                    border: Border {
                        color: pal.surface,
                        width: 1.5,
                        radius: 999.0.into(),
                    },
                    ..container::Style::default()
                })
            )
            .width(Length::Fixed(38.0))
            .height(Length::Fixed(38.0))
            .align_x(Alignment::End)
            .align_y(Alignment::End)
            .padding(1),
        ])
        .padding(0)
        .style(move |_, status| {
            let border_color =
                if self.quick_menu_open || matches!(status, button::Status::Hovered) {
                    pal.accent
                } else {
                    pal.accent_ring
                };
            button::Style {
                background: Some(Background::Color(pal.surface_popover)),
                border: Border {
                    color: border_color,
                    width: 1.8,
                    radius: 999.0.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Message::ToggleQuickMenu);

        let can_undo = self.history.can_undo();
        let undo_color = if can_undo {
            pal.text_secondary
        } else {
            pal.text_muted
        };
        let bubble_undo = icon_button(
            icons::icon(icons::UNDO, 16.0, undo_color),
            false,
            can_undo,
            32.0,
            pal,
            Message::Undo,
        );

        let inner: Element<'_, Message> = if vertical {
            column![bubble_main, bubble_undo]
                .spacing(4)
                .align_x(Alignment::Center)
                .into()
        } else {
            row![bubble_main, bubble_undo]
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
        };

        container(inner)
            .padding(5)
            .style(move |_| container::Style {
                background: Some(Background::Color(pal.surface)),
                border: Border {
                    color: pal.border,
                    width: 1.25,
                    radius: 999.0.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.32),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 18.0,
                },
                ..container::Style::default()
            })
            .into()
    }

    fn view_toolbar_pill(
        &self,
        pal: crate::theme::Palette,
        vertical: bool,
    ) -> Element<'_, Message> {
        let compact = self.dock_style == DockStyle::Compact && !self.editing_toolbar;
        let btn_size = if compact { 28.0 } else { 34.0 };
        let icon_px = if compact { 15.0 } else { 17.0 };

        let visible_indices: Vec<usize> = self
            .toolbar_slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.visible && (!compact || !s.is_secondary()))
            .map(|(i, _)| i)
            .collect();
        let can_remove = self.toolbar_slots.iter().filter(|s| s.visible).count() > 1;

        let mut items: Vec<Element<'_, Message>> = Vec::new();

        for (pos_in_visible, &slot_idx) in visible_indices.iter().enumerate() {
            let slot = &self.toolbar_slots[slot_idx];
            let Some(tool) = slot.tool() else { continue };
            let bytes = tool_icon_bytes(tool, self.shape_kind);

            if self.editing_toolbar {
                let prev_arrow = if vertical { "↑" } else { "←" };
                let next_arrow = if vertical { "↓" } else { "→" };
                let can_prev = pos_in_visible > 0;
                let can_next = pos_in_visible + 1 < visible_indices.len();

                let mut controls = row![].spacing(2).align_y(Alignment::Center);
                if can_prev {
                    let prev_slot = visible_indices[pos_in_visible - 1];
                    let delta = prev_slot as isize - slot_idx as isize;
                    controls = controls.push(
                        button(text(prev_arrow).size(10).color(pal.text_secondary))
                            .padding([1, 4])
                            .style(move |_, _| mini_chip_style(pal))
                            .on_press(Message::MoveToolSlot(slot_idx, delta)),
                    );
                }
                if can_next {
                    let next_slot = visible_indices[pos_in_visible + 1];
                    let delta = next_slot as isize - slot_idx as isize;
                    controls = controls.push(
                        button(text(next_arrow).size(10).color(pal.text_secondary))
                            .padding([1, 4])
                            .style(move |_, _| mini_chip_style(pal))
                            .on_press(Message::MoveToolSlot(slot_idx, delta)),
                    );
                }
                if can_remove {
                    controls = controls.push(
                        button(text("×").size(11).font(font_semibold()).color(Color::WHITE))
                            .padding([0, 4])
                            .style(|_, _| button::Style {
                                background: Some(Background::Color(Color::from_rgb8(0xE1, 0x1D, 0x48))),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Border::default()
                                },
                                ..button::Style::default()
                            })
                            .on_press(Message::SetToolVisible(slot.id.clone(), false)),
                    );
                }

                let edit_cell = container(
                    column![
                        icons::icon(bytes, 16.0, pal.text_primary),
                        controls,
                    ]
                    .spacing(3)
                    .align_x(Alignment::Center),
                )
                .padding([4, 5])
                .style(move |_| container::Style {
                    background: Some(Background::Color(pal.surface_subtle)),
                    border: Border {
                        color: pal.border_strong,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                });
                items.push(edit_cell.into());
            } else {
                let active = self.tool == tool;
                let fg = if active { pal.accent } else { pal.text_secondary };
                let msg = if tool == Tool::Shape {
                    Message::ToggleShapePopover
                } else {
                    Message::SetTool(tool)
                };
                items.push(
                    icon_button(
                        icons::icon(bytes, icon_px, fg),
                        active,
                        true,
                        btn_size,
                        pal,
                        msg,
                    )
                    .into(),
                );
            }
        }

        if !self.editing_toolbar {
            // Divider
            items.push(dock_divider(vertical, pal.border));

            // Ink swatch trigger
            let ink_col = self.ink.resolve(self.theme_mode);
            let ink_btn = button(
                container(
                    container(Space::new(17.0, 17.0)).style(move |_| container::Style {
                        background: Some(Background::Color(ink_col)),
                        border: Border {
                            color: pal.border_strong,
                            width: 1.5,
                            radius: 999.0.into(),
                        },
                        ..container::Style::default()
                    }),
                )
                .width(Length::Fixed(btn_size))
                .height(Length::Fixed(btn_size))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
            )
            .padding(0)
            .style(move |_, status| button::Style {
                background: if self.pen_popover_open {
                    Some(Background::Color(pal.surface_active))
                } else if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(pal.surface_hover))
                } else {
                    None
                },
                border: Border {
                    color: if self.pen_popover_open {
                        pal.accent_ring
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if self.pen_popover_open { 1.0 } else { 0.0 },
                    radius: 9.0.into(),
                },
                ..button::Style::default()
            })
            .on_press(Message::TogglePenPopover);
            items.push(ink_btn.into());

            // Divider
            items.push(dock_divider(vertical, pal.border));

            // Undo (+ Redo & Clear in Full/Autohide)
            let can_undo = self.history.can_undo();
            items.push(
                icon_button(
                    icons::icon(
                        icons::UNDO,
                        icon_px,
                        if can_undo { pal.text_secondary } else { pal.text_muted },
                    ),
                    false,
                    can_undo,
                    btn_size,
                    pal,
                    Message::Undo,
                )
                .into(),
            );

            if !compact {
                let can_redo = self.history.can_redo();
                items.push(
                    icon_button(
                        icons::icon(
                            icons::REDO,
                            icon_px,
                            if can_redo { pal.text_secondary } else { pal.text_muted },
                        ),
                        false,
                        can_redo,
                        btn_size,
                        pal,
                        Message::Redo,
                    )
                    .into(),
                );
                let can_clear = !self.elements.is_empty();
                items.push(
                    icon_button(
                        icons::icon(
                            icons::TRASH,
                            icon_px,
                            if can_clear { pal.text_secondary } else { pal.text_muted },
                        ),
                        false,
                        can_clear,
                        btn_size,
                        pal,
                        Message::ClearCanvas,
                    )
                    .into(),
                );
            }
        }

        let spacing = if compact { 2 } else { 4 };
        let body: Element<'_, Message> = if vertical {
            column(items).spacing(spacing).align_x(Alignment::Center).into()
        } else {
            row(items).spacing(spacing).align_y(Alignment::Center).into()
        };

        let border_col = if self.editing_toolbar {
            pal.accent
        } else {
            pal.border
        };
        let border_w = if self.editing_toolbar { 1.8 } else { 1.25 };

        container(body)
            .padding(if compact { 4 } else { 5 })
            .style(move |_| container::Style {
                background: Some(Background::Color(pal.surface)),
                border: Border {
                    color: border_col,
                    width: border_w,
                    radius: 13.0.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 18.0,
                },
                ..container::Style::default()
            })
            .into()
    }

    fn view_edit_tray(&self, pal: crate::theme::Palette) -> Element<'_, Message> {
        let hidden: Vec<&ToolSlot> = self.toolbar_slots.iter().filter(|s| !s.visible).collect();
        let mut tray = row![].spacing(8).align_y(Alignment::Center);

        if hidden.is_empty() {
            tray = tray.push(
                text("Use arrows to reorder, × to remove")
                    .size(11.5)
                    .color(pal.text_muted),
            );
        } else {
            tray = tray.push(text("Add back:").size(11.5).color(pal.text_muted));
            for slot in hidden {
                let id = slot.id.clone();
                let icon_bytes = slot
                    .tool()
                    .map(|t| tool_icon_bytes(t, self.shape_kind))
                    .unwrap_or(icons::PEN);
                tray = tray.push(
                    button(
                        row![
                            icons::icon(icon_bytes, 14.0, pal.text_secondary),
                            text(format!("+{}", slot.label()))
                                .size(11.5)
                                .font(font_medium())
                                .color(pal.text_primary),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 9])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(
                            if matches!(status, button::Status::Hovered) {
                                pal.surface_active
                            } else {
                                pal.surface_subtle
                            },
                        )),
                        border: Border {
                            color: pal.border_strong,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    })
                    .on_press(Message::SetToolVisible(id, true)),
                );
            }
        }

        tray = tray
            .push(
                button(text("Reset").size(11.5).font(font_medium()).color(pal.text_secondary))
                    .padding([5, 10])
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(pal.surface_hover))
                        } else {
                            None
                        },
                        border: Border {
                            color: pal.border,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    })
                    .on_press(Message::ResetToolbar),
            )
            .push(
                button(text("Done").size(11.5).font(font_semibold()).color(Color::WHITE))
                    .padding([5, 12])
                    .style(move |_, _| button::Style {
                        background: Some(Background::Color(pal.accent)),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    })
                    .on_press(Message::ExitEditToolbar),
            );

        container(tray)
            .padding([8, 12])
            .style(move |_| pill_style(pal.surface_popover, pal.border))
            .into()
    }

    fn view_shape_popover(&self, pal: crate::theme::Palette, vertical: bool) -> Element<'_, Message> {
        let btns: Vec<Element<'_, Message>> = ShapeKind::ALL
            .iter()
            .map(|&sk| {
                let active = self.shape_kind == sk;
                let fg = if active { pal.accent } else { pal.text_secondary };
                icon_button(
                    icons::icon(shape_icon_bytes(sk), 16.0, fg),
                    active,
                    true,
                    32.0,
                    pal,
                    Message::SetShapeKind(sk),
                )
                .into()
            })
            .collect();

        let body: Element<'_, Message> = if vertical {
            column(btns).spacing(4).into()
        } else {
            row(btns).spacing(4).into()
        };

        container(body)
            .padding(5)
            .style(move |_| pill_style(pal.surface_popover, pal.border))
            .into()
    }

    fn view_pen_popover(&self, pal: crate::theme::Palette) -> Element<'_, Message> {
        let mut content = column![text("COLOR").size(10).font(font_semibold()).color(pal.text_muted)].spacing(8);
        content = content.push(self.view_color_swatches(pal));
        if let Some(drawer) = self.view_custom_color_drawer(pal) {
            content = content.push(drawer);
        }
        content = content
            .push(text("STROKE").size(10).font(font_semibold()).color(pal.text_muted))
            .push(self.view_size_row(pal))
            .push(self.view_smoothing_section(pal));

        container(content)
            .width(Length::Fixed(244.0))
            .padding(12)
            .style(move |_| pill_style(pal.surface_popover, pal.border))
            .into()
    }

    fn view_quick_menu(&self, pal: crate::theme::Palette) -> Element<'_, Message> {
        // Quick tools follow user's custom toolbar order & visibility (excluding Hand)
        let quick_tools: Vec<Tool> = self
            .toolbar_slots
            .iter()
            .filter(|s| s.visible && s.id != "hand")
            .filter_map(|s| s.tool())
            .collect();

        let mut tools_row = row![].spacing(4).align_y(Alignment::Center);
        for t in quick_tools {
            let active = self.tool == t;
            let bytes = tool_icon_bytes(t, self.shape_kind);
            let fg = if active { pal.accent } else { pal.text_secondary };
            tools_row = tools_row.push(
                button(
                    container(icons::icon(bytes, 16.0, fg))
                        .width(Length::Fill)
                        .height(Length::Fixed(34.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(0)
                .style(move |_, status| {
                    let bg = if active {
                        pal.surface_active
                    } else if matches!(status, button::Status::Hovered) {
                        pal.surface_hover
                    } else {
                        pal.surface_subtle
                    };
                    button::Style {
                        background: Some(Background::Color(bg)),
                        border: Border {
                            color: if active { pal.accent_ring } else { pal.border },
                            width: 1.0,
                            radius: 9.0.into(),
                        },
                        ..button::Style::default()
                    }
                })
                .on_press(Message::SetTool(t)),
            );
        }

        let mut content = column![tools_row].spacing(10);

        if self.tool == Tool::Shape {
            let mut shapes_row = row![].spacing(4).align_y(Alignment::Center);
            for sk in ShapeKind::ALL {
                let active = self.shape_kind == sk;
                let fg = if active { pal.accent } else { pal.text_secondary };
                shapes_row = shapes_row.push(
                    button(
                        container(icons::icon(shape_icon_bytes(sk), 15.0, fg))
                            .width(Length::Fill)
                            .height(Length::Fixed(30.0))
                            .align_x(Alignment::Center)
                            .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(0)
                    .style(move |_, status| {
                        let bg = if active {
                            pal.surface_active
                        } else if matches!(status, button::Status::Hovered) {
                            pal.surface_hover
                        } else {
                            Color::TRANSPARENT
                        };
                        button::Style {
                            background: Some(Background::Color(bg)),
                            border: Border {
                                color: if active {
                                    pal.accent_ring
                                } else {
                                    Color::TRANSPARENT
                                },
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..button::Style::default()
                        }
                    })
                    .on_press(Message::SetShapeKind(sk)),
                );
            }
            content = content.push(container(shapes_row).padding(4).style(move |_| {
                container::Style {
                    background: Some(Background::Color(pal.surface_subtle)),
                    border: Border {
                        color: pal.border,
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..container::Style::default()
                }
            }));
        }

        content = content.push(self.view_color_swatches(pal));
        if let Some(drawer) = self.view_custom_color_drawer(pal) {
            content = content.push(drawer);
        }

        let can_undo = self.history.can_undo();
        let can_redo = self.history.can_redo();
        let can_clear = !self.elements.is_empty();
        let footer = row![
            icon_button(
                icons::icon(
                    icons::UNDO,
                    15.0,
                    if can_undo { pal.text_secondary } else { pal.text_muted },
                ),
                false,
                can_undo,
                32.0,
                pal,
                Message::Undo,
            ),
            icon_button(
                icons::icon(
                    icons::REDO,
                    15.0,
                    if can_redo { pal.text_secondary } else { pal.text_muted },
                ),
                false,
                can_redo,
                32.0,
                pal,
                Message::Redo,
            ),
            Space::with_width(Length::Fill),
            icon_button(
                icons::icon(
                    icons::TRASH,
                    15.0,
                    if can_clear { pal.text_secondary } else { pal.text_muted },
                ),
                false,
                can_clear,
                32.0,
                pal,
                Message::ClearCanvas,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        content = content
            .push(self.view_size_row(pal))
            .push(self.view_smoothing_section(pal))
            .push(footer);

        container(content)
            .width(Length::Fixed(256.0))
            .padding(12)
            .style(move |_| pill_style(pal.surface_popover, pal.border))
            .into()
    }

    fn view_color_swatches(&self, pal: crate::theme::Palette) -> Element<'_, Message> {
        let mut swatches = row![].spacing(8).align_y(Alignment::Center);
        for preset in InkColor::PRESETS {
            let ink = InkColor::Preset(preset);
            let color = ink.resolve(self.theme_mode);
            let active = self.ink == ink;
            swatches = swatches.push(swatch_button(color, active, pal, Message::SetInk(ink)));
        }

        let custom_active = matches!(self.ink, InkColor::Custom(_));
        let picker_btn = button(
            container(icons::icon(
                icons::PLUS,
                14.0,
                if custom_active { pal.accent } else { pal.text_primary },
            ))
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(28.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .padding(0)
        .style(move |_, _| button::Style {
            background: Some(Background::Color(if custom_active {
                self.ink.resolve(self.theme_mode)
            } else {
                pal.surface_subtle
            })),
            border: Border {
                color: if self.custom_picker_open || custom_active {
                    pal.accent
                } else {
                    pal.border_strong
                },
                width: 2.0,
                radius: 999.0.into(),
            },
            ..button::Style::default()
        })
        .on_press(Message::ToggleCustomPicker);
        swatches.push(picker_btn).into()
    }

    fn view_custom_color_drawer(&self, pal: crate::theme::Palette) -> Option<Element<'_, Message>> {
        if !self.custom_picker_open {
            return None;
        }
        let preview_color = InkColor::parse_hex(&self.custom_hex_input)
            .map(|[r, g, b]| Color::from_rgb8(r, g, b))
            .unwrap_or(pal.text_muted);

        let hex_row = row![
            container(Space::new(24.0, 24.0)).style(move |_| container::Style {
                background: Some(Background::Color(preview_color)),
                border: Border {
                    color: pal.border_strong,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..container::Style::default()
            }),
            text_input("#FF6B35", &self.custom_hex_input)
                .on_input(Message::CustomHexChanged)
                .on_submit(Message::SaveCustomColor)
                .size(12)
                .padding(5)
                .width(Length::Fill),
            button(text("Save").size(11.5).font(font_medium()).color(pal.accent))
                .padding([5, 10])
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(pal.surface_active)),
                    border: Border {
                        color: pal.accent_ring,
                        width: 1.0,
                        radius: 7.0.into(),
                    },
                    ..button::Style::default()
                })
                .on_press(Message::SaveCustomColor),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let mut drawer_col = column![hex_row].spacing(6);
        if !self.custom_palette.is_empty() {
            let mut saved_row = row![].spacing(6);
            for &rgb in &self.custom_palette {
                let ink = InkColor::Custom(rgb);
                let active = self.ink == ink;
                saved_row = saved_row.push(swatch_button(
                    Color::from_rgb8(rgb[0], rgb[1], rgb[2]),
                    active,
                    pal,
                    Message::SetInk(ink),
                ));
            }
            drawer_col = drawer_col.push(saved_row);
        }

        Some(
            container(drawer_col)
                .padding(8)
                .style(move |_| container::Style {
                    background: Some(Background::Color(pal.surface_subtle)),
                    border: Border {
                        color: pal.border,
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..container::Style::default()
                })
                .into(),
        )
    }

    fn view_size_row(&self, pal: crate::theme::Palette) -> Element<'_, Message> {
        let size_btn = |sz: StrokeSize| {
            let active = self.size == sz;
            let fg = if active { pal.accent } else { pal.text_secondary };
            button(
                container(text(sz.label()).size(12).font(font_medium()).color(fg))
                    .width(Length::Fill)
                    .height(Length::Fixed(32.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(0)
            .style(move |_, status| {
                let bg = if active {
                    pal.surface_active
                } else if matches!(status, button::Status::Hovered) {
                    pal.surface_hover
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    border: Border {
                        color: if active { pal.accent_ring } else { pal.border },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }
            })
            .on_press(Message::SetSize(sz))
        };
        row![
            size_btn(StrokeSize::Small),
            size_btn(StrokeSize::Medium),
            size_btn(StrokeSize::Large),
        ]
        .spacing(6)
        .into()
    }

    fn view_smoothing_section(&self, pal: crate::theme::Palette) -> Element<'_, Message> {
        let smooth_pct = (self.smoothing * 100.0).round() as u32;
        column![
            row![
                text("SMOOTHING")
                    .size(10)
                    .font(font_semibold())
                    .color(pal.text_muted),
                Space::with_width(Length::Fill),
                text(format!("{smooth_pct}%"))
                    .size(10.5)
                    .font(font_medium())
                    .color(pal.text_secondary),
            ],
            slider(0.0_f32..=1.0_f32, self.smoothing, Message::SetSmoothing).step(0.05_f32),
        ]
        .spacing(4)
        .into()
    }

    fn view_settings_popover(&self, pal: crate::theme::Palette) -> Element<'_, Message> {
        let theme_mode = self.theme_mode;
        let paper_card = |paper: PaperStyle| {
            let active = self.paper == paper;
            let fg = if active { pal.accent } else { pal.text_secondary };
            let bg = if active {
                pal.surface_active
            } else {
                Color::TRANSPARENT
            };
            let border_color = if active { pal.accent_ring } else { pal.border };

            let thumb = container(
                image(paper_thumb_handle(paper, theme_mode))
                    .width(Length::Fill)
                    .height(Length::Fixed(34.0))
                    .content_fit(iced::ContentFit::Fill)
                    .filter_method(image::FilterMethod::Linear),
            )
            .width(Length::Fill)
            .height(Length::Fixed(34.0))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(pal.canvas_bg)),
                border: Border {
                    color: pal.border,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..container::Style::default()
            });

            button(
                column![
                    thumb,
                    text(paper.label()).size(11).font(font_medium()).color(fg)
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(5)
            .style(move |_, status| {
                let hover_bg = if matches!(status, button::Status::Hovered) && !active {
                    pal.surface_hover
                } else {
                    bg
                };
                button::Style {
                    background: Some(Background::Color(hover_bg)),
                    border: Border {
                        color: border_color,
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    ..button::Style::default()
                }
            })
            .on_press(Message::SetPaper(paper))
        };

        let paper_grid = column![
            row![paper_card(PaperStyle::Grid), paper_card(PaperStyle::Notebook)].spacing(6),
            row![paper_card(PaperStyle::Dots), paper_card(PaperStyle::Blank)].spacing(6),
        ]
        .spacing(6);

        // Toolbar Style 2x2 (Bubble first!)
        let style_btn = |st: DockStyle| {
            let active = self.dock_style == st;
            let fg = if active { pal.accent } else { pal.text_secondary };
            button(
                container(text(st.label()).size(11.5).font(font_medium()).color(fg))
                    .width(Length::Fill)
                    .height(Length::Fixed(30.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(0)
            .style(move |_, status| {
                let bg = if active {
                    pal.surface_active
                } else if matches!(status, button::Status::Hovered) {
                    pal.surface_hover
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    border: Border {
                        color: if active { pal.accent_ring } else { pal.border },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }
            })
            .on_press(Message::SetDockStyle(st))
        };
        let style_grid = column![
            row![style_btn(DockStyle::Bubble), style_btn(DockStyle::Full)].spacing(6),
            row![style_btn(DockStyle::Compact), style_btn(DockStyle::Autohide)].spacing(6),
        ]
        .spacing(6);

        // Toolbar Position 4-col
        let mut pos_row = row![].spacing(5);
        for p in DockPos::ALL {
            let active = self.dock_pos == p;
            let fg = if active { pal.accent } else { pal.text_secondary };
            pos_row = pos_row.push(
                button(
                    container(text(p.label()).size(11).font(font_medium()).color(fg))
                        .width(Length::Fill)
                        .height(Length::Fixed(28.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(0)
                .style(move |_, status| {
                    let bg = if active {
                        pal.surface_active
                    } else if matches!(status, button::Status::Hovered) {
                        pal.surface_hover
                    } else {
                        Color::TRANSPARENT
                    };
                    button::Style {
                        background: Some(Background::Color(bg)),
                        border: Border {
                            color: if active { pal.accent_ring } else { pal.border },
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }
                })
                .on_press(Message::SetDockPos(p)),
            );
        }

        // Zoom row
        let zoom_bar = container(
            row![
                icon_button(
                    icons::icon(icons::MINUS, 15.0, pal.text_secondary),
                    false,
                    true,
                    28.0,
                    pal,
                    Message::ZoomOut,
                ),
                button(
                    container(
                        text(format!("{}%", self.camera.zoom_percent()))
                            .size(12)
                            .font(font_medium())
                            .color(pal.text_primary),
                    )
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([4, 8])
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(pal.surface_hover))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 7.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                })
                .on_press(Message::ResetZoom),
                icon_button(
                    icons::icon(icons::PLUS, 15.0, pal.text_secondary),
                    false,
                    true,
                    28.0,
                    pal,
                    Message::ZoomIn,
                ),
            ]
            .align_y(Alignment::Center)
            .spacing(4),
        )
        .padding(3)
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.surface_subtle)),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: 9.0.into(),
            },
            ..container::Style::default()
        });

        // Customize Toolbar button (direct manipulation mode)
        let customize_btn = button(
            row![
                icons::icon(icons::SETTINGS, 14.0, pal.text_secondary),
                text("Customize Toolbar")
                    .size(12)
                    .font(font_medium())
                    .color(pal.text_primary),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([7, 10])
        .style(move |_, status| button::Style {
            background: Some(Background::Color(
                if matches!(status, button::Status::Hovered) {
                    pal.surface_hover
                } else {
                    pal.surface_subtle
                },
            )),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: 9.0.into(),
            },
            ..button::Style::default()
        })
        .on_press(Message::EnterEditToolbar);

        // Subtle collapsible Shortcuts footer (ASCII chevron renders cleanly on all fonts)
        let chev = if self.shortcuts_open { "v" } else { ">" };
        let shortcuts_toggle = button(
            row![
                text("Shortcuts").size(11).color(pal.text_muted),
                Space::with_width(Length::Fill),
                text(chev).size(11).font(font_medium()).color(pal.text_muted),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([4, 2])
        .style(|_, _| button::Style::default())
        .on_press(Message::ToggleShortcuts);

        let mut col = column![
            text("CANVAS").size(10).font(font_semibold()).color(pal.text_muted),
            paper_grid,
            text("TOOLBAR STYLE").size(10).font(font_semibold()).color(pal.text_muted),
            style_grid,
            text("POSITION").size(10).font(font_semibold()).color(pal.text_muted),
            pos_row,
            text("ZOOM").size(10).font(font_semibold()).color(pal.text_muted),
            zoom_bar,
            customize_btn,
            shortcuts_toggle,
        ]
        .spacing(8);

        if self.shortcuts_open {
            let sc_row = |label: &'static str, keys: &'static str| {
                row![
                    text(label).size(10.5).color(pal.text_muted),
                    Space::with_width(Length::Fill),
                    text(keys).size(10.5).font(font_medium()).color(pal.text_secondary),
                ]
            };
            col = col.push(
                column![
                    sc_row("Tools", "1-6"),
                    sc_row("Text", "T"),
                    sc_row("Paste image", "Ctrl+V"),
                    sc_row("Snap shape", "Shift"),
                    sc_row("Pan", "Space"),
                    sc_row("Focus mode", "Ctrl+H / Esc"),
                ]
                .spacing(4),
            );
        }

        let max_popover_h = (self.last_viewport.height - 96.0).max(180.0);
        let scroller_color = Color::from_rgba(
            pal.text_muted.r,
            pal.text_muted.g,
            pal.text_muted.b,
            0.35,
        );
        let scroller_hover = Color::from_rgba(
            pal.text_secondary.r,
            pal.text_secondary.g,
            pal.text_secondary.b,
            0.55,
        );
        let body = scrollable(col)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(3)
                    .scroller_width(3)
                    .margin(0)
                    .spacing(6),
            ))
            .style(move |theme, status| {
                let mut st = scrollable::default(theme, status);
                let thumb_bg = match status {
                    scrollable::Status::Hovered {
                        is_vertical_scrollbar_hovered: true,
                        ..
                    }
                    | scrollable::Status::Dragged {
                        is_vertical_scrollbar_dragged: true,
                        ..
                    } => scroller_hover,
                    _ => scroller_color,
                };
                st.vertical_rail = scrollable::Rail {
                    background: None,
                    border: Border::default(),
                    scroller: scrollable::Scroller {
                        color: thumb_bg,
                        border: Border {
                            radius: 3.0.into(),
                            ..Border::default()
                        },
                    },
                };
                st
            });

        container(body)
            .width(Length::Fixed(264.0))
            .max_height(max_popover_h)
            .padding(13)
            .style(move |_| pill_style(pal.surface_popover, pal.border))
            .into()
    }
}

fn dock_divider<'a>(vertical: bool, color: Color) -> Element<'a, Message> {
    let (w, h) = if vertical { (22.0, 1.0) } else { (1.0, 22.0) };
    container(Space::new(w, h))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            ..container::Style::default()
        })
        .into()
}

fn mini_chip_style(pal: crate::theme::Palette) -> button::Style {
    button::Style {
        background: Some(Background::Color(pal.surface_hover)),
        border: Border {
            radius: 5.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

fn tool_icon_bytes(tool: Tool, shape_kind: ShapeKind) -> &'static [u8] {
    match tool {
        Tool::Select => icons::SELECT,
        Tool::Pen => icons::PEN,
        Tool::Marker => icons::MARKER,
        Tool::Highlighter => icons::HIGHLIGHTER,
        Tool::Shape => shape_icon_bytes(shape_kind),
        Tool::Eraser => icons::ERASER,
        Tool::Hand => icons::HAND,
    }
}

fn shape_icon_bytes(kind: ShapeKind) -> &'static [u8] {
    match kind {
        ShapeKind::Arrow => icons::ARROW,
        ShapeKind::Rect => icons::RECT,
        ShapeKind::Circle => icons::CIRCLE,
        ShapeKind::Line => icons::LINE,
        ShapeKind::Text => icons::TYPE,
    }
}

fn swatch_button<'a>(
    color: Color,
    active: bool,
    pal: crate::theme::Palette,
    on_press: Message,
) -> button::Button<'a, Message> {
    button(Space::new(28.0, 28.0))
        .padding(0)
        .style(move |_, _| button::Style {
            background: Some(Background::Color(color)),
            border: Border {
                color: if active { pal.accent } else { pal.border },
                width: if active { 2.5 } else { 1.0 },
                radius: 999.0.into(),
            },
            ..button::Style::default()
        })
        .on_press(on_press)
}

fn icon_button<'a>(
    content: impl Into<Element<'a, Message>>,
    active: bool,
    enabled: bool,
    size: f32,
    pal: crate::theme::Palette,
    on_press: Message,
) -> button::Button<'a, Message> {
    let btn = button(
        container(content)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .padding(0)
    .style(move |_, status| {
        let bg = if active {
            Some(Background::Color(pal.surface_active))
        } else if enabled && matches!(status, button::Status::Hovered) {
            Some(Background::Color(pal.surface_hover))
        } else {
            None
        };
        button::Style {
            background: bg,
            border: Border {
                color: if active {
                    pal.accent_ring
                } else {
                    Color::TRANSPARENT
                },
                width: if active { 1.0 } else { 0.0 },
                radius: 9.0.into(),
            },
            ..button::Style::default()
        }
    });

    if enabled {
        btn.on_press(on_press)
    } else {
        btn
    }
}

fn pill_style(bg: Color, border_color: Color) -> container::Style {
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_color,
            width: 1.25,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        ..container::Style::default()
    }
}

fn paper_thumb_handle(paper: PaperStyle, theme_mode: ThemeMode) -> image::Handle {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    static CACHE: OnceLock<Mutex<HashMap<(u8, bool), image::Handle>>> = OnceLock::new();
    let paper_id = match paper {
        PaperStyle::Grid => 0,
        PaperStyle::Notebook => 1,
        PaperStyle::Dots => 2,
        PaperStyle::Blank => 3,
    };
    let key = (paper_id, matches!(theme_mode, ThemeMode::Dark));
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().expect("paper thumb cache poisoned");
    if let Some(handle) = guard.get(&key) {
        return handle.clone();
    }

    // 2x HiDPI raster thumbnail (204x68 for ~102x34 logical card) — completely immune to
    // iced_tiny_skia nested canvas DPI offset bugs.
    const W: usize = 204;
    const H: usize = 68;
    let pal = theme_mode.palette();
    let bg = pal.canvas_bg.into_rgba8();
    let line = pal.grid_line.into_rgba8();
    let margin = pal.margin_line.into_rgba8();
    let dot = pal.dot_color.into_rgba8();

    let mut rgba = vec![0u8; W * H * 4];
    for px in rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&bg);
    }

    let put = |buf: &mut [u8], x: usize, y: usize, c: [u8; 4]| {
        if x < W && y < H {
            let i = (y * W + x) * 4;
            let a = c[3] as f32 / 255.0;
            let inv = 1.0 - a;
            buf[i] = (c[0] as f32 * a + buf[i] as f32 * inv).round() as u8;
            buf[i + 1] = (c[1] as f32 * a + buf[i + 1] as f32 * inv).round() as u8;
            buf[i + 2] = (c[2] as f32 * a + buf[i + 2] as f32 * inv).round() as u8;
            buf[i + 3] = 255;
        }
    };

    match paper {
        PaperStyle::Blank => {}
        PaperStyle::Grid => {
            for x in (22..W).step_by(22) {
                for y in 0..H {
                    put(&mut rgba, x, y, line);
                    put(&mut rgba, x + 1, y, line);
                }
            }
            for y in (22..H).step_by(22) {
                for x in 0..W {
                    put(&mut rgba, x, y, line);
                    put(&mut rgba, x, y + 1, line);
                }
            }
        }
        PaperStyle::Notebook => {
            for y in (20..H).step_by(20) {
                for x in 0..W {
                    put(&mut rgba, x, y, line);
                    put(&mut rgba, x, y + 1, line);
                }
            }
            for y in 0..H {
                put(&mut rgba, 32, y, margin);
                put(&mut rgba, 33, y, margin);
            }
        }
        PaperStyle::Dots => {
            for cx in (16..W - 8).step_by(18) {
                for cy in (16..H - 8).step_by(18) {
                    for dy in -2i32..=2 {
                        for dx in -2i32..=2 {
                            if dx * dx + dy * dy <= 4 {
                                put(&mut rgba, (cx as i32 + dx) as usize, (cy as i32 + dy) as usize, dot);
                            }
                        }
                    }
                }
            }
        }
    }

    let handle = image::Handle::from_rgba(W as u32, H as u32, rgba);
    guard.insert(key, handle.clone());
    handle
}
