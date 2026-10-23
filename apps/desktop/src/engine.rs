use crate::{
    cache::ElementCache,
    geometry::{
        EXCALIDRAW_PRESSURE_WIDTH_RATIO, PenGeometry, paths, segment_distance, stroke_geometry,
    },
    model::{Content, Element, Point},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, OnceLock},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub elements: Vec<Arc<Element>>,
}

#[derive(Clone, Debug)]
struct Edit {
    display: String,
    before: Board,
    after: Board,
}

#[derive(Default)]
pub struct Engine {
    pub boards: BTreeMap<String, Board>,
    geometry: ElementCache<HitGeometry>,
    undo: VecDeque<Vec<Edit>>,
    redo: Vec<Vec<Edit>>,
    transaction: Option<(String, Board)>,
}
impl Engine {
    pub fn committed_boards(&self) -> BTreeMap<String, Board> {
        let mut boards = self.boards.clone();
        if let Some((display, before)) = &self.transaction {
            boards.insert(display.clone(), before.clone());
        }
        boards
    }

    pub fn element_bounds(element: &Element) -> (Point, Point) {
        let geometry = HitGeometry::with_geometry(element, false);
        (geometry.min, geometry.max)
    }

    /// Pick the topmost painted mark, reusing the eraser's precise geometry.
    pub fn pick(&mut self, display: &str, at: Point, tolerance: f32) -> Option<Arc<Element>> {
        let board = self.boards.get(display)?;
        let frames = frame_bounds(board);
        board.elements.iter().rev().find_map(|element| {
            if element
                .appearance
                .frame
                .and_then(|id| frames.get(&id))
                .is_some_and(|bounds| clip_segment(at, at, *bounds, tolerance).is_none())
            {
                return None;
            }
            let geometry = self.geometry.get(element, HitGeometry::new);
            if !geometry.overlaps(at, at, tolerance) {
                return None;
            }
            let center = if element.appearance.angle == 0. {
                Point::default()
            } else {
                element.center()
            };
            let local = at.rotate(center, -element.appearance.angle);
            let interior = if let Content::Stroke { tool, points, .. } = &element.content {
                (element.appearance.fill.is_some()
                    && *tool != crate::model::Tool::Arrow
                    && (*tool != crate::model::Tool::Line || crate::geometry::path_is_loop(points))
                    || matches!(
                        tool,
                        crate::model::Tool::Rectangle
                            | crate::model::Tool::Diamond
                            | crate::model::Tool::Ellipse
                    ))
                    && geometry.interior.as_ref().map_or_else(
                        || {
                            paths(*tool, points, element.width)
                                .first()
                                .is_some_and(|path| crate::geometry::polygon_contains(path, local))
                        },
                        |path| crate::geometry::polygon_contains(path, local),
                    )
            } else {
                false
            };
            (geometry.overlaps(at, at, tolerance)
                && (interior || hit(element, geometry, at, at, tolerance)))
            .then(|| element.clone())
        })
    }

