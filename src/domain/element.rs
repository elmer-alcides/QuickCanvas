use iced::{Point, Rectangle, Vector};

use crate::domain::stroke::{DrawTool, FreehandStroke, InkColor, StrokeSize, MAX_HISTORY};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Pen,
    Marker,
    Highlighter,
    Shape,
    Eraser,
    Hand,
}

impl Tool {
    pub const fn as_draw_tool(self) -> Option<DrawTool> {
        match self {
            Self::Pen => Some(DrawTool::Pen),
            Self::Marker => Some(DrawTool::Marker),
            Self::Highlighter => Some(DrawTool::Highlighter),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Arrow,
    Rect,
    Circle,
    Line,
    Text,
}

impl ShapeKind {
    pub const ALL: [Self; 5] = [Self::Arrow, Self::Rect, Self::Circle, Self::Line, Self::Text];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerHandle {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl CornerHandle {
    pub fn opposite_anchor(self, rect: Rectangle) -> Point {
        match self {
            Self::TopLeft => Point::new(rect.x + rect.width, rect.y + rect.height),
            Self::TopRight => Point::new(rect.x, rect.y + rect.height),
            Self::BottomLeft => Point::new(rect.x + rect.width, rect.y),
            Self::BottomRight => Point::new(rect.x, rect.y),
        }
    }
}

pub fn hit_test_corner_handle(rect: Rectangle, world: Point, zoom: f32) -> Option<CornerHandle> {
    let tol = 10.0 / zoom.max(0.25);
    let corners = [
        (CornerHandle::TopLeft, Point::new(rect.x, rect.y)),
        (CornerHandle::TopRight, Point::new(rect.x + rect.width, rect.y)),
        (CornerHandle::BottomLeft, Point::new(rect.x, rect.y + rect.height)),
        (
            CornerHandle::BottomRight,
            Point::new(rect.x + rect.width, rect.y + rect.height),
        ),
    ];
    for (handle, pt) in corners {
        if (world.x - pt.x).abs() <= tol && (world.y - pt.y).abs() <= tol {
            return Some(handle);
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct ShapeElement {
    pub kind: ShapeKind,
    pub ink: InkColor,
    pub width: f32,
    pub start: Point,
    pub end: Point,
}

impl ShapeElement {
    pub fn update_end(&mut self, world: Point, shift_held: bool) {
        if !shift_held {
            self.end = world;
            return;
        }
        let dx = world.x - self.start.x;
        let dy = world.y - self.start.y;
        match self.kind {
            ShapeKind::Rect | ShapeKind::Circle => {
                let side = dx.abs().max(dy.abs());
                let sx = if dx < 0.0 { -1.0 } else { 1.0 };
                let sy = if dy < 0.0 { -1.0 } else { 1.0 };
                self.end = Point::new(self.start.x + sx * side, self.start.y + sy * side);
            }
            ShapeKind::Arrow | ShapeKind::Line => {
                let angle = (dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round()
                    * std::f32::consts::FRAC_PI_4;
                let len = dx.hypot(dy);
                self.end = Point::new(
                    self.start.x + angle.cos() * len,
                    self.start.y + angle.sin() * len,
                );
            }
            ShapeKind::Text => self.end = world,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TextElement {
    pub ink: InkColor,
    pub font_size: f32,
    pub position: Point,
    pub content: String,
}

impl TextElement {
    pub const fn size_for(sz: StrokeSize) -> f32 {
        match sz {
            StrokeSize::Small => 15.0,
            StrokeSize::Medium => 20.0,
            StrokeSize::Large => 28.0,
        }
    }

    pub fn estimated_bounds(&self) -> Rectangle {
        let lines: Vec<&str> = self.content.split('\n').collect();
        let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1).max(1);
        let width = (max_chars as f32 * self.font_size * 0.62).max(24.0);
        let line_h = self.font_size * 1.32;
        let height = (lines.len().max(1) as f32 * line_h).max(line_h);
        Rectangle {
            x: self.position.x - 4.0,
            y: self.position.y - 4.0,
            width: width + 8.0,
            height: height + 8.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ImageElement {
    pub media_id: String,
    pub position: Point,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone)]
pub enum CanvasElement {
    Freehand(FreehandStroke),
    Shape(ShapeElement),
    Text(TextElement),
    Image(ImageElement),
}

impl CanvasElement {
    pub fn scale_from_anchor(&mut self, anchor: Point, factor: f32) {
        let f = factor.clamp(0.15, 8.0);
        match self {
            CanvasElement::Freehand(s) => {
                for p in &mut s.points {
                    p.x = anchor.x + (p.x - anchor.x) * f;
                    p.y = anchor.y + (p.y - anchor.y) * f;
                }
            }
            CanvasElement::Shape(s) => {
                s.start.x = anchor.x + (s.start.x - anchor.x) * f;
                s.start.y = anchor.y + (s.start.y - anchor.y) * f;
                s.end.x = anchor.x + (s.end.x - anchor.x) * f;
                s.end.y = anchor.y + (s.end.y - anchor.y) * f;
            }
            CanvasElement::Text(t) => {
                t.position.x = anchor.x + (t.position.x - anchor.x) * f;
                t.position.y = anchor.y + (t.position.y - anchor.y) * f;
                t.font_size = (t.font_size * f).clamp(10.0, 140.0);
            }
            CanvasElement::Image(img) => {
                img.position.x = anchor.x + (img.position.x - anchor.x) * f;
                img.position.y = anchor.y + (img.position.y - anchor.y) * f;
                img.width = (img.width * f).clamp(24.0, 4000.0);
                img.height = (img.height * f).clamp(24.0, 4000.0);
            }
        }
    }

    pub fn is_highlighter(&self) -> bool {
        matches!(
            self,
            CanvasElement::Freehand(s) if s.tool == DrawTool::Highlighter
        )
    }

    pub fn bounds(&self) -> Rectangle {
        match self {
            CanvasElement::Freehand(s) => {
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for p in &s.points {
                    min_x = min_x.min(p.x);
                    min_y = min_y.min(p.y);
                    max_x = max_x.max(p.x);
                    max_y = max_y.max(p.y);
                }
                if !min_x.is_finite() {
                    return Rectangle::default();
                }
                let pad = s.width * 0.5;
                Rectangle {
                    x: min_x - pad,
                    y: min_y - pad,
                    width: (max_x - min_x) + pad * 2.0,
                    height: (max_y - min_y) + pad * 2.0,
                }
            }
            CanvasElement::Shape(s) => {
                let pad = s.width * 0.5 + if s.kind == ShapeKind::Arrow { 10.0 } else { 0.0 };
                let min_x = s.start.x.min(s.end.x) - pad;
                let min_y = s.start.y.min(s.end.y) - pad;
                let max_x = s.start.x.max(s.end.x) + pad;
                let max_y = s.start.y.max(s.end.y) + pad;
                Rectangle {
                    x: min_x,
                    y: min_y,
                    width: (max_x - min_x).max(2.0),
                    height: (max_y - min_y).max(2.0),
                }
            }
            CanvasElement::Text(t) => t.estimated_bounds(),
            CanvasElement::Image(img) => Rectangle {
                x: img.position.x,
                y: img.position.y,
                width: img.width,
                height: img.height,
            },
        }
    }

    pub fn translate(&mut self, delta: Vector) {
        match self {
            CanvasElement::Freehand(s) => {
                for p in &mut s.points {
                    p.x += delta.x;
                    p.y += delta.y;
                }
            }
            CanvasElement::Shape(s) => {
                s.start.x += delta.x;
                s.start.y += delta.y;
                s.end.x += delta.x;
                s.end.y += delta.y;
            }
            CanvasElement::Text(t) => {
                t.position.x += delta.x;
                t.position.y += delta.y;
            }
            CanvasElement::Image(img) => {
                img.position.x += delta.x;
                img.position.y += delta.y;
            }
        }
    }

    pub fn hit_test(&self, world: Point, tolerance: f32) -> bool {
        match self {
            CanvasElement::Freehand(s) => {
                let r = tolerance.max(s.width * 0.65);
                let r_sq = r * r;
                s.points.iter().any(|p| {
                    let dx = p.x - world.x;
                    let dy = p.y - world.y;
                    dx * dx + dy * dy <= r_sq
                })
            }
            CanvasElement::Shape(s) => {
                let tol = tolerance.max(s.width * 0.65);
                match s.kind {
                    ShapeKind::Line | ShapeKind::Arrow => {
                        dist_to_segment(world, s.start, s.end) <= tol
                    }
                    ShapeKind::Rect => {
                        let rx = s.start.x.min(s.end.x);
                        let ry = s.start.y.min(s.end.y);
                        let rw = (s.end.x - s.start.x).abs();
                        let rh = (s.end.y - s.start.y).abs();
                        let tl = Point::new(rx, ry);
                        let tr = Point::new(rx + rw, ry);
                        let bl = Point::new(rx, ry + rh);
                        let br = Point::new(rx + rw, ry + rh);
                        dist_to_segment(world, tl, tr)
                            .min(dist_to_segment(world, bl, br))
                            .min(dist_to_segment(world, tl, bl))
                            .min(dist_to_segment(world, tr, br))
                            <= tol
                    }
                    ShapeKind::Circle => {
                        let cx = (s.start.x + s.end.x) * 0.5;
                        let cy = (s.start.y + s.end.y) * 0.5;
                        let a = ((s.end.x - s.start.x).abs() * 0.5).max(1.0);
                        let b = ((s.end.y - s.start.y).abs() * 0.5).max(1.0);
                        let norm = ((world.x - cx) / a).hypot((world.y - cy) / b);
                        (norm - 1.0).abs() * a.min(b) <= tol
                    }
                    ShapeKind::Text => false,
                }
            }
            CanvasElement::Text(t) => {
                let b = t.estimated_bounds();
                point_in_rect(world, b, 4.0)
            }
            CanvasElement::Image(img) => {
                let b = Rectangle {
                    x: img.position.x,
                    y: img.position.y,
                    width: img.width,
                    height: img.height,
                };
                point_in_rect(world, b, 0.0)
            }
        }
    }
}

pub fn find_element_at(elements: &[CanvasElement], world: Point, zoom: f32) -> Option<usize> {
    let tol = 12.0 / zoom.max(0.25);
    for (idx, el) in elements.iter().enumerate().rev() {
        if el.hit_test(world, tol) {
            return Some(idx);
        }
    }
    None
}

pub fn selection_bounds(elements: &[CanvasElement], selected: &[usize], zoom: f32) -> Option<Rectangle> {
    if selected.is_empty() {
        return None;
    }
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &idx in selected {
        if let Some(el) = elements.get(idx) {
            let b = el.bounds();
            min_x = min_x.min(b.x);
            min_y = min_y.min(b.y);
            max_x = max_x.max(b.x + b.width);
            max_y = max_y.max(b.y + b.height);
        }
    }
    if !min_x.is_finite() {
        return None;
    }
    let pad = 10.0 / zoom.max(0.25);
    Some(Rectangle {
        x: min_x - pad,
        y: min_y - pad,
        width: (max_x - min_x) + pad * 2.0,
        height: (max_y - min_y) + pad * 2.0,
    })
}

pub fn rects_intersect(a: Rectangle, b: Rectangle) -> bool {
    a.x <= b.x + b.width && a.x + a.width >= b.x && a.y <= b.y + b.height && a.y + a.height >= b.y
}

pub fn point_in_rect(p: Point, r: Rectangle, pad: f32) -> bool {
    p.x >= r.x - pad && p.x <= r.x + r.width + pad && p.y >= r.y - pad && p.y <= r.y + r.height + pad
}

fn dist_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        return (p.x - a.x).hypot(p.y - a.y);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

#[derive(Debug, Default)]
pub struct ElementHistory {
    undo_stack: Vec<Vec<CanvasElement>>,
    redo_stack: Vec<Vec<CanvasElement>>,
}

impl ElementHistory {
    pub fn push(&mut self, snapshot: Vec<CanvasElement>) {
        if self.undo_stack.len() >= MAX_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current: Vec<CanvasElement>) -> Option<Vec<CanvasElement>> {
        let prev = self.undo_stack.pop()?;
        self.redo_stack.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: Vec<CanvasElement>) -> Option<Vec<CanvasElement>> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(current);
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::InkId;

    #[test]
    fn shift_snaps_rect_to_square_and_line_to_45_deg() {
        let mut rect = ShapeElement {
            kind: ShapeKind::Rect,
            ink: InkColor::Preset(InkId::Pink),
            width: 3.6,
            start: Point::new(0.0, 0.0),
            end: Point::new(0.0, 0.0),
        };
        rect.update_end(Point::new(100.0, 40.0), true);
        assert_eq!(rect.end, Point::new(100.0, 100.0));

        let mut line = ShapeElement {
            kind: ShapeKind::Arrow,
            ink: InkColor::Preset(InkId::Blue),
            width: 3.6,
            start: Point::new(0.0, 0.0),
            end: Point::new(0.0, 0.0),
        };
        line.update_end(Point::new(100.0, 10.0), true);
        assert!(line.end.y.abs() < 1e-3);
    }

    #[test]
    fn hit_test_and_translate_work_for_shapes_and_text() {
        let mut elements = vec![
            CanvasElement::Shape(ShapeElement {
                kind: ShapeKind::Rect,
                ink: InkColor::Preset(InkId::Green),
                width: 3.6,
                start: Point::new(0.0, 0.0),
                end: Point::new(100.0, 60.0),
            }),
            CanvasElement::Text(TextElement {
                ink: InkColor::Preset(InkId::Neutral),
                font_size: 20.0,
                position: Point::new(200.0, 50.0),
                content: String::from("Node A"),
            }),
        ];

        assert_eq!(find_element_at(&elements, Point::new(50.0, 1.0), 1.0), Some(0));
        assert_eq!(find_element_at(&elements, Point::new(210.0, 60.0), 1.0), Some(1));
        assert_eq!(find_element_at(&elements, Point::new(-80.0, -80.0), 1.0), None);

        elements[0].translate(Vector::new(25.0, -10.0));
        let b = elements[0].bounds();
        assert!((b.x - 23.2).abs() < 0.1);
    }

    #[test]
    fn scale_from_anchor_resizes_text_proportionally() {
        let mut t = CanvasElement::Text(TextElement {
            ink: InkColor::Preset(InkId::Pink),
            font_size: 20.0,
            position: Point::new(100.0, 50.0),
            content: String::from("Code"),
        });
        t.scale_from_anchor(Point::new(100.0, 50.0), 1.5);
        if let CanvasElement::Text(te) = t {
            assert!((te.font_size - 30.0).abs() < 1e-3);
        } else {
            panic!("expected text");
        }
    }
}
