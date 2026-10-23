use super::*;

pub(super) struct LaserTrail {
    pub samples: Vec<(Point, f64)>,
}
impl Editor {
    pub fn modifiers(&mut self, shift: bool, alt: bool) {
        self.constrain = shift;
        self.centered = alt;
        self.extend_selection(shift);
    }
    pub(super) fn recognize_draft(&self, draft: &mut Draft) {
        let Content::Stroke {
            tool: Tool::AutoShape,
            points,
            ..
        } = &draft.element.content
        else {
            return;
        };
        let (tool, points) = crate::geometry::recognize(points, self.viewport(&draft.display).zoom);
        let element = Arc::make_mut(&mut draft.element);
        element.width = self.style.width(tool);
        element.content = Content::Stroke {
            tool,
            points,
            ink: (tool == Tool::Pen).then(|| InkOptions::new(self.style.pen_pressure, None)),
        };
    }
    pub(super) fn finalize_recognized_draft(&self, draft: &mut Draft) {
        if !matches!(
            draft.element.content,
            Content::Stroke {
                tool: Tool::AutoShape,
                ..
            }
        ) {
            return;
        }
        self.recognize_draft(draft);
        let Content::Stroke {
            tool: Tool::Line,
            points,
            ..
        } = &draft.element.content
        else {
            return;
        };
        let targets = [points.first(), points.last()].map(|point| {
            point
                .and_then(|p| self.binding_at(&draft.display, p.point))
                .map(|(binding, _)| binding.target)
        });
        if targets[0] == targets[1] {
            return;
        }
        let element = Arc::make_mut(&mut draft.element);
        if let Content::Stroke { tool, .. } = &mut element.content {
            *tool = Tool::Arrow;
        }
        element.appearance.start_head = None;
        element.appearance.end_head = self.style.shape.end_head;
    }
    pub(super) fn recognized_preview(&self, draft: &Draft) -> Option<Arc<Element>> {
        let Content::Stroke {
            tool: Tool::AutoShape,
            points,
            ..
        } = &draft.element.content
        else {
            return None;
        };
        if points.len() < 3 {
            return None;
        }
        let mut recognized = draft.clone();
        self.recognize_draft(&mut recognized);
        if let Content::Stroke { tool, points, .. } = &recognized.element.content
            && (*tool == Tool::Pen
                || (*tool == Tool::Line && !crate::geometry::path_is_loop(points)))
        {
            return None;
        }
        let element = Arc::make_mut(&mut recognized.element);
        element.appearance.seed = 1;
        element.appearance.opacity = 0.7;
        if let Some(previous) = &draft.preview
            && **previous == *element
        {
            return Some(previous.clone());
        }
        Some(recognized.element)
    }
    pub fn pan_modifier(&mut self, active: bool) {
        if active && self.pan_tool.is_none() && !self.has_drafts() && self.text.is_none() {
            self.pan_tool = Some(self.tool);
            self.tool = Tool::Hand;
        } else if !active && let Some(tool) = self.pan_tool.take() {
            self.finish_hand(true);
            self.tool = tool;
        }
    }
    pub fn viewport(&self, display: &str) -> Viewport {
        self.viewports.get(display).copied().unwrap_or_default()
    }
    pub fn pan(&mut self, display: &str, delta: Point) {
        if !delta.finite() {
            return;
        }
        let viewport = self.viewports.entry(display.into()).or_default();
        let offset = Point::new(viewport.offset.x + delta.x, viewport.offset.y + delta.y);
        if offset.finite() {
            viewport.offset = offset;
        }
    }
    pub fn zoom(&mut self, display: &str, at: Point, factor: f32) {
        if self.has_drafts() || self.text.is_some() {
            return;
        }
        let viewport = self.viewports.entry(display.into()).or_default();
        viewport.zoom_at(at, viewport.zoom * factor);
    }
    pub fn reset_viewport(&mut self, display: &str) {
        if self.has_drafts() || self.text.is_some() {
            return;
        }
        self.viewports.remove(display);
    }
    pub(super) fn finish_hand(&mut self, commit: bool) {
        if let Some((display, _, _, before)) = self.hand.take()
            && !commit
        {
            self.viewports.insert(display, before);
        }
    }
    pub(super) fn hand_pointer(&mut self, display: &str, event: PointerEvent) {
        if !event.point.finite() {
            return;
        }
        if event.phase == Phase::Start {
            if self.hand.is_none() {
                self.hand = Some((
                    display.into(),
                    event.id,
                    event.point,
                    self.viewport(display),
                ));
            }
        } else if let Some((key, id, start, before)) = &self.hand {
            if key != display || *id != event.id {
                return;
            }
            if event.phase == Phase::Cancel {
                self.finish_hand(false);
                return;
            }
            let mut viewport = *before;
            viewport.offset = Point::new(
                before.offset.x + event.point.x - start.x,
                before.offset.y + event.point.y - start.y,
            );
            if viewport.offset.finite() {
                self.viewports.insert(display.into(), viewport);
            }
            if event.phase == Phase::End {
                self.finish_hand(true);
            }
        }
    }
    pub(super) fn laser_pointer(
        &mut self,
        display: &str,
        id: u64,
        phase: Phase,
        at: Point,
        now: f64,
    ) {
        let key = (display.into(), id);
        if phase == Phase::Cancel {
            self.laser.remove(&key);
            return;
        }
        if phase == Phase::Start {
            // Finish a previous trail from this pointer without putting it in history.
            if let Some(trail) = self.laser.remove(&key) {
                self.next_draft_id += 1;
                self.laser.insert(
                    (display.into(), self.next_draft_id + u32::MAX as u64),
                    trail,
                );
            }
            self.laser.insert(
                key.clone(),
                LaserTrail {
                    samples: Vec::new(),
                },
            );
        }
        if let Some(trail) = self.laser.get_mut(&key)
            && trail.samples.last().is_none_or(|(p, _)| *p != at)
            && trail.samples.len() < 100_000
        {
            trail.samples.push((at, now));
        }
    }
    pub(super) fn has_laser(&self, now: f64) -> bool {
        self.laser
            .values()
            .any(|t| t.samples.last().is_some_and(|(_, time)| now - time < 1.))
    }
    pub fn laser_outlines(&self, display: &str, now: f64) -> Vec<Vec<Point>> {
        self.laser
            .iter()
            .filter(|((key, _), _)| key == display)
            .map(|(_, trail)| {
                crate::geometry::laser_outline(&trail.samples, now, self.viewport(display).zoom)
            })
            .filter(|outline| !outline.is_empty())
            .collect()
    }
    pub fn paste_text(
        &mut self,
        display: &str,
        input: TextPaste,
        measure: impl Fn(&str) -> Point,
        now: f64,
    ) {
        if !input.at.finite()
            || input.text.len() > 100_000
            || !input.max_width.is_finite()
            || input.max_width <= 0.
        {
            return;
        }
        let text = input
            .text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', "        ");
        if text.len() > 100_000 || text.trim().is_empty() {
            return;
        }
        self.finish(true, now);
        let lines: Vec<_> = if input.plain {
            vec![text.as_str()]
        } else {
            text.split('\n').collect()
        };
        let font_size = self.style.size(Tool::Text).font_size();
        let mut y = input.at.y;
        let mut elements = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                if index > 0 && !lines[index - 1].trim().is_empty() {
                    y += font_size * self.style.shape.text_font.line_height() + 10.;
                }
                continue;
            }
            let text = if measure(line).x > input.max_width.min(800.) {
                crate::geometry::wrap_text(line, input.max_width.min(800.), |s| measure(s).x)
                    .join("\n")
            } else {
                line.to_owned()
            };
            let bounds = measure(&text);
            let mut appearance = self.style.shape.appearance();
            appearance.frame = self
                .engine
                .boards
                .get(display)
                .and_then(|board| {
                    board.elements.iter().rev().find(|e| {
                        if !matches!(
                            e.content,
                            Content::Stroke {
                                tool: Tool::Frame,
                                ..
                            }
                        ) {
                            return false;
                        }
                        let (min, max) = Engine::element_bounds(e);
                        input.at.x >= min.x && input.at.x <= max.x && y >= min.y && y <= max.y
                    })
                })
                .map(|e| e.appearance.id);
            let element = Element {
                content: Content::Text {
                    at: Point::new(input.at.x - bounds.x / 2., y - bounds.y / 2.),
                    text,
                    font_size,
                    bounds,
                },
                color: self.style.color,
                width: 1.,
                fade: self.style.fade,
                created: now,
                appearance,
            };
            if !element.valid() {
                return;
            }
            y += bounds.y + 10.;
            elements.push(element);
        }
        if elements.is_empty() {
            return;
        }
        self.engine.begin(display);
        let mut selected = Vec::new();
        for mut element in elements {
            self.next_element_id += 1;
            element.appearance.id = self.next_element_id;
            let element = Arc::new(element);
            self.engine
                .boards
                .entry(display.into())
                .or_default()
                .elements
                .push(element.clone());
            selected.push(element);
        }
        self.engine.commit();
        self.tool = Tool::Select;
        self.selection_display(display);
        self.selection.elements = selected;
    }
    pub fn prepare_image(&mut self, png: Vec<u8>, bounds: Point) {
        self.prepare_image_source(png, bounds, None);
    }
    pub fn prepare_image_source(&mut self, png: Vec<u8>, bounds: Point, svg: Option<Arc<String>>) {
        self.pending_image = Some((png, bounds, svg));
    }
    pub fn insert_image(
        &mut self,
        display: &str,
        at: Point,
        png: Vec<u8>,
        bounds: Point,
        svg: Option<Arc<String>>,
        now: f64,
    ) {
        self.finish(true, now);
        let element = Element {
            content: Content::Image {
                at,
                png: Arc::new(png),
                svg,
                bounds,
            },
            color: [0, 0, 0],
            width: 1.,
            fade: Fade::Off,
            created: now,
            appearance: Default::default(),
        };
        if !element.valid() {
            return;
        }
        self.add_element(display, element);
        self.tool = Tool::Select;
        self.selection_display(display);
        self.select_all();
        // Select only the inserted image.
        if let Some(element) = self.engine.boards[display].elements.last() {
            self.selection.elements = vec![element.clone()];
        }
    }
}

