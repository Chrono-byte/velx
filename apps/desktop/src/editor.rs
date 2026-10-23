use crate::{
    engine::{Board, Engine},
    model::{Content, Element, Fade, InkOptions, Point, Sample, Settings, Size, Tool, Viewport},
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
    time::Duration,
};

mod document;
mod linear;
mod selection;
mod tools;
use linear::LinearInput;
use selection::Selection;
use tools::LaserTrail;

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Start,
    Move,
    End,
    Cancel,
}

pub struct PointerEvent {
    pub id: u64,
    pub phase: Phase,
    pub point: Point,
    pub force: Option<f32>,
}

#[derive(Clone)]
pub struct InkStyle {
    pub color: [u8; 3],
    pub sizes: [Size; 9],
    pub fade: Fade,
    pub pen_pressure: bool,
    pub shape: crate::model::ShapeStyle,
}
impl From<&Settings> for InkStyle {
    fn from(settings: &Settings) -> Self {
        Self {
            color: settings.color,
            sizes: settings.sizes,
            fade: settings.fade,
            pen_pressure: settings.pen_pressure,
            shape: settings.shape.clone(),
        }
    }
}
impl InkStyle {
    pub fn size(&self, tool: Tool) -> Size {
        self.sizes[tool.index()]
    }
    pub fn width(&self, tool: Tool) -> f32 {
        let index = self.size(tool).index();
        if tool == Tool::Pen || tool == Tool::AutoShape {
            [0.7, 1.4, 2.8, 5.6, 11.2][index]
        } else if tool == Tool::Frame {
            2.
        } else if tool.is_shape() {
            [0.5, 1., 2., 4., 8.][index]
        } else {
            self.size(tool).shape_width()
        }
    }
}

#[derive(Clone, Copy)]
pub enum Edit {
    Tool(Tool),
    Color([u8; 3]),
    LastColor,
    Size(Size),
    SizeDelta(i32),
    Fade(Fade),
    /// Constructed by editor unit tests only.
    #[cfg_attr(not(test), allow(dead_code))]
    Pressure(bool),
    Undo,
    Redo,
    Clear,
    SelectAll,
    DeleteSelected,
    DuplicateSelected,
    Nudge(Point),
    FinishPath,
    LockTool(bool),
    Fill(Option<[u8; 3]>),
    FillStyle(crate::model::FillStyle),
    Roughness(f32),
    Opacity(f32),
    StartHead(Option<crate::model::Arrowhead>),
    EndHead(Option<crate::model::Arrowhead>),
    Rounded(bool),
    StrokeStyle(crate::model::StrokeStyle),
}

#[derive(Clone)]
pub struct Draft {
    pub id: u64,
    pub display: String,
    pub element: Arc<Element>,
    pub preview: Option<Arc<Element>>,
    last: Point,
    origin: Point,
}
pub struct TextPaste {
    pub at: Point,
    pub text: String,
    pub plain: bool,
    pub max_width: f32,
}
pub struct TextEdit {
    pub font: crate::model::TextFont,
    pub note: bool,
    pub font_size: f32,
    pub original: Option<Arc<Element>>,
    pub id: u64,
    pub bounds: Point,
    pub display: String,
    pub at: Point,
    pub text: String,
}

