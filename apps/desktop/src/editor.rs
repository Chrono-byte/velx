use crate::{
    engine::{Board, Engine},
    model::{
        Content, Element, Fade, InkOptions, Point, Sample, Settings, Size, Tool,
    },
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
    time::Duration,
};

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
}
impl From<&Settings> for InkStyle {
    fn from(settings: &Settings) -> Self {
        Self {
            color: settings.color,
            sizes: settings.sizes,
            fade: settings.fade,
            pen_pressure: settings.pen_pressure,
        }
    }
}
impl InkStyle {
    pub fn size(&self, tool: Tool) -> Size {
        self.sizes[tool.index()]
    }
    pub fn width(&self, tool: Tool) -> f32 {
        self.size(tool).shape_width()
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
}

#[derive(Clone)]
pub struct Draft {
    pub id: u64,
    pub display: String,
    pub element: Arc<Element>,
    last: Point,
}
pub struct TextEdit {
    pub id: u64,
    pub bounds: Point,
    pub display: String,
    pub at: Point,
    pub text: String,
}

pub struct Editor {
    next_draft_id: u64,
    engine: Engine,
    style: InkStyle,
    tool: Tool,
    last_color: [u8; 3],
    drafts: HashMap<(String, u64), Draft>,
    text: Option<TextEdit>,
}
impl Editor {
    pub fn new(style: InkStyle, boards: BTreeMap<String, Board>) -> Self {
        let mut engine = Engine::default();
        engine.boards = boards;
        for board in engine.boards.values_mut() {
            board.elements.retain(|e| e.valid() && e.fade == Fade::Off);
        }
        Self {
            next_draft_id: 0,
            engine,
            style,
            tool: Tool::Cursor,
            last_color: [0, 0, 255],
            drafts: HashMap::new(),
            text: None,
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
        !self.drafts.is_empty()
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
        self.engine.prune(now);
    }
    pub fn persisted_boards(&self) -> BTreeMap<String, Board> {
        self.engine
            .boards
            .iter()
            .map(|(key, board)| {
                (
                    key.clone(),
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
                self.finish(true, now);
                self.tool = tool;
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
            }
            Edit::Redo => {
                self.finish(true, now);
                self.engine.redo();
            }
            Edit::Clear => {
                self.finish(true, now);
                self.engine.clear_all();
            }
        }
    }
    pub fn finish(&mut self, commit: bool, now: f64) {
        let drafts: Vec<_> = self.drafts.drain().map(|(_, d)| d).collect();
        if commit {
            for mut d in drafts {
                if let Content::Stroke {
                    tool,
                    ..
                } = d.element.content
                    && tool != Tool::Eraser
                {
                    Arc::make_mut(&mut d.element).created = now;
                    self.engine
                        .add(&d.display, Arc::unwrap_or_clone(d.element));
                }
            }
            self.engine.commit();
        } else {
            self.engine.cancel();
        }
        if let Some(text) = self.text.take()
            && commit
            && !text.text.trim().is_empty()
        {
            let font_size = self.style.size(Tool::Text).font_size();
            let element = Element {
                content: Content::Text {
                    at: text.at,
                    text: text.text,
                    font_size,
                    bounds: text.bounds,
                },
                color: self.style.color,
                width: 1.0,
                fade: self.style.fade,
                created: now,
            };
            self.engine.add(&text.display, element);
        }
    }
    fn choose_color(&mut self, color: [u8; 3]) {
        if self.style.color != color {
            self.last_color = self.style.color;
            self.style.color = color;
        }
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
    pub fn pointer(&mut self, display: &str, event: PointerEvent, now: f64) {
        let PointerEvent {
            id,
            phase,
            point,
            force,
        } = event;
        if self.tool == Tool::Cursor
            || !point.finite()
            || self.text.as_ref().is_some_and(|edit| edit.display == display)
        {
            return;
        }
        if self.tool == Tool::Text {
            if phase == Phase::Start {
                self.text = Some(TextEdit {
                    id: (now * 1_000_000_000.0) as u64,
                    bounds: Point::new(0.0, 0.0),
                    display: display.to_owned(),
                    at: point,
                    text: String::new(),
                });
            }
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
                    self.engine.erase(
                        display,
                        point,
                        point,
                        self.style.width(self.tool) * 2.0,
                    );
                }
                self.next_draft_id += 1;
                self.drafts.insert(
                    key,
                    Draft {
                        id: self.next_draft_id,
                        display: display.to_owned(),
                        element: Arc::new(Element {
                            content: Content::Stroke {
                                ink: (self.tool == Tool::Pen).then(|| {
                                    InkOptions::new(
                                        self.style.pen_pressure,
                                        force,
                                    )
                                }),
                                tool: self.tool,
                                points: vec![Sample::new(point, force)],
                            },
                            color: self.style.color,
                            width: self.style.width(self.tool),
                            fade: self.style.fade,
                            created: now,
                        }),
                        last: point,
                    },
                );
            }
            Phase::Move | Phase::End => {
                if let Some(draft) = self.drafts.get_mut(&key) {
                    if let Content::Stroke {
                        tool,
                        points,
                        ..
                    } = &draft.element.content
                    {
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
                            let mut sample = Sample::new(point, force);
                            // Excalidraw retains the release point, including a tiny
                            // offset for a tap or a stroke ending at its origin.
                            if phase == Phase::End
                                && *tool == Tool::Pen
                                && point == points[0].point
                            {
                                sample.point.x += 0.0001;
                                sample.point.y += 0.0001;
                            }
                            if let Content::Stroke {
                                points,
                                ..
                            } =
                                &mut Arc::make_mut(&mut draft.element).content
                            {
                                if shape && points.len() > 1 {
                                    points.truncate(1);
                                }
                                points.push(sample);
                            }
                        }
                    }
                    draft.last = point;
                }
                if phase == Phase::End
                    && let Some(mut draft) = self.drafts.remove(&key)
                {
                    if self.tool == Tool::Eraser {
                        self.engine.commit();
                    } else {
                        Arc::make_mut(&mut draft.element).created = now;
                        self.engine
                            .add(display, Arc::unwrap_or_clone(draft.element));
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