impl Editor {
    #[allow(
        clippy::unwrap_used,
        reason = "Earlier guards establish that the drawing state and point collections are present."
    )]
    pub(super) fn bucket_pointer(
        &mut self,
        display: &str,
        id: u64,
        phase: Phase,
        at: Point,
        now: f64,
    ) {
        if phase == Phase::Start {
            if self.pending_fill.is_some() {
                self.pending_fill = None;
            } else {
                self.pending_fill = Some((display.into(), id, at));
            }
            return;
        }
        let Some((key, pointer, start)) = &self.pending_fill else {
            return;
        };
        if key != display || *pointer != id {
            return;
        }
        if phase == Phase::Cancel || start.distance(at) > 5. / self.viewport(display).zoom {
            self.pending_fill = None;
            return;
        }
        if phase != Phase::End {
            return;
        }
        let (_, _, at) = self.pending_fill.take().unwrap();
        // Recolor paint directly instead of stacking another polygon over it.
        if let Some(picked) = self.engine.pick(display, at, 0.)
            && picked.appearance.fill_only
        {
            self.engine.begin(display);
            if let Some(board) = self.engine.boards.get_mut(display)
                && let Some(element) = board.elements.iter_mut().find(|e| Arc::ptr_eq(e, &picked))
            {
                Arc::make_mut(element).appearance.fill = Some(self.style.color);
            }
            self.engine.commit();
            return;
        }
        let mut segments = Vec::new();
        if let Some(board) = self.engine.boards.get(display) {
            for element in &board.elements {
                if element.appearance.fill_only {
                    continue;
                }
                let Content::Stroke { tool, points, .. } = &element.content else {
                    continue;
                };
                if matches!(tool, Tool::Frame) {
                    continue;
                }
                for path in crate::geometry::paths(*tool, points, element.width) {
                    let path: Vec<_> = path
                        .iter()
                        .map(|p| p.rotate(element.center(), element.appearance.angle))
                        .collect();
                    segments.extend(path.windows(2).map(|pair| (pair[0], pair[1])));
                }
            }
        }
        let Some(polygon) = crate::geometry::bucket_polygon(segments, at) else {
            return;
        };
        self.add_element(
            display,
            Element {
                content: Content::Stroke {
                    tool: Tool::Line,
                    points: polygon.into_iter().map(|p| Sample::new(p, None)).collect(),
                    ink: None,
                },
                color: self.style.color,
                width: 1.,
                fade: Fade::Off,
                created: now,
                appearance: crate::model::Appearance {
                    fill: Some(self.style.color),
                    fill_only: true,
                    ..Default::default()
                },
            },
        );
    }
}

