use std::time::Instant;

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, LineCap, LineJoin, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, Vector};

use crate::domain::camera::Camera;
use crate::domain::element::{
    find_element_at, hit_test_corner_handle, point_in_rect, rects_intersect, selection_bounds,
    CanvasElement, CornerHandle, ShapeElement, ShapeKind, Tool,
};
use crate::domain::stroke::{DrawTool, FreehandStroke};
use crate::scene::MediaCache;
use crate::theme::{font_medium, ThemeMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperStyle {
    Grid,
    Notebook,
    Dots,
    Blank,
}

impl PaperStyle {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grid",
            Self::Notebook => "Notebook",
            Self::Dots => "Dots",
            Self::Blank => "Blank",
        }
    }
}

#[derive(Debug, Clone)]
pub enum CanvasMessage {
    PanDelta(Vector),
    ZoomAt { factor: f32, cursor: Point, viewport: Size },
    PointerDown { world: Point, viewport: Size },
    PointerMove { world: Point },
    PointerUp,
    DoubleClick { world: Point },
    OpenQuickMenu { screen: Point, viewport: Size },
}

#[derive(Debug, Default)]
pub struct CanvasInteraction {
    panning: bool,
    left_down: bool,
    last_cursor: Option<Point>,
    last_click_time: Option<Instant>,
    last_click_pos: Option<Point>,
}

pub struct InfiniteCanvas<'a> {
    pub camera: &'a Camera,
    pub theme_mode: ThemeMode,
    pub paper: PaperStyle,
    pub tool: Tool,
    pub shape_kind: ShapeKind,
    pub space_held: bool,
    pub elements: &'a [CanvasElement],
    pub media: &'a MediaCache,
    pub active_element: Option<&'a CanvasElement>,
    pub selected: &'a [usize],
    pub hovered_erase: Option<usize>,
    pub marquee: Option<(Point, Point)>,
    pub editing_text_idx: Option<usize>,
}

impl<'a> canvas::Program<CanvasMessage> for InfiniteCanvas<'a> {
    type State = CanvasInteraction;

