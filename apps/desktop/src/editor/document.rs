use super::*;
use crate::{
    geometry::{paths, point_segment_distance, polygon_contains},
    model::Binding,
};

impl Editor {
    pub(super) fn add_element(&mut self, display: &str, mut element: Element) {
        if !element.valid() {
            return;
        }
        self.next_element_id += 1;
        element.appearance.id = self.next_element_id;
        if element.appearance.seed == 0 {
            element.appearance.seed =
                (self.next_element_id.wrapping_mul(2654435761) % 2147483647).max(1);
        }
        if let Content::Stroke {
            tool: Tool::Arrow,
            points,
            ..
        } = &mut element.content
        {
            let bind = |at| self.binding_at(display, at);
            if let Some(first) = points.first_mut()
                && let Some((binding, at)) = bind(first.point)
            {
                element.appearance.start_binding = Some(binding);
                first.point = at;
            }
            if let Some(last) = points.last_mut()
                && let Some((binding, at)) = bind(last.point)
            {
                element.appearance.end_binding = Some(binding);
                last.point = at;
            }
        }
        self.engine.begin(display);
        if matches!(
            element.content,
            Content::Stroke {
                tool: Tool::Frame,
                ..
            }
        ) {
            if let Some(board) = self.engine.boards.get_mut(display) {
                for child in &mut board.elements {
                    if !matches!(
                        child.content,
                        Content::Stroke {
                            tool: Tool::Frame,
                            ..
                        }
                    ) && child.appearance.frame.is_none()
                        && crate::geometry::frame_contains(&element, child)
                    {
                        Arc::make_mut(child).appearance.frame = Some(element.appearance.id);
                    }
                }
            }
        } else if let Some(board) = self.engine.boards.get(display) {
            element.appearance.frame = board
                .elements
                .iter()
                .rev()
                .find(|frame| {
                    if !matches!(
                        frame.content,
                        Content::Stroke {
                            tool: Tool::Frame,
                            ..
                        }
                    ) {
                        return false;
                    }
                    crate::geometry::frame_contains(frame, &element)
                })
                .map(|frame| frame.appearance.id);
        }
        self.engine
            .boards
            .entry(display.into())
            .or_default()
            .elements
            .push(Arc::new(element));
        self.engine.commit();
        if !self.style.shape.locked
            && (self.tool.is_shape()
                || matches!(self.tool, Tool::Text | Tool::StickyNote | Tool::Image))
        {
            self.tool = Tool::Select;
            self.selection_display(display);
            if let Some(element) = self.engine.boards[display].elements.last() {
                self.selection.elements = vec![element.clone()];
            }
        }
    }
    pub(super) fn reconcile_resized_frame(&mut self, display: &str, id: u64) {
        let Some(board) = self.engine.boards.get_mut(display) else {
            return;
        };
        let Some(frame) = board
            .elements
            .iter()
            .find(|e| e.appearance.id == id)
            .cloned()
        else {
            return;
        };
        for child in &mut board.elements {
            if matches!(
                child.content,
                Content::Stroke {
                    tool: Tool::Frame,
                    ..
                }
            ) || child.appearance.frame.is_some_and(|owner| owner != id)
            {
                continue;
            }
            let previous = child.appearance.frame == Some(id);
            let member = crate::geometry::resized_frame_member(&frame, child, previous);
            if member != previous {
                Arc::make_mut(child).appearance.frame = member.then_some(id);
            }
        }
    }
    pub(super) fn binding_at(&self, display: &str, at: Point) -> Option<(Binding, Point)> {
        for target in self.engine.boards.get(display)?.elements.iter().rev() {
            let Content::Stroke { tool, points, .. } = &target.content else {
                continue;
            };
            if !matches!(tool, Tool::Rectangle | Tool::Diamond | Tool::Ellipse) {
                continue;
            }
            let center = target.center();
            let local = at.rotate(center, -target.appearance.angle);
            let path = crate::geometry::rounded_outline(target)
                .or_else(|| paths(*tool, points, target.width).into_iter().next())?;
            let segment = path.windows(2).min_by(|a, b| {
                point_segment_distance(local, a[0], a[1])
                    .total_cmp(&point_segment_distance(local, b[0], b[1]))
            })?;
            if !polygon_contains(&path, local)
                && point_segment_distance(local, segment[0], segment[1])
                    > 16. / self.viewport(display).zoom
            {
                continue;
            }
            let (a, b) = (segment[0], segment[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let t = if dx * dx + dy * dy > 0. {
                ((local.x - a.x) * dx + (local.y - a.y) * dy) / (dx * dx + dy * dy)
            } else {
                0.
            }
            .clamp(0., 1.);
            let anchor = Point::new(a.x + dx * t, a.y + dy * t);
            let width = (points.last()?.point.x - points[0].point.x)
                .abs()
                .max(0.001);
            let height = (points.last()?.point.y - points[0].point.y)
                .abs()
                .max(0.001);
            return Some((
                Binding {
                    target: target.appearance.id,
                    anchor: Point::new(
                        (anchor.x - center.x) / width,
                        (anchor.y - center.y) / height,
                    ),
                },
                anchor.rotate(center, target.appearance.angle),
            ));
        }
        None
    }
    #[allow(
        clippy::unwrap_used,
        reason = "Earlier guards establish that the drawing state and point collections are present."
    )]
    pub(super) fn update_bindings(&mut self, display: &str) {
        let Some(board) = self.engine.boards.get_mut(display) else {
            return;
        };
        let targets: HashMap<_, _> = board
            .elements
            .iter()
            .map(|e| (e.appearance.id, e.clone()))
            .collect();
        for element in &mut board.elements {
            if element.appearance.start_binding.is_none()
                && element.appearance.end_binding.is_none()
            {
                continue;
            }
            let mut next = element.as_ref().clone();
            let Content::Stroke { points, .. } = &mut next.content else {
                continue;
            };
            for (binding, index) in [
                (&mut next.appearance.start_binding, 0),
                (&mut next.appearance.end_binding, points.len() - 1),
            ] {
                if let Some(bound) = binding {
                    if let Some(target) = targets.get(&bound.target) {
                        let Content::Stroke {
                            points: target_points,
                            ..
                        } = &target.content
                        else {
                            continue;
                        };
                        let center = target.center();
                        let first = target_points[0].point;
                        let last = target_points.last().unwrap().point;
                        points[index].point = Point::new(
                            center.x + bound.anchor.x * (last.x - first.x).abs(),
                            center.y + bound.anchor.y * (last.y - first.y).abs(),
                        )
                        .rotate(center, target.appearance.angle);
                    } else {
                        *binding = None;
                    }
                }
            }
            if next != **element {
                *element = Arc::new(next);
            }
        }
        let frames: std::collections::HashSet<_> = targets
            .values()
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
        for element in &mut board.elements {
            if element
                .appearance
                .frame
                .is_some_and(|id| !frames.contains(&id))
            {
                Arc::make_mut(element).appearance.frame = None;
            }
        }
    }
    pub fn frame_clip(&self, display: &str, element: &Element) -> Option<(Point, Point)> {
        let id = element.appearance.frame?;
        let frame = self
            .engine
            .boards
            .get(display)?
            .elements
            .iter()
            .find(|e| e.appearance.id == id)?;
        Some(Engine::element_bounds(frame))
    }
}