impl Editor {
    pub fn edit_text_at(&mut self, display: &str, at: Point) -> bool {
        if self.text.is_some() {
            return false;
        }
        let Some(picked) = self.engine.pick(display, at, 0.) else {
            return false;
        };
        let Content::Text {
            at,
            text,
            font_size,
            bounds,
        } = &picked.content
        else {
            return false;
        };
        self.next_draft_id += 1;
        self.text = Some(TextEdit {
            id: self.next_draft_id,
            display: display.into(),
            at: *at,
            text: text.clone(),
            bounds: *bounds,
            font_size: *font_size,
            font: picked.appearance.text_font,
            note: picked.appearance.note,
            original: Some(picked.clone()),
        });
        true
    }
    pub(super) fn commit_text(&mut self, text: TextEdit, now: f64) {
        let content = Content::Text {
            at: text.at,
            text: text.text,
            font_size: text.font_size,
            bounds: text.bounds,
        };
        if let Some(original) = text.original {
            let mut element = original.as_ref().clone();
            element.content = content;
            if !element.valid() {
                return;
            }
            self.engine.begin(&text.display);
            if let Some(board) = self.engine.boards.get_mut(&text.display)
                && let Some(old) = board
                    .elements
                    .iter_mut()
                    .find(|e| Arc::ptr_eq(e, &original))
            {
                *old = Arc::new(element);
            }
            self.update_bindings(&text.display);
            self.engine.commit();
        } else {
            self.add_element(
                &text.display,
                Element {
                    content,
                    color: self.style.color,
                    width: 1.,
                    fade: self.style.fade,
                    created: now,
                    appearance: crate::model::Appearance {
                        text_font: text.font,
                        note: text.note,
                        fill: text.note.then_some([255, 223, 107]),
                        ..Default::default()
                    },
                },
            );
        }
    }
    pub fn update_text_layout(&mut self, text: String, bounds: Point, font_size: f32) {
        self.update_text(text, bounds);
        if let Some(edit) = &mut self.text {
            edit.font_size = font_size;
        }
    }
}