    pub fn begin(&mut self, display: &str) {
        self.commit();
        let board = self.boards.entry(display.into()).or_default().clone();
        self.transaction = Some((display.into(), board));
    }
    pub fn commit(&mut self) {
        if let Some((display, before)) = self.transaction.take() {
            let after = self.boards.get(&display).cloned().unwrap_or_default();
            if before != after {
                self.undo.push_back(vec![Edit {
                    display,
                    before,
                    after,
                }]);
                if self.undo.len() > 64 {
                    self.undo.pop_front();
                }
                self.redo.clear();
            }
        }
    }
    pub fn cancel(&mut self) {
        if let Some((display, before)) = self.transaction.take() {
            self.boards.insert(display, before);
        }
    }
    #[cfg(test)]
    pub fn add(&mut self, display: &str, element: Element) {
        if !element.valid() {
            return;
        }
        self.begin(display);
        self.boards
            .entry(display.into())
            .or_default()
            .elements
            .push(Arc::new(element));
        self.commit();
    }
    /// Whole-stroke erasure, swept between samples so quick motion cannot skip ink.
    pub fn erase(&mut self, display: &str, from: Point, to: Point, radius: f32) {
        if let Some(board) = self.boards.get_mut(display) {
            let frames = frame_bounds(board);
            board.elements.retain(|element| {
                let (from, to) =
                    if let Some(bounds) = element.appearance.frame.and_then(|id| frames.get(&id)) {
                        let Some(clipped) = clip_segment(from, to, *bounds, radius) else {
                            return true;
                        };
                        clipped
                    } else {
                        (from, to)
                    };
                let geometry = self.geometry.get(element, HitGeometry::new);
                !geometry.overlaps(from, to, radius) || !hit(element, geometry, from, to, radius)
            });
        }
    }
    /// Clearing all displays is a single undoable action.
    pub fn clear_all(&mut self) {
        self.commit();
        let mut edits = Vec::new();
        for (display, board) in &mut self.boards {
            if !board.elements.is_empty() {
                edits.push(Edit {
                    display: display.clone(),
                    before: std::mem::take(board),
                    after: Board::default(),
                });
            }
        }
        if !edits.is_empty() {
            self.undo.push_back(edits);
            if self.undo.len() > 64 {
                self.undo.pop_front();
            }
            self.redo.clear();
        }
    }
    pub fn undo(&mut self) {
        self.commit();
        if let Some(edits) = self.undo.pop_back() {
            for edit in &edits {
                self.boards
                    .insert(edit.display.clone(), edit.before.clone());
            }
            self.redo.push(edits);
        }
    }
    pub fn redo(&mut self) {
        self.commit();
        if let Some(edits) = self.redo.pop() {
            for edit in &edits {
                self.boards.insert(edit.display.clone(), edit.after.clone());
            }
            self.undo.push_back(edits);
        }
    }
    /// Exercised by unit tests only.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn prune(&mut self, now: f64) {
        self.geometry.prune();
        for board in self.boards.values_mut() {
            board.elements.retain(|e| e.opacity(now) > 0.0);
        }
    }
}

fn frame_bounds(board: &Board) -> std::collections::HashMap<u64, (Point, Point)> {
    board
        .elements
        .iter()
        .filter(|e| {
            matches!(
                e.content,
                Content::Stroke {
                    tool: crate::model::Tool::Frame,
                    ..
                }
            )
        })
        .map(|e| (e.appearance.id, Engine::element_bounds(e)))
        .collect()
}
pub(crate) fn clip_segment(
    from: Point,
    to: Point,
    (min, max): (Point, Point),
    radius: f32,
) -> Option<(Point, Point)> {
    let delta = Point::new(to.x - from.x, to.y - from.y);
    let mut low = 0_f32;
    let mut high = 1_f32;
    for (origin, delta, min, max) in [
        (from.x, delta.x, min.x - radius, max.x + radius),
        (from.y, delta.y, min.y - radius, max.y + radius),
    ] {
        if delta.abs() < f32::EPSILON {
            if origin < min || origin > max {
                return None;
            }
        } else {
            let a = (min - origin) / delta;
            let b = (max - origin) / delta;
            low = low.max(a.min(b));
            high = high.min(a.max(b));
            if low > high {
                return None;
            }
        }
    }
    Some((
        Point::new(from.x + delta.x * low, from.y + delta.y * low),
        Point::new(from.x + delta.x * high, from.y + delta.y * high),
    ))
}

