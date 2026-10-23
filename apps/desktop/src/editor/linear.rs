use super::*;

pub(super) struct LinearInput {
    display: String,
    pointer: u64,
    multi: bool,
}
impl Editor {
    pub(super) fn finish_linear(&mut self, now: f64) {
        let Some(input) = self.linear.take() else {
            return;
        };
        let Some(mut draft) = self.drafts.remove(&(input.display.clone(), input.pointer)) else {
            return;
        };
        let element = Arc::make_mut(&mut draft.element);
        if let Content::Stroke { points, .. } = &mut element.content {
            points.dedup_by(|a, b| a.point == b.point);
            if points.len() < 2 {
                return;
            }
        }
        element.created = now;
        self.add_element(&input.display, Arc::unwrap_or_clone(draft.element));
    }
    #[allow(
        clippy::unwrap_used,
        reason = "Earlier guards establish that the drawing state and point collections are present."
    )]
    pub(super) fn linear_pointer(
        &mut self,
        display: &str,
        id: u64,
        phase: Phase,
        at: Point,
        now: f64,
    ) {
        if let Some(input) = &self.linear
            && (input.display != display || input.pointer != id)
        {
            return;
        }
        if phase == Phase::Cancel {
            self.linear = None;
            self.drafts.remove(&(display.into(), id));
            return;
        }
        let key = (display.into(), id);
        if self.linear.is_none() {
            if phase != Phase::Start {
                return;
            }
            self.next_draft_id += 1;
            self.drafts.insert(
                key.clone(),
                Draft {
                    id: self.next_draft_id,
                    preview: None,
                    display: display.into(),
                    origin: at,
                    last: at,
                    element: Arc::new(Element {
                        content: Content::Stroke {
                            tool: self.tool,
                            points: vec![Sample::new(at, None), Sample::new(at, None)],
                            ink: None,
                        },
                        color: self.style.color,
                        width: self.style.width(self.tool),
                        fade: self.style.fade,
                        created: now,
                        appearance: {
                            let mut appearance = self.style.shape.appearance();
                            appearance.seed =
                                self.next_draft_id.wrapping_mul(2654435761) % 2147483647 + 1;
                            appearance
                        },
                    }),
                },
            );
            self.linear = Some(LinearInput {
                display: display.into(),
                pointer: id,
                multi: false,
            });
            return;
        }
        let tolerance = 3. / self.viewport(display).zoom;
        let input = self.linear.as_mut().unwrap();
        if let Some(draft) = self.drafts.get_mut(&key) {
            let element = Arc::make_mut(&mut draft.element);
            let Content::Stroke { points, .. } = &mut element.content else {
                return;
            };
            let start = points[points.len() - 2].point;
            let end = if self.constrain {
                let step = std::f32::consts::PI / 12.;
                let angle = (((at.y - start.y).atan2(at.x - start.x)) / step).round() * step;
                let length = start.distance(at);
                Point::new(
                    start.x + length * angle.cos(),
                    start.y + length * angle.sin(),
                )
            } else {
                at
            };
            points.last_mut().unwrap().point = end;
            if phase == Phase::End {
                if !input.multi && draft.origin.distance(at) > tolerance {
                    self.finish_linear(now);
                } else if !input.multi {
                    input.multi = true;
                } else if points.len() < 100_000 {
                    points.push(Sample::new(end, None));
                }
            }
        }
    }
}