    fn update(
        &self,
        state: &mut Self::State,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<CanvasMessage>) {
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                let Some(pos) = cursor.position_in(bounds) else {
                    return (canvas::event::Status::Ignored, None);
                };

                if button == mouse::Button::Right {
                    return (
                        canvas::event::Status::Captured,
                        Some(CanvasMessage::OpenQuickMenu {
                            screen: pos,
                            viewport: bounds.size(),
                        }),
                    );
                }

                if button == mouse::Button::Middle
                    || (button == mouse::Button::Left
                        && (self.space_held || self.tool == Tool::Hand))
                {
                    state.panning = true;
                    state.last_cursor = Some(pos);
                    return (canvas::event::Status::Captured, None);
                }

                if button == mouse::Button::Left {
                    let world = self.camera.screen_to_world(pos, bounds.size());
                    let now = Instant::now();
                    let is_dbl = match (state.last_click_time, state.last_click_pos) {
                        (Some(prev_t), Some(prev_p)) => {
                            now.duration_since(prev_t).as_millis() < 350
                                && (pos.x - prev_p.x).hypot(pos.y - prev_p.y) < 10.0
                        }
                        _ => false,
                    };
                    state.last_click_time = Some(now);
                    state.last_click_pos = Some(pos);

                    if is_dbl {
                        state.left_down = false;
                        return (
                            canvas::event::Status::Captured,
                            Some(CanvasMessage::DoubleClick { world }),
                        );
                    }

                    state.left_down = true;
                    return (
                        canvas::event::Status::Captured,
                        Some(CanvasMessage::PointerDown {
                            world,
                            viewport: bounds.size(),
                        }),
                    );
                }

                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.panning {
                    if let Some(pos) = cursor.position_in(bounds) {
                        if let Some(prev) = state.last_cursor {
                            let delta = Vector::new(pos.x - prev.x, pos.y - prev.y);
                            state.last_cursor = Some(pos);
                            return (
                                canvas::event::Status::Captured,
                                Some(CanvasMessage::PanDelta(delta)),
                            );
                        }
                        state.last_cursor = Some(pos);
                    }
                    return (canvas::event::Status::Captured, None);
                }

                if let Some(pos) = cursor.position_in(bounds) {
                    if state.left_down || self.tool == Tool::Eraser {
                        let world = self.camera.screen_to_world(pos, bounds.size());
                        return (
                            canvas::event::Status::Captured,
                            Some(CanvasMessage::PointerMove { world }),
                        );
                    }
                }

                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Middle | mouse::Button::Left,
            )) => {
                if state.panning {
                    state.panning = false;
                    state.last_cursor = None;
                    return (canvas::event::Status::Captured, None);
                }
                if state.left_down {
                    state.left_down = false;
                    return (
                        canvas::event::Status::Captured,
                        Some(CanvasMessage::PointerUp),
                    );
                }
                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let Some(pos) = cursor.position_in(bounds) else {
                    return (canvas::event::Status::Ignored, None);
                };
                let scroll_y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
                };
                if scroll_y.abs() > 0.001 {
                    let factor = if scroll_y > 0.0 { 1.1 } else { 1.0 / 1.1 };
                    return (
                        canvas::event::Status::Captured,
                        Some(CanvasMessage::ZoomAt {
                            factor,
                            cursor: pos,
                            viewport: bounds.size(),
                        }),
                    );
                }
                (canvas::event::Status::Ignored, None)
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let pal = self.theme_mode.palette();
        let size = bounds.size();

        frame.fill_rectangle(Point::ORIGIN, size, pal.canvas_bg);

        let top_left = self.camera.screen_to_world(Point::ORIGIN, size);
        let bottom_right = self
            .camera
            .screen_to_world(Point::new(size.width, size.height), size);

        frame.with_save(|frame| {
            frame.translate(Vector::new(size.width * 0.5, size.height * 0.5));
            frame.scale(self.camera.zoom);
            frame.translate(self.camera.offset);

            draw_paper(
                frame,
                self.paper,
                top_left,
                bottom_right,
                self.camera.zoom,
                pal.grid_line,
                pal.margin_line,
                pal.dot_color,
            );

            let visible_world = Rectangle {
                x: top_left.x,
                y: top_left.y,
                width: (bottom_right.x - top_left.x).max(1.0),
                height: (bottom_right.y - top_left.y).max(1.0),
            };

            // 1. Images at the bottom layer (with viewport frustum culling + LRU disk cache)
            for (idx, el) in self.elements.iter().enumerate() {
                if let CanvasElement::Image(img) = el {
                    if !rects_intersect(visible_world, el.bounds()) {
                        continue;
                    }
                    if let Some(handle) = self.media.get_loaded(&img.media_id) {
                        let dim = self.hovered_erase == Some(idx);
                        let rect = Rectangle {
                            x: img.position.x,
                            y: img.position.y,
                            width: img.width,
                            height: img.height,
                        };
                        frame.draw_image(
                            rect,
                            canvas::Image::new(handle.clone())
                                .opacity(if dim { 0.35_f32 } else { 1.0_f32 }),
                        );
                    }
                }
            }

            // 2. Highlighters behind opaque ink (with viewport frustum culling)
            for (idx, el) in self.elements.iter().enumerate() {
                if el.is_highlighter() && rects_intersect(visible_world, el.bounds()) {
                    draw_element(frame, el, self.theme_mode, self.hovered_erase == Some(idx));
                }
            }

            // 3. Opaque strokes, shapes, and text (with viewport frustum culling)
            for (idx, el) in self.elements.iter().enumerate() {
                if self.editing_text_idx == Some(idx) {
                    continue;
                }
                if !el.is_highlighter()
                    && !matches!(el, CanvasElement::Image(_))
                    && rects_intersect(visible_world, el.bounds())
                {
                    draw_element(frame, el, self.theme_mode, self.hovered_erase == Some(idx));
                }
            }

            if let Some(active) = self.active_element {
                draw_element(frame, active, self.theme_mode, false);
            }

            // Selection bounding box & corner handles
            if let Some(sb) = selection_bounds(self.elements, self.selected, self.camera.zoom) {
                let fill = Color { a: 0.10, ..pal.accent };
                frame.fill_rectangle(Point::new(sb.x, sb.y), sb.size(), fill);
                let outline = Path::rectangle(Point::new(sb.x, sb.y), sb.size());
                frame.stroke(
                    &outline,
                    Stroke::default()
                        .with_color(pal.accent)
                        .with_width(1.5 / self.camera.zoom),
                );
                let hs = 6.0 / self.camera.zoom;
                for corner in [
                    Point::new(sb.x, sb.y),
                    Point::new(sb.x + sb.width, sb.y),
                    Point::new(sb.x, sb.y + sb.height),
                    Point::new(sb.x + sb.width, sb.y + sb.height),
                ] {
                    let r = Point::new(corner.x - hs * 0.5, corner.y - hs * 0.5);
                    frame.fill_rectangle(r, Size::new(hs, hs), pal.surface);
                    frame.stroke(
                        &Path::rectangle(r, Size::new(hs, hs)),
                        Stroke::default()
                            .with_color(pal.accent)
                            .with_width(1.2 / self.camera.zoom),
                    );
                }
            }

            // Marquee drag box
            if let Some((a, b)) = self.marquee {
                let x = a.x.min(b.x);
                let y = a.y.min(b.y);
                let w = (b.x - a.x).abs();
                let h = (b.y - a.y).abs();
                let fill = Color { a: 0.10, ..pal.accent };
                frame.fill_rectangle(Point::new(x, y), Size::new(w, h), fill);
                frame.stroke(
                    &Path::rectangle(Point::new(x, y), Size::new(w, h)),
                    Stroke::default()
                        .with_color(pal.accent)
                        .with_width(1.25 / self.camera.zoom),
                );
            }
        });

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        let Some(pos) = cursor.position_in(bounds) else {
            return mouse::Interaction::default();
        };
        if state.panning {
            return mouse::Interaction::Grabbing;
        }
        if self.space_held || self.tool == Tool::Hand {
            return mouse::Interaction::Grab;
        }
        match self.tool {
            Tool::Select => {
                let world = self.camera.screen_to_world(pos, bounds.size());
                if let Some(sb) = selection_bounds(self.elements, self.selected, self.camera.zoom) {
                    if let Some(handle) = hit_test_corner_handle(sb, world, self.camera.zoom) {
                        return match handle {
                            CornerHandle::TopLeft | CornerHandle::BottomRight => {
                                mouse::Interaction::ResizingDiagonallyDown
                            }
                            CornerHandle::TopRight | CornerHandle::BottomLeft => {
                                mouse::Interaction::ResizingDiagonallyUp
                            }
                        };
                    }
                    if point_in_rect(world, sb, 0.0) {
                        return if state.left_down {
                            mouse::Interaction::Grabbing
                        } else {
                            mouse::Interaction::Grab
                        };
                    }
                }
                if find_element_at(self.elements, world, self.camera.zoom).is_some() {
                    mouse::Interaction::Grab
                } else {
                    mouse::Interaction::Idle
                }
            }
            Tool::Shape if self.shape_kind == ShapeKind::Text => mouse::Interaction::Text,
            Tool::Eraser => mouse::Interaction::Pointer,
            _ => mouse::Interaction::Crosshair,
        }
    }
}