struct HitGeometry {
    min: Point,
    max: Point,
    pen: OnceLock<PenGeometry>,
    paths: Vec<Vec<Point>>,
    fills: Vec<Vec<Point>>,
    interior: Option<Vec<Point>>,
    stroke_width: f32,
}
impl HitGeometry {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional."
    )]
    fn new(element: &Element) -> Self {
        Self::with_geometry(element, true)
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
    )]
    fn with_geometry(element: &Element, rough: bool) -> Self {
        let mut min = Point::new(f32::INFINITY, f32::INFINITY);
        let mut max = Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        let mut include = |p: Point, radius: f32| {
            min.x = min.x.min(p.x - radius);
            min.y = min.y.min(p.y - radius);
            max.x = max.x.max(p.x + radius);
            max.y = max.y.max(p.y + radius);
        };
        let mut geometry = Self {
            min: Point::default(),
            max: Point::default(),
            pen: OnceLock::new(),
            paths: Vec::new(),
            fills: Vec::new(),
            interior: crate::geometry::rounded_outline(element),
            stroke_width: element.width,
        };
        match &element.content {
            Content::Stroke {
                tool: crate::model::Tool::Pen | crate::model::Tool::Highlighter,
                points,
                ink,
            } => {
                let radius = if ink.is_some_and(|ink| ink.pressure) {
                    element.width * EXCALIDRAW_PRESSURE_WIDTH_RATIO as f32
                } else {
                    element.width
                };
                for sample in points {
                    include(sample.point, radius);
                }
            }
            Content::Stroke { tool, points, .. } => {
                if let Some(paths) = rough
                    .then(|| crate::geometry::rough_paths(element))
                    .flatten()
                {
                    geometry.paths = paths.strokes;
                    geometry.fills = paths.fills;
                    geometry.stroke_width = paths.stroke_width;
                } else {
                    geometry.paths = paths(*tool, points, element.width);
                }
                for path in geometry.paths.iter().chain(&geometry.fills) {
                    for point in path {
                        include(*point, geometry.stroke_width / 2.0);
                    }
                }
            }
            Content::Text { at, bounds, .. } | Content::Image { at, bounds, .. } => {
                include(*at, 0.0);
                include(Point::new(at.x + bounds.x, at.y + bounds.y), 0.0);
            }
        }
        if element.appearance.angle != 0. {
            let center = element.center();
            let corners = [min, Point::new(max.x, min.y), max, Point::new(min.x, max.y)];
            min = Point::new(f32::INFINITY, f32::INFINITY);
            max = Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
            for point in corners {
                let point = point.rotate(center, element.appearance.angle);
                min.x = min.x.min(point.x);
                min.y = min.y.min(point.y);
                max.x = max.x.max(point.x);
                max.y = max.y.max(point.y);
            }
        }
        geometry.min = min;
        geometry.max = max;
        geometry
    }
    fn overlaps(&self, from: Point, to: Point, radius: f32) -> bool {
        from.x.min(to.x) - radius <= self.max.x
            && from.x.max(to.x) + radius >= self.min.x
            && from.y.min(to.y) - radius <= self.max.y
            && from.y.max(to.y) + radius >= self.min.y
    }
}

fn hit(element: &Element, geometry: &HitGeometry, from: Point, to: Point, radius: f32) -> bool {
    let center = if element.appearance.angle == 0. {
        Point::default()
    } else {
        element.center()
    };
    let from = from.rotate(center, -element.appearance.angle);
    let to = to.rotate(center, -element.appearance.angle);
    if element.appearance.fill.is_some()
        && let Content::Stroke { tool, points, .. } = &element.content
        && *tool != crate::model::Tool::Arrow
        && (*tool != crate::model::Tool::Line || crate::geometry::path_is_loop(points))
        && geometry.interior.as_ref().map_or_else(
            || {
                paths(*tool, points, element.width)
                    .first()
                    .is_some_and(|path| {
                        crate::geometry::polygon_contains(path, from)
                            || crate::geometry::polygon_contains(path, to)
                    })
            },
            |path| {
                crate::geometry::polygon_contains(path, from)
                    || crate::geometry::polygon_contains(path, to)
            },
        )
    {
        return true;
    }
    if geometry.fills.iter().any(|path| {
        crate::geometry::polygon_contains(path, from) || crate::geometry::polygon_contains(path, to)
    }) {
        return true;
    }
    match &element.content {
        Content::Stroke {
            tool: tool @ (crate::model::Tool::Pen | crate::model::Tool::Highlighter),
            points,
            ink,
        } => geometry
            .pen
            .get_or_init(|| {
                stroke_geometry(
                    points,
                    element.width,
                    *tool == crate::model::Tool::Highlighter,
                    *ink,
                )
            })
            .intersects_sweep(from, to, radius),
        Content::Stroke { .. } => geometry.paths.iter().any(|path| {
            if path.len() == 1 {
                segment_distance(from, to, path[0], path[0]) <= radius + geometry.stroke_width / 2.0
            } else {
                path.windows(2).any(|p| {
                    segment_distance(from, to, p[0], p[1]) <= radius + geometry.stroke_width / 2.0
                })
            }
        }),
        Content::Text { at, bounds, .. } | Content::Image { at, bounds, .. } => {
            let width = bounds.x;
            let height = bounds.y;
            let corners = [
                *at,
                Point::new(at.x + width, at.y),
                Point::new(at.x + width, at.y + height),
                Point::new(at.x, at.y + height),
                *at,
            ];
            let inside = |p: Point| {
                p.x >= at.x && p.x <= at.x + width && p.y >= at.y && p.y <= at.y + height
            };
            inside(from)
                || inside(to)
                || corners
                    .windows(2)
                    .any(|p| segment_distance(from, to, p[0], p[1]) <= radius)
        }
    }
}

