use super::*;

/// Logical display coordinates, independent of the monitor's physical scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionBounds {
    pub min: Point,
    pub max: Point,
}
impl SelectionBounds {
    fn between(a: Point, b: Point) -> Self {
        Self {
            min: Point::new(a.x.min(b.x), a.y.min(b.y)),
            max: Point::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }
    pub fn corners(self) -> [Point; 4] {
        [
            self.min,
            Point::new(self.max.x, self.min.y),
            self.max,
            Point::new(self.min.x, self.max.y),
        ]
    }
    pub fn rotation_handle(self, zoom: f32) -> Point {
        Point::new((self.min.x + self.max.x) / 2., self.min.y - 28. / zoom)
    }
    fn contains(self, other: Self) -> bool {
        other.min.x >= self.min.x
            && other.max.x <= self.max.x
            && other.min.y >= self.min.y
            && other.max.y <= self.max.y
    }
}

#[derive(Default)]
pub(super) struct Selection {
    display: String,
    pub(super) elements: Vec<Arc<Element>>,
    extend: bool,
    gesture: Option<Gesture>,
}
impl Selection {
    pub fn dragging(&self) -> bool {
        self.gesture.is_some()
    }
}
struct Gesture {
    pointer: u64,
    start: Point,
    end: Point,
    before: Vec<Arc<Element>>,
    mode: Mode,
}
enum Mode {
    Marquee,
    Lasso(Vec<Point>),
    Move(Vec<(usize, Arc<Element>)>),
    Vertex {
        original: (usize, Arc<Element>),
        vertex: usize,
    },
    Rotate {
        originals: Vec<(usize, Arc<Element>)>,
        center: Point,
        angle: f32,
    },
    Resize {
        originals: Vec<(usize, Arc<Element>)>,
        bounds: SelectionBounds,
        corner: usize,
    },
}

impl Editor {
    pub fn extend_selection(&mut self, extend: bool) {
        self.selection.extend = extend;
    }
    pub fn selection_bounds(&self, display: &str) -> Option<SelectionBounds> {
        if self.selection.display != display {
            return None;
        }
        bounds(&self.selection.elements)
    }
    pub fn selection_rotates(&self, display: &str) -> bool {
        self.selection.display == display
            && !self.selection.elements.iter().any(|e| {
                matches!(
                    e.content,
                    Content::Stroke {
                        tool: Tool::Frame,
                        ..
                    }
                )
            })
    }
    pub fn selection_vertices(&self, display: &str) -> Vec<Point> {
        if self.selection.display != display || self.selection.elements.len() != 1 {
            return Vec::new();
        }
        let element = &self.selection.elements[0];
        if let Content::Stroke {
            tool: Tool::Line | Tool::Arrow,
            points,
            ..
        } = &element.content
        {
            if element.appearance.fill_only {
                return Vec::new();
            }
            points
                .iter()
                .map(|p| p.point.rotate(element.center(), element.appearance.angle))
                .collect()
        } else {
            Vec::new()
        }
    }
    pub fn selection_lasso(&self, display: &str) -> Option<&[Point]> {
        if self.selection.display != display {
            return None;
        }
        match &self.selection.gesture.as_ref()?.mode {
            Mode::Lasso(points) => Some(points),
            _ => None,
        }
    }
    pub fn selection_marquee(&self, display: &str) -> Option<SelectionBounds> {
        if self.selection.display != display {
            return None;
        }
        let gesture = self.selection.gesture.as_ref()?;
        matches!(gesture.mode, Mode::Marquee)
            .then(|| SelectionBounds::between(gesture.start, gesture.end))
    }
    pub(super) fn prune_selection(&mut self) {
        if let Some(board) = self.engine.boards.get(&self.selection.display) {
            self.selection
                .elements
                .retain(|selected| board.elements.iter().any(|e| Arc::ptr_eq(e, selected)));
        } else {
            self.selection.elements.clear();
        }
    }
    pub(super) fn finish_selection(&mut self, commit: bool) {
        if let Some(gesture) = self.selection.gesture.take() {
            if commit {
                if let Mode::Resize { originals, .. } = &gesture.mode {
                    let frames: Vec<_> = originals
                        .iter()
                        .filter(|(_, e)| {
                            matches!(
                                e.content,
                                Content::Stroke {
                                    tool: Tool::Frame,
                                    ..
                                }
                            )
                        })
                        .map(|(_, e)| e.appearance.id)
                        .collect();
                    for id in frames {
                        self.reconcile_resized_frame(&self.selection.display.clone(), id);
                    }
                }
                self.update_bindings(&self.selection.display.clone());
                let ids: Vec<_> = self
                    .selection
                    .elements
                    .iter()
                    .map(|e| e.appearance.id)
                    .collect();
                if let Some(board) = self.engine.boards.get(&self.selection.display) {
                    self.selection.elements = board
                        .elements
                        .iter()
                        .filter(|e| ids.contains(&e.appearance.id))
                        .cloned()
                        .collect();
                }
                self.engine.commit();
            } else {
                self.engine.cancel();
                self.selection.elements = gesture.before;
            }
            self.prune_selection();
        }
    }
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::unwrap_used,
        reason = "Keep the drawing interaction state transitions together. Keep the drawing interaction sequence together in execution order. Earlier guards establish that the drawing state and point collections are present."
    )]
    pub(super) fn selection_pointer(&mut self, display: &str, id: u64, phase: Phase, at: Point) {
        if phase == Phase::Start {
            // A second touch must not replace another pointer's transaction.
            if self.selection.dragging() {
                return;
            }
            if self.selection.display != display {
                self.selection.elements.clear();
                self.selection.display = display.into();
            }
            self.prune_selection();
            let before = self.selection.elements.clone();
            let handle = self.selection_bounds(display).and_then(|bounds| {
                bounds
                    .corners()
                    .iter()
                    .position(|p| p.distance(at) <= 8. / self.viewport(display).zoom)
                    .map(|corner| (bounds, corner))
            });
            let rotation = self.selection_bounds(display).filter(|b| {
                if !self.selection_rotates(display) {
                    return false;
                }

                b.rotation_handle(self.viewport(display).zoom).distance(at)
                    <= 8. / self.viewport(display).zoom
            });
            let vertex = self
                .selection_vertices(display)
                .iter()
                .position(|p| p.distance(at) <= 6. / self.viewport(display).zoom);
            let mode = if let Some(vertex) = vertex {
                Mode::Vertex {
                    original: self.selected_originals().into_iter().next().unwrap(),
                    vertex,
                }
            } else if let Some(bounds) = rotation {
                let center = Point::new(
                    (bounds.min.x + bounds.max.x) / 2.,
                    (bounds.min.y + bounds.max.y) / 2.,
                );
                Mode::Rotate {
                    originals: self.selected_originals(),
                    center,
                    angle: (at.y - center.y).atan2(at.x - center.x),
                }
            } else if let Some((bounds, corner)) = handle {
                let mut originals = self.selected_originals();
                if self.selection.elements.len() == 1
                    && matches!(
                        self.selection.elements[0].content,
                        Content::Stroke {
                            tool: Tool::Frame,
                            ..
                        }
                    )
                {
                    let id = self.selection.elements[0].appearance.id;
                    originals.retain(|(_, e)| e.appearance.id == id);
                }
                Mode::Resize {
                    originals,
                    bounds,
                    corner,
                }
            } else if let Some(picked) =
                self.engine
                    .pick(display, at, 6. / self.viewport(display).zoom)
            {
                let selected = self
                    .selection
                    .elements
                    .iter()
                    .position(|e| Arc::ptr_eq(e, &picked));
                if self.selection.extend {
                    if let Some(index) = selected {
                        self.selection.elements.remove(index);
                    } else {
                        self.selection.elements.push(picked);
                    }
                } else if selected.is_none() {
                    self.selection.elements = vec![picked];
                }
                Mode::Move(self.selected_originals())
            } else if !self.selection.extend
                && self
                    .selection_bounds(display)
                    .is_some_and(|b| b.contains(SelectionBounds::between(at, at)))
            {
                Mode::Move(self.selected_originals())
            } else {
                if !self.selection.extend {
                    self.selection.elements.clear();
                }
                if self.tool == Tool::Lasso {
                    Mode::Lasso(vec![at])
                } else {
                    Mode::Marquee
                }
            };
            if !matches!(mode, Mode::Marquee | Mode::Lasso(_)) {
                self.engine.begin(display);
            }
            self.selection.gesture = Some(Gesture {
                pointer: id,
                start: at,
                end: at,
                before,
                mode,
            });
            return;
        }
        let Some(mut gesture) = self.selection.gesture.take() else {
            return;
        };
        if gesture.pointer != id || self.selection.display != display {
            self.selection.gesture = Some(gesture);
            return;
        }
        if phase == Phase::Cancel {
            self.selection.gesture = Some(gesture);
            self.finish_selection(false);
            return;
        }
        gesture.end = at;
        match &mut gesture.mode {
            Mode::Marquee => {
                let area = SelectionBounds::between(gesture.start, at);
                let mut elements = if self.selection.extend {
                    gesture.before.clone()
                } else {
                    Vec::new()
                };
                if let Some(board) = self.engine.boards.get(display) {
                    for element in &board.elements {
                        let (min, max) = Engine::element_bounds(element);
                        if area.contains(SelectionBounds { min, max })
                            && !elements.iter().any(|e| Arc::ptr_eq(e, element))
                        {
                            elements.push(element.clone());
                        }
                    }
                }
                self.selection.elements = elements;
            }
            Mode::Lasso(points) => {
                if points.last().is_none_or(|p| p.distance(at) > 0.5) {
                    points.push(at);
                }
                self.selection.elements = if self.selection.extend {
                    gesture.before.clone()
                } else {
                    Vec::new()
                };
                if let Some(board) = self.engine.boards.get(display) {
                    for element in &board.elements {
                        let clip = element
                            .appearance
                            .frame
                            .and_then(|id| {
                                board
                                    .elements
                                    .iter()
                                    .find(|frame| frame.appearance.id == id)
                            })
                            .map(|frame| Engine::element_bounds(frame));
                        if crate::geometry::lasso_contains(element, points, clip)
                            && !self
                                .selection
                                .elements
                                .iter()
                                .any(|e| Arc::ptr_eq(e, element))
                        {
                            self.selection.elements.push(element.clone());
                        }
                    }
                    let frames: Vec<_> = self
                        .selection
                        .elements
                        .iter()
                        .filter(|e| {
                            matches!(
                                e.content,
                                Content::Stroke {
                                    tool: Tool::Frame,
                                    ..
                                }
                            )
                        })
                        .map(|e| e.appearance.id)
                        .collect();
                    self.selection
                        .elements
                        .retain(|e| e.appearance.frame.is_none_or(|id| !frames.contains(&id)));
                }
            }
            Mode::Vertex {
                original: (index, original),
                vertex,
            } => {
                let mut element = original.as_ref().clone();
                let center = element.center();
                let angle = element.appearance.angle;
                if let Content::Stroke { tool, points, .. } = &mut element.content {
                    for point in points.iter_mut() {
                        point.point = point.point.rotate(center, angle);
                    }
                    points[*vertex].point = at;
                    element.appearance.angle = 0.;
                    let last = points.len() - 1;
                    if *tool == Tool::Arrow && (*vertex == 0 || *vertex == last) {
                        let binding = if phase == Phase::End {
                            self.binding_at(display, at)
                        } else {
                            None
                        };
                        if let Some((_, point)) = &binding {
                            points[*vertex].point = *point;
                        }
                        if *vertex == 0 {
                            element.appearance.start_binding = binding.map(|(b, _)| b);
                        } else {
                            element.appearance.end_binding = binding.map(|(b, _)| b);
                        }
                    }
                }
                if element.valid()
                    && let Some(board) = self.engine.boards.get_mut(display)
                {
                    let element = Arc::new(element);
                    board.elements[*index] = element.clone();
                    self.selection.elements = vec![element];
                }
            }
            Mode::Rotate {
                originals,
                center,
                angle,
            } => {
                let delta = (at.y - center.y).atan2(at.x - center.x) - *angle;
                let delta = if self.constrain {
                    (delta / (std::f32::consts::PI / 12.)).round() * (std::f32::consts::PI / 12.)
                } else {
                    delta
                };
                let mut rotated = Vec::new();
                for (index, original) in originals {
                    let old_center = original.center();
                    let new_center = old_center.rotate(*center, delta);
                    let mut element = original.as_ref().clone();
                    translate(
                        &mut element,
                        Point::new(new_center.x - old_center.x, new_center.y - old_center.y),
                    );
                    element.appearance.angle = original.appearance.angle + delta;
                    rotated.push((*index, Arc::new(element)));
                }
                if rotated.iter().all(|(_, e)| e.valid())
                    && let Some(board) = self.engine.boards.get_mut(display)
                {
                    self.selection.elements.clear();
                    for (index, element) in rotated {
                        board.elements[index] = element.clone();
                        self.selection.elements.push(element);
                    }
                }
            }
            Mode::Move(originals) => {
                let delta = Point::new(at.x - gesture.start.x, at.y - gesture.start.y);
                self.transform_selected(
                    originals,
                    |p| Point::new(p.x + delta.x, p.y + delta.y),
                    1.,
                );
            }
            Mode::Resize {
                originals,
                bounds,
                corner,
            } => {
                let anchor = if self.centered {
                    Point::new(
                        (bounds.min.x + bounds.max.x) / 2.,
                        (bounds.min.y + bounds.max.y) / 2.,
                    )
                } else {
                    bounds.corners()[(*corner + 2) % 4]
                };
                let handle = bounds.corners()[*corner];
                // Account for the grab offset to avoid a jump at pointer-down.
                let target = Point::new(
                    handle.x + at.x - gesture.start.x,
                    handle.y + at.y - gesture.start.y,
                );
                let can_flip = originals.iter().all(|(_, e)| {
                    matches!(e.content, Content::Stroke { .. } | Content::Image { .. })
                        && e.appearance.angle == 0.
                });
                let ratio = |to: f32, from: f32| {
                    if from.abs() < 0.001 {
                        1.
                    } else {
                        let scale = to / from;
                        if can_flip {
                            scale.signum() * scale.abs().clamp(0.01, 100.)
                        } else {
                            scale.clamp(0.01, 100.)
                        }
                    }
                };
                let sx = ratio(target.x - anchor.x, handle.x - anchor.x);
                let sy = ratio(target.y - anchor.y, handle.y - anchor.y);
                // Text remains proportional; other marks can stretch on both axes.
                let text = self.constrain
                    || originals.iter().any(|(_, e)| {
                        matches!(e.content, Content::Text { .. } | Content::Image { .. })
                            || e.appearance.angle != 0.
                    });
                let (sx, sy) = if text {
                    let s = sx.abs().max(sy.abs());
                    (s * sx.signum(), s * sy.signum())
                } else {
                    (sx, sy)
                };
                self.transform_selected(
                    originals,
                    |p| {
                        Point::new(
                            anchor.x + (p.x - anchor.x) * sx,
                            anchor.y + (p.y - anchor.y) * sy,
                        )
                    },
                    sx.abs().min(sy.abs()),
                );
            }
        }
        self.selection.gesture = Some(gesture);
        if phase == Phase::End {
            self.finish_selection(true);
        }
    }
    fn selected_originals(&self) -> Vec<(usize, Arc<Element>)> {
        self.engine
            .boards
            .get(&self.selection.display)
            .into_iter()
            .flat_map(|board| board.elements.iter().enumerate())
            .filter(|(_, e)| {
                self.selection
                    .elements
                    .iter()
                    .any(|s| Arc::ptr_eq(e, s) || e.appearance.frame == Some(s.appearance.id))
            })
            .map(|(i, e)| (i, e.clone()))
            .collect()
    }
    fn transform_selected(
        &mut self,
        originals: &[(usize, Arc<Element>)],
        map: impl Fn(Point) -> Point,
        text_scale: f32,
    ) {
        let replacements: Vec<_> = originals
            .iter()
            .map(|(index, original)| {
                let mut element = original.as_ref().clone();
                match &mut element.content {
                    Content::Stroke { points, .. } => {
                        for sample in points {
                            sample.point = map(sample.point);
                        }
                    }
                    Content::Image { at, bounds, .. } => {
                        let end = map(Point::new(at.x + bounds.x, at.y + bounds.y));
                        let start = map(*at);
                        element.appearance.image_flip_x ^= end.x < start.x;
                        element.appearance.image_flip_y ^= end.y < start.y;
                        *at = Point::new(start.x.min(end.x), start.y.min(end.y));
                        *bounds = Point::new(
                            (end.x - start.x).abs().max(1.),
                            (end.y - start.y).abs().max(1.),
                        );
                    }
                    Content::Text {
                        at,
                        bounds,
                        font_size,
                        ..
                    } => {
                        *at = map(*at);
                        let size = (*font_size * text_scale).clamp(1., 500.);
                        let scale = size / *font_size;
                        *bounds = Point::new(bounds.x * scale, bounds.y * scale);
                        *font_size = size;
                    }
                }
                if element != **original {
                    let selected_ids: Vec<_> =
                        originals.iter().map(|(_, e)| e.appearance.id).collect();
                    if element
                        .appearance
                        .start_binding
                        .as_ref()
                        .is_some_and(|b| !selected_ids.contains(&b.target))
                    {
                        element.appearance.start_binding = None;
                    }
                    if element
                        .appearance
                        .end_binding
                        .as_ref()
                        .is_some_and(|b| !selected_ids.contains(&b.target))
                    {
                        element.appearance.end_binding = None;
                    }
                }
                // A click without movement must preserve mesh/cache identity.
                let element = if element == **original {
                    original.clone()
                } else {
                    Arc::new(element)
                };
                (*index, element)
            })
            .collect();
        if replacements.iter().any(|(_, e)| !e.valid()) {
            return;
        }
        let selected_ids: std::collections::HashSet<_> = self
            .selection
            .elements
            .iter()
            .map(|e| e.appearance.id)
            .collect();
        if let Some(board) = self.engine.boards.get_mut(&self.selection.display) {
            self.selection.elements.clear();
            for (index, element) in replacements {
                board.elements[index] = element.clone();
                if selected_ids.contains(&element.appearance.id) {
                    self.selection.elements.push(element);
                }
            }
        }
    }
    pub(super) fn select_all(&mut self) {
        if !self.tool.is_selection() {
            return;
        }
        self.finish_selection(true);
        if let Some(board) = self.engine.boards.get(&self.selection.display) {
            self.selection.elements = board.elements.clone();
        }
    }
    /// Set the display for keyboard selection before a pointer has been used.
    pub fn selection_display(&mut self, display: &str) {
        if !self.selection.dragging() && self.selection.display != display {
            self.selection.display = display.into();
            self.selection.elements.clear();
        }
    }
    pub(super) fn delete_selected(&mut self) {
        self.finish_selection(true);
        self.prune_selection();
        if self.selection.elements.is_empty() {
            return;
        }
        self.engine.begin(&self.selection.display);
        if let Some(board) = self.engine.boards.get_mut(&self.selection.display) {
            board
                .elements
                .retain(|e| !self.selection.elements.iter().any(|s| Arc::ptr_eq(e, s)));
        }
        self.selection.elements.clear();
        self.update_bindings(&self.selection.display.clone());
        self.engine.commit();
    }
    pub(super) fn nudge_selected(&mut self, delta: Point) {
        if !delta.finite() {
            return;
        }
        self.finish_selection(true);
        self.prune_selection();
        let originals = self.selected_originals();
        if originals.is_empty() {
            return;
        }
        self.engine.begin(&self.selection.display);
        self.transform_selected(&originals, |p| Point::new(p.x + delta.x, p.y + delta.y), 1.);
        self.update_bindings(&self.selection.display.clone());
        self.engine.commit();
    }
    pub(super) fn duplicate_selected(&mut self) {
        self.finish_selection(true);
        self.prune_selection();
        if self.selection.elements.is_empty() {
            return;
        }
        let sources = self.selected_originals();
        let mut ids = HashMap::new();
        for (_, source) in &sources {
            self.next_element_id += 1;
            ids.insert(source.appearance.id, self.next_element_id);
        }
        let selected_duplicates: std::collections::HashSet<_> = self
            .selection
            .elements
            .iter()
            .filter_map(|e| ids.get(&e.appearance.id).copied())
            .collect();
        self.engine.begin(&self.selection.display);
        if let Some(board) = self.engine.boards.get_mut(&self.selection.display) {
            let mut originals = Vec::new();
            for (_, source) in sources {
                let mut element = source.as_ref().clone();
                element.appearance.id = ids[&element.appearance.id];
                element.appearance.frame = element
                    .appearance
                    .frame
                    .map(|id| ids.get(&id).copied().unwrap_or(id));
                for binding in [
                    &mut element.appearance.start_binding,
                    &mut element.appearance.end_binding,
                ]
                .into_iter()
                .flatten()
                {
                    binding.target = ids.get(&binding.target).copied().unwrap_or(binding.target);
                }
                let element = Arc::new(element);
                let index = board.elements.len();
                board.elements.push(element.clone());
                originals.push((index, element));
            }
            self.selection.elements = originals
                .iter()
                .filter(|(_, e)| selected_duplicates.contains(&e.appearance.id))
                .map(|(_, e)| e.clone())
                .collect();
            self.transform_selected(&originals, |p| Point::new(p.x + 16., p.y + 16.), 1.);
        }
        self.update_bindings(&self.selection.display.clone());
        self.engine.commit();
    }
}
fn bounds(elements: &[Arc<Element>]) -> Option<SelectionBounds> {
    let mut result: Option<SelectionBounds> = None;
    for element in elements {
        let (min, max) = Engine::element_bounds(element);
        result = Some(
            result.map_or(SelectionBounds { min, max }, |b| SelectionBounds {
                min: Point::new(b.min.x.min(min.x), b.min.y.min(min.y)),
                max: Point::new(b.max.x.max(max.x), b.max.y.max(max.y)),
            }),
        );
    }
    result
}