fn draw_element(frame: &mut Frame, el: &CanvasElement, mode: ThemeMode, dim: bool) {
    match el {
        CanvasElement::Freehand(s) => draw_freehand(frame, s, mode, dim),
        CanvasElement::Shape(s) => draw_shape(frame, s, mode, dim),
        CanvasElement::Text(t) => {
            let mut color = t.ink.resolve(mode);
            if dim {
                color.a = 0.28;
            }
            let line_h = t.font_size * 1.32;
            for (i, line) in t.content.split('\n').enumerate() {
                frame.fill_text(Text {
                    content: line.to_string(),
                    position: Point::new(t.position.x, t.position.y + i as f32 * line_h),
                    color,
                    size: iced::Pixels(t.font_size),
                    font: font_medium(),
                    ..Text::default()
                });
            }
        }
        CanvasElement::Image(_) => {}
    }
}

fn draw_freehand(frame: &mut Frame, stroke: &FreehandStroke, mode: ThemeMode, dim: bool) {
    let pts = &stroke.points;
    if pts.is_empty() {
        return;
    }

    let mut color = stroke.ink.resolve(mode);
    let line_cap = if stroke.tool == DrawTool::Highlighter {
        color.a = if dim {
            0.14
        } else {
            match mode {
                ThemeMode::Dark => 0.34,
                ThemeMode::Light => 0.32,
            }
        };
        LineCap::Butt
    } else {
        if dim {
            color.a = 0.28;
        }
        LineCap::Round
    };

    if pts.len() == 1 {
        frame.fill(&Path::circle(pts[0], stroke.width * 0.5), color);
        return;
    }

    let path = Path::new(|b| {
        b.move_to(pts[0]);
        for i in 1..pts.len() - 1 {
            let mid = Point::new(
                (pts[i].x + pts[i + 1].x) * 0.5,
                (pts[i].y + pts[i + 1].y) * 0.5,
            );
            b.quadratic_curve_to(pts[i], mid);
        }
        b.line_to(*pts.last().unwrap());
    });

    frame.stroke(
        &path,
        Stroke {
            style: canvas::Style::Solid(color),
            width: stroke.width,
            line_cap,
            line_join: LineJoin::Round,
            ..Stroke::default()
        },
    );
}