#[cfg(test)]
mod memory_tests {
    use super::*;
    use crate::model::{Fade, Sample, Tool};
    use std::collections::HashMap;

    #[test]
    fn distant_erasure_skips_pen_meshes_and_nearby_checks_reuse_them() {
        let mut engine = Engine::default();
        let element = Element {
            content: Content::Stroke {
                ink: None,
                tool: Tool::Pen,
                points: vec![
                    Sample::new(Point::new(50.0, 50.0), None),
                    Sample::new(Point::new(100.0, 100.0), None),
                ],
            },
            color: [255, 0, 0],
            width: 2.0,
            fade: Fade::Off,
            created: 0.0,
            appearance: Default::default(),
        };
        engine.add("screen", element);
        let ink = engine.boards["screen"].elements[0].clone();
        engine.erase(
            "screen",
            Point::new(500.0, 500.0),
            Point::new(600.0, 600.0),
            3.0,
        );
        assert!(
            engine
                .geometry
                .get(&ink, HitGeometry::new)
                .pen
                .get()
                .is_none()
        );
        engine.erase(
            "screen",
            Point::new(50.0, 100.0),
            Point::new(50.0, 100.0),
            3.0,
        );
        let vertices = engine
            .geometry
            .get(&ink, HitGeometry::new)
            .pen
            .get()
            .unwrap()
            .outline
            .as_ptr();
        engine.erase(
            "screen",
            Point::new(50.0, 100.0),
            Point::new(50.0, 100.0),
            3.0,
        );
        assert_eq!(
            vertices,
            engine
                .geometry
                .get(&ink, HitGeometry::new)
                .pen
                .get()
                .unwrap()
                .outline
                .as_ptr()
        );
        assert_eq!(engine.boards["screen"].elements.len(), 1);
    }

    #[test]
    fn undo_history_does_not_duplicate_stroke_sample_buffers() {
        let mut engine = Engine::default();
        for i in 0..64 {
            engine.add(
                "screen",
                Element {
                    content: Content::Stroke {
                        ink: None,
                        tool: Tool::Pen,
                        points: (0..512)
                            .map(|p| Sample::new(Point::new(p as f32, i as f32), None))
                            .collect(),
                    },
                    color: [255, 0, 0],
                    width: 2.0,
                    fade: Fade::Off,
                    created: i as f64,
                    appearance: Default::default(),
                },
            );
        }
        let mut allocations = HashMap::new();
        let mut inspect = |board: &Board| {
            for element in &board.elements {
                if let Content::Stroke { points, .. } = &element.content {
                    allocations.insert(
                        points.as_ptr() as usize,
                        points.capacity() * size_of::<Sample>(),
                    );
                }
            }
        };
        for board in engine.boards.values() {
            inspect(board);
        }
        for edits in &engine.undo {
            for edit in edits {
                inspect(&edit.before);
                inspect(&edit.after);
            }
        }
        let retained: usize = allocations.values().sum();
        let document_bytes = 64 * 512 * size_of::<Sample>();
        println!("Retained {retained} sample bytes for {document_bytes} bytes of ink");
        assert!(
            retained <= document_bytes * 2,
            "Undo retained {retained} bytes of point buffers for a {document_bytes}-byte drawing"
        );
    }
}