pub struct Editor {
    next_draft_id: u64,
    next_element_id: u64,
    engine: Engine,
    style: InkStyle,
    tool: Tool,
    last_color: [u8; 3],
    drafts: HashMap<(String, u64), Draft>,
    text: Option<TextEdit>,
    selection: Selection,
    viewports: HashMap<String, Viewport>,
    constrain: bool,
    centered: bool,
    pan_tool: Option<Tool>,
    hand: Option<(String, u64, Point, Viewport)>,
    linear: Option<LinearInput>,
    pending_fill: Option<(String, u64, Point)>,
    pending_image: Option<(Vec<u8>, Point, Option<Arc<String>>)>,
    laser: HashMap<(String, u64), LaserTrail>,
}
impl Editor {
    pub fn new(style: InkStyle, boards: BTreeMap<String, Board>) -> Self {
        let mut engine = Engine::default();
        engine.boards = boards;
        for board in engine.boards.values_mut() {
            board.elements.retain(|e| e.valid() && e.fade == Fade::Off);
        }
        let mut next_element_id = engine
            .boards
            .values()
            .flat_map(|b| &b.elements)
            .map(|e| e.appearance.id)
            .max()
            .unwrap_or(0);
        for board in engine.boards.values_mut() {
            for element in &mut board.elements {
                if element.appearance.id == 0 {
                    next_element_id += 1;
                    Arc::make_mut(element).appearance.id = next_element_id;
                }
            }
        }
        Self {
            next_draft_id: 0,
            next_element_id,
            engine,
            style,
            tool: Tool::Cursor,
            last_color: [0, 0, 255],
            drafts: HashMap::new(),
            text: None,
            selection: Selection::default(),
            viewports: HashMap::new(),
            constrain: false,
            centered: false,
            pan_tool: None,
            hand: None,
            linear: None,
            pending_fill: None,
            pending_image: None,
            laser: HashMap::new(),
        }
    }
    pub fn style(&self) -> &InkStyle {
        &self.style
    }
    pub fn tool(&self) -> Tool {
        self.tool
    }
    pub fn boards(&self) -> &BTreeMap<String, Board> {
        &self.engine.boards
    }
    pub fn drafts(&self) -> impl Iterator<Item = &Draft> {
        self.drafts.values()
    }
    pub fn has_drafts(&self) -> bool {
        !self.drafts.is_empty() || self.selection.dragging() || self.hand.is_some()
    }
    pub fn text(&self) -> Option<&TextEdit> {
        self.text.as_ref()
    }
    pub fn update_text(&mut self, text: String, bounds: Point) {
        if let Some(edit) = &mut self.text {
            edit.text = text;
            edit.bounds = bounds;
        }
    }
    pub fn prune(&mut self, now: f64) {
        self.laser.retain(|_, trail| {
            trail
                .samples
                .last()
                .is_some_and(|(_, time)| now - time < 1.)
        });
        // A transform uses a fixed board snapshot until release or cancellation.
        if !self.selection.dragging() {
            self.engine.prune(now);
            self.prune_selection();
        }
    }
    pub fn persisted_boards(&self) -> BTreeMap<String, Board> {
        self.engine
            .committed_boards()
            .into_iter()
            .map(|(key, board)| {
                (
                    key,
                    Board {
                        elements: board
                            .elements
                            .iter()
                            .filter(|e| e.fade == Fade::Off)
                            .cloned()
                            .collect(),
                    },
                )
            })
            .collect()
    }
    pub fn edit(&mut self, edit: Edit, now: f64) {
        match edit {
            Edit::Tool(tool) => {
                self.pan_tool = None;
                self.finish(true, now);
                self.tool = tool;
                if tool != Tool::Select {
                    self.selection = Selection::default();
                }
            }
            Edit::Color(color) => self.choose_color(color),
            Edit::LastColor => self.choose_color(self.last_color),
            Edit::Size(size) => self.style.sizes[self.tool.index()] = size,
            Edit::SizeDelta(delta) => self.size_delta(delta),
            Edit::Fade(fade) => self.style.fade = fade,
            Edit::Pressure(pressure) => self.style.pen_pressure = pressure,
            Edit::Undo => {
                self.finish(true, now);
                self.engine.undo();
                self.selection = Selection::default();
            }
            Edit::Redo => {
                self.finish(true, now);
                self.engine.redo();
                self.selection = Selection::default();
            }
            Edit::Clear => {
                self.finish(true, now);
                self.engine.clear_all();
                self.selection = Selection::default();
            }
            Edit::SelectAll => self.select_all(),
            Edit::DeleteSelected => self.delete_selected(),
            Edit::DuplicateSelected => self.duplicate_selected(),
            Edit::Nudge(delta) => self.nudge_selected(delta),
            Edit::FinishPath => self.finish_linear(now),
            Edit::LockTool(locked) => self.style.shape.locked = locked,
            Edit::StartHead(head) => {
                self.style.shape.start_head = head;
                self.restyle_selected(|e| {
                    if matches!(
                        e.content,
                        Content::Stroke {
                            tool: Tool::Arrow,
                            ..
                        }
                    ) {
                        e.appearance.start_head = head;
                    }
                });
            }
            Edit::EndHead(head) => {
                self.style.shape.end_head = head;
                self.restyle_selected(|e| {
                    if matches!(
                        e.content,
                        Content::Stroke {
                            tool: Tool::Arrow,
                            ..
                        }
                    ) {
                        e.appearance.end_head = head;
                    }
                });
            }
            Edit::StrokeStyle(style) => {
                self.style.shape.stroke_style = style;
                self.restyle_selected(|e| {
                    if matches!(
                        e.content,
                        Content::Stroke {
                            tool: Tool::Line
                                | Tool::Arrow
                                | Tool::Rectangle
                                | Tool::Diamond
                                | Tool::Ellipse,
                            ..
                        }
                    ) {
                        e.appearance.stroke_style = style;
                    }
                });
            }
            Edit::Rounded(rounded) => {
                self.style.shape.rounded = rounded;
                self.restyle_selected(|e| {
                    if matches!(
                        e.content,
                        Content::Stroke {
                            tool: Tool::Line | Tool::Arrow | Tool::Rectangle | Tool::Diamond,
                            ..
                        }
                    ) {
                        e.appearance.rounded = rounded;
                    }
                });
            }
            Edit::Fill(fill) => {
                self.style.shape.fill = fill;
                self.restyle_selected(|e| e.appearance.fill = fill);
            }
            Edit::FillStyle(style) => {
                self.style.shape.fill_style = style;
                self.restyle_selected(|e| e.appearance.fill_style = style);
            }
            Edit::Roughness(value) if value.is_finite() && (0. ..=2.).contains(&value) => {
                self.style.shape.roughness = value;
                self.restyle_selected(|e| e.appearance.roughness = value);
            }
            Edit::Opacity(value) if value.is_finite() && (0. ..=1.).contains(&value) => {
                self.style.shape.opacity = value;
                self.restyle_selected(|e| e.appearance.opacity = value);
            }
            Edit::Roughness(_) | Edit::Opacity(_) => {}
        }
    }
    pub fn finish(&mut self, commit: bool, now: f64) {
        if commit {
            self.finish_linear(now);
        } else {
            self.linear = None;
        }
        self.pending_fill = None;
        self.finish_selection(commit);
        self.finish_hand(commit);
        let drafts: Vec<_> = self.drafts.drain().map(|(_, d)| d).collect();
        if commit {
            for mut d in drafts {
                if let Content::Stroke { tool, .. } = d.element.content
                    && tool != Tool::Eraser
                {
                    Arc::make_mut(&mut d.element).created = now;
                    self.finalize_recognized_draft(&mut d);
                    self.add_element(&d.display, Arc::unwrap_or_clone(d.element));
                }
            }
            self.engine.commit();
        } else {
            self.engine.cancel();
        }
        if let Some(text) = self.text.take()
            && commit
            && (text.note || !text.text.trim().is_empty())
        {
            self.commit_text(text, now);
        }
    }