fn draw_shape(frame: &mut Frame, shape: &ShapeElement, mode: ThemeMode, dim: bool) {
    let mut color = shape.ink.resolve(mode);
    if dim {
        color.a = 0.28;
    }
    let st = Stroke {
        style: canvas::Style::Solid(color),
        width: shape.width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };

    let rx = shape.start.x.min(shape.end.x);
    let ry = shape.start.y.min(shape.end.y);
    let rw = (shape.end.x - shape.start.x).abs();
    let rh = (shape.end.y - shape.start.y).abs();

    match shape.kind {
        ShapeKind::Rect => {
            let r = 10.0_f32.min(rw * 0.2).min(rh * 0.2);
            let path = Path::rounded_rectangle(Point::new(rx, ry), Size::new(rw, rh), r.into());
            frame.stroke(&path, st);
        }
        ShapeKind::Circle => {
            let cx = rx + rw * 0.5;
            let cy = ry + rh * 0.5;
            let a = (rw * 0.5).max(1.0);
            let b = (rh * 0.5).max(1.0);
            let path = Path::new(|builder| {
                const STEPS: usize = 48;
                for i in 0..=STEPS {
                    let theta = (i as f32 / STEPS as f32) * std::f32::consts::TAU;
                    let p = Point::new(cx + theta.cos() * a, cy + theta.sin() * b);
                    if i == 0 {
                        builder.move_to(p);
                    } else {
                        builder.line_to(p);
                    }
                }
                builder.close();
            });
            frame.stroke(&path, st);
        }
        ShapeKind::Line => {
            frame.stroke(&Path::line(shape.start, shape.end), st);
        }
        ShapeKind::Arrow => {
            let path = Path::new(|b| {
                b.move_to(shape.start);
                b.line_to(shape.end);
                let dx = shape.end.x - shape.start.x;
                let dy = shape.end.y - shape.start.y;
                let len = dx.hypot(dy);
                if len > 4.0 {
                    let angle = dy.atan2(dx);
                    let head = (len * 0.45).min((shape.width * 3.6).max(11.0));
                    let spread = std::f32::consts::PI / 6.5;
                    b.move_to(Point::new(
                        shape.end.x - head * (angle - spread).cos(),
                        shape.end.y - head * (angle - spread).sin(),
                    ));
                    b.line_to(shape.end);
                    b.line_to(Point::new(
                        shape.end.x - head * (angle + spread).cos(),
                        shape.end.y - head * (angle + spread).sin(),
                    ));
                }
            });
            frame.stroke(&path, st);
        }
        ShapeKind::Text => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_paper(
    frame: &mut Frame,
    paper: PaperStyle,
    top_left: Point,
    bottom_right: Point,
    zoom: f32,
    grid_color: Color,
    margin_color: Color,
    dot_color: Color,
) {
    match paper {
        PaperStyle::Blank => {}
        PaperStyle::Grid => {
            let step = 28.0_f32;
            let start_x = (top_left.x / step).floor() * step;
            let start_y = (top_left.y / step).floor() * step;

            let path = Path::new(|b| {
                let mut x = start_x;
                while x <= bottom_right.x {
                    b.move_to(Point::new(x, top_left.y));
                    b.line_to(Point::new(x, bottom_right.y));
                    x += step;
                }
                let mut y = start_y;
                while y <= bottom_right.y {
                    b.move_to(Point::new(top_left.x, y));
                    b.line_to(Point::new(bottom_right.x, y));
                    y += step;
                }
            });

            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(grid_color)
                    .with_width(1.0 / zoom),
            );
        }
        PaperStyle::Notebook => {
            let step = 34.0_f32;
            let start_y = (top_left.y / step).floor() * step;

            let lines = Path::new(|b| {
                let mut y = start_y;
                while y <= bottom_right.y {
                    b.move_to(Point::new(top_left.x, y));
                    b.line_to(Point::new(bottom_right.x, y));
                    y += step;
                }
            });
            frame.stroke(
                &lines,
                Stroke::default()
                    .with_color(grid_color)
                    .with_width(1.0 / zoom),
            );

            let margin = Path::line(
                Point::new(-280.0, top_left.y),
                Point::new(-280.0, bottom_right.y),
            );
            frame.stroke(
                &margin,
                Stroke::default()
                    .with_color(margin_color)
                    .with_width(1.5 / zoom),
            );
        }
        PaperStyle::Dots => {
            let step = 26.0_f32;
            let start_x = (top_left.x / step).floor() * step;
            let start_y = (top_left.y / step).floor() * step;
            let r = (1.6 / zoom).max(1.35);

            let mut x = start_x;
            while x <= bottom_right.x {
                let mut y = start_y;
                while y <= bottom_right.y {
                    frame.fill(&Path::circle(Point::new(x, y), r), dot_color);
                    y += step;
                }
                x += step;
            }
        }
    }
}