fn translate(element: &mut Element, delta: Point) {
    let map = |p: &mut Point| {
        p.x += delta.x;
        p.y += delta.y;
    };
    match &mut element.content {
        Content::Stroke { points, .. } => {
            for sample in points {
                map(&mut sample.point);
            }
        }
        Content::Text { at, .. } | Content::Image { at, .. } => map(at),
    }
}

impl Editor {
    pub(super) fn restyle_selected(&mut self, style: impl Fn(&mut Element)) {
        if !self.tool.is_selection() {
            return;
        }
        self.finish_selection(true);
        self.prune_selection();
        let originals = self.selected_originals();
        if originals.is_empty() {
            return;
        }
        self.engine.begin(&self.selection.display);
        if let Some(board) = self.engine.boards.get_mut(&self.selection.display) {
            self.selection.elements.clear();
            for (index, original) in originals {
                let mut element = original.as_ref().clone();
                style(&mut element);
                if element.valid() {
                    let element = Arc::new(element);
                    board.elements[index] = element.clone();
                    self.selection.elements.push(element);
                }
            }
        }
        self.engine.commit();
    }
}

impl Editor {
    pub fn selection_has_arrows(&self) -> bool {
        self.selection.elements.iter().any(|e| {
            matches!(
                e.content,
                Content::Stroke {
                    tool: Tool::Arrow,
                    ..
                }
            )
        })
    }
    pub fn selected_roundness(&self) -> Option<bool> {
        self.selection
            .elements
            .iter()
            .rev()
            .find(|e| {
                matches!(
                    e.content,
                    Content::Stroke {
                        tool: Tool::Line | Tool::Arrow | Tool::Rectangle | Tool::Diamond,
                        ..
                    }
                )
            })
            .map(|e| e.appearance.rounded)
    }
    pub fn selected_linear_style(&self) -> Option<&crate::model::Appearance> {
        self.selection
            .elements
            .iter()
            .rev()
            .find(|e| {
                matches!(
                    e.content,
                    Content::Stroke {
                        tool: Tool::Line | Tool::Arrow,
                        ..
                    }
                )
            })
            .map(|e| &e.appearance)
    }
}