    fn choose_color(&mut self, color: [u8; 3]) {
        if self.style.color != color {
            self.last_color = self.style.color;
            self.style.color = color;
        }
        self.restyle_selected(|e| e.color = color);
    }
    fn size_delta(&mut self, delta: i32) {
        let i = self
            .style
            .size(self.tool)
            .index()
            .saturating_add_signed(isize::try_from(delta).unwrap_or(0))
            .min(Size::ALL.len() - 1);
        self.style.sizes[self.tool.index()] = Size::ALL[i];
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Nanosecond text IDs intentionally truncate fractional nanoseconds and saturate invalid or out-of-range timestamps."
    )]
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Keep the drawing interaction state transitions together. Keep the drawing interaction sequence together in execution order."
    )]
    pub fn pointer(&mut self, display: &str, mut event: PointerEvent, now: f64) {
        if self.tool == Tool::Hand {
            self.hand_pointer(display, event);
            return;
        }
        event.point = self.viewport(display).scene(event.point);
        let PointerEvent {
            id,
            phase,
            point,
            force,
        } = event;
        if self.tool == Tool::Cursor || !point.finite() || self.text.is_some() {
            return;
        }
        if matches!(self.tool, Tool::Text | Tool::StickyNote) {
            if phase == Phase::Start {
                if self.edit_text_at(display, point) {
                    return;
                }
                self.next_draft_id += 1;
                self.text = Some(TextEdit {
                    font: self.style.shape.text_font,
                    note: self.tool == Tool::StickyNote,
                    font_size: if self.tool == Tool::StickyNote {
                        28.
                    } else {
                        self.style.size(Tool::Text).font_size()
                    },
                    original: None,
                    id: self.next_draft_id,
                    bounds: if self.tool == Tool::StickyNote {
                        Point::new(250., 250.)
                    } else {
                        Point::default()
                    },
                    display: display.to_owned(),
                    at: point,
                    text: String::new(),
                });
            }
            return;
        }
        if self.tool.is_selection() {
            self.selection_pointer(display, id, phase, point);
            return;
        }
        if self.tool == Tool::Laser {
            self.laser_pointer(display, id, phase, point, now);
            return;
        }
        if self.tool == Tool::BucketFill {
            self.bucket_pointer(display, id, phase, point, now);
            return;
        }
        if self.tool == Tool::Image {
            if phase == Phase::Start
                && let Some((png, bounds, svg)) = self.pending_image.take()
            {
                self.insert_image(display, point, png, bounds, svg, now);
            }
            return;
        }
        if matches!(self.tool, Tool::Line | Tool::Arrow) {
            self.linear_pointer(display, id, phase, point, now);
            return;
        }
        let key = (display.to_owned(), id);
        match phase {
            Phase::Start => {
                if self.tool == Tool::Eraser && !self.drafts.is_empty() {
                    return;
                }
                if self.tool == Tool::Eraser {
                    self.engine.begin(display);
                    self.engine
                        .erase(display, point, point, self.style.width(self.tool) * 2.0);
                }
                let draft_width = if self.tool == Tool::AutoShape {
                    let zoom = self.viewport(display).zoom;
                    (self.style.width(Tool::Line) * 0.65 * zoom).clamp(1.25, 4.) / zoom
                } else {
                    self.style.width(self.tool)
                };
                self.next_draft_id += 1;
                self.drafts.insert(
                    key,
                    Draft {
                        id: self.next_draft_id,
                        preview: None,
                        display: display.to_owned(),
                        element: Arc::new(Element {
                            content: Content::Stroke {
                                ink: (self.tool == Tool::Pen)
                                    .then(|| InkOptions::new(self.style.pen_pressure, force)),
                                tool: self.tool,
                                points: vec![Sample::new(point, force)],
                            },
                            color: if self.tool == Tool::Frame {
                                [187, 187, 187]
                            } else {
                                self.style.color
                            },
                            width: draft_width,
                            fade: self.style.fade,
                            created: now,
                            appearance: if (self.tool.is_shape() && self.tool != Tool::Frame)
                                || self.tool == Tool::AutoShape
                            {
                                let mut appearance = self.style.shape.appearance();
                                appearance.seed =
                                    self.next_draft_id.wrapping_mul(2654435761) % 2147483647 + 1;
                                appearance
                            } else {
                                Default::default()
                            },
                        }),
                        last: point,
                        origin: point,
                    },
                );
            }
            Phase::Move | Phase::End => {
                if let Some(draft) = self.drafts.get_mut(&key) {
                    if let Content::Stroke { tool, points, .. } = &draft.element.content {
                        if *tool == Tool::Eraser {
                            self.engine.erase(
                                display,
                                draft.last,
                                point,
                                draft.element.width * 2.0,
                            );
                        } else if points.len() < 100_000
                            && if *tool == Tool::Pen {
                                draft.last != point || phase == Phase::End
                            } else {
                                draft.last.distance(point) > 0.1
                            }
                        {
                            let shape = tool.is_shape();
                            let mut point = point;
                            let mut start = draft.origin;
                            if shape {
                                let mut dx = point.x - start.x;
                                let mut dy = point.y - start.y;
                                if self.constrain {
                                    if matches!(tool, Tool::Line | Tool::Arrow) {
                                        let length = dx.hypot(dy);
                                        let step = std::f32::consts::PI / 12.;
                                        let angle = (dy.atan2(dx) / step).round() * step;
                                        dx = length * angle.cos();
                                        dy = length * angle.sin();
                                    } else {
                                        let side = dx.abs().max(dy.abs());
                                        dx = side.copysign(dx);
                                        dy = side.copysign(dy);
                                    }
                                }
                                point = Point::new(start.x + dx, start.y + dy);
                                if self.centered {
                                    start = Point::new(start.x - dx, start.y - dy);
                                }
                            }
                            let mut sample = Sample::new(point, force);
                            // Excalidraw retains the release point, including a tiny
                            // offset for a tap or a stroke ending at its origin.
                            if phase == Phase::End && *tool == Tool::Pen && point == points[0].point
                            {
                                sample.point.x += 0.0001;
                                sample.point.y += 0.0001;
                            }
                            if let Content::Stroke { points, .. } =
                                &mut Arc::make_mut(&mut draft.element).content
                            {
                                if shape {
                                    points[0].point = start;
                                }
                                if shape && points.len() > 1 {
                                    points.truncate(1);
                                }
                                points.push(sample);
                            }
                        }
                    }
                    draft.last = point;
                }
                if phase == Phase::Move {
                    let preview = self
                        .drafts
                        .get(&key)
                        .and_then(|draft| self.recognized_preview(draft));
                    if let Some(draft) = self.drafts.get_mut(&key) {
                        draft.preview = preview;
                    }
                }
                if phase == Phase::End
                    && let Some(mut draft) = self.drafts.remove(&key)
                {
                    if self.tool == Tool::Eraser {
                        self.engine.commit();
                    } else {
                        Arc::make_mut(&mut draft.element).created = now;
                        self.finalize_recognized_draft(&mut draft);
                        self.add_element(display, Arc::unwrap_or_clone(draft.element));
                    }
                }
            }
            Phase::Cancel => {
                self.drafts.remove(&key);
                if self.tool == Tool::Eraser {
                    self.engine.cancel();
                }
            }
        }
    }
    pub fn repaint_delay(&self, now: f64) -> Option<Duration> {
        if self.has_laser(now) {
            return Some(Duration::from_millis(16));
        }
        self.engine
            .boards
            .values()
            .flat_map(|b| &b.elements)
            .filter_map(|e| {
                let (hold, duration) = e.fade.timing()?;
                let elapsed = now - e.created;
                if elapsed >= hold + duration {
                    return None;
                }
                Some(if elapsed < hold {
                    Duration::from_secs_f64(hold - elapsed)
                } else {
                    Duration::from_millis(16)
                })
            })
            .min()
    }
}

#[cfg(test)]
mod tests;
