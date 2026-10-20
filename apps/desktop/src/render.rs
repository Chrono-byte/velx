use epic_pen_rs::{
    geometry::{paths, stroke_geometry},
    model::{Content, Element, Point as InkPoint, Tool},
};
use gpui::*;
use palette::IntoColor;

fn p(p: InkPoint) -> Point<Pixels> {
    point(px(p.x), px(p.y))
}
fn disk(builder: &mut PathBuilder, center: InkPoint, radius: f32) {
    for i in 0..32 {
        let angle = -(i as f32) * std::f32::consts::TAU / 32.0;
        let at = p(InkPoint::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
        if i == 0 {
            builder.move_to(at);
        } else {
            builder.line_to(at);
        }
    }
    builder.close();
}
fn stroke_paths(element: &Element, scale_factor: f32) -> Vec<Path<Pixels>> {
    let Content::Stroke { tool, points, ink } = &element.content else {
        return vec![];
    };
    if points.is_empty() {
        return vec![];
    }
    let mut builders = vec![];
    if matches!(tool, Tool::Pen | Tool::Highlighter) {
        let ink = stroke_geometry(points, element.width, *tool == Tool::Highlighter, *ink);
        let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(
            FillOptions::default()
                .with_fill_rule(FillRule::NonZero)
                .with_tolerance(curve_tolerance(scale_factor)),
        ));
        for (i, (from, control, to)) in ink.curves().enumerate() {
            if i == 0 {
                builder.move_to(p(from));
            }
            builder.curve_to(p(to), p(control));
        }
        builder.close();
        builders.push(builder);
    } else {
        for path in paths(*tool, points, element.width) {
            let mut builder = PathBuilder::stroke(px(element.width));
            for (i, at) in path.iter().enumerate() {
                if i == 0 {
                    builder.move_to(p(*at));
                } else {
                    builder.line_to(p(*at));
                }
            }
            if path.len() == 1 {
                builder = PathBuilder::fill();
                disk(&mut builder, path[0], element.width / 2.0);
            }
            builders.push(builder);
        }
    }
    builders
        .into_iter()
        .filter_map(|b| b.build().ok())
        .collect()
}
#[derive(Default)]
pub struct RenderCache {
    paths: epic_pen_rs::cache::ElementCache<Vec<Path<Pixels>>>,
    scale_factor: f32,
}

fn curve_tolerance(scale_factor: f32) -> f32 {
    // Tessellation is in logical pixels; keep curve error below 1/20 of a
    // physical pixel. Window::paint_path applies the display scale itself.
    0.05 / scale_factor.max(1.0)
}
impl RenderCache {
    pub fn element(
        &mut self,
        window: &mut Window,
        cx: &mut App,
        origin: Point<Pixels>,
        element: &std::sync::Arc<Element>,
        now: f64,
    ) {
        if matches!(element.content, Content::Text { .. }) {
            self::element(window, cx, origin, element, now);
        } else {
            let scale = window.scale_factor();
            paint(
                window,
                origin,
                element,
                now,
                self.paths_at_scale(element, scale),
            );
        }
    }
    fn paths_at_scale(&mut self, element: &std::sync::Arc<Element>, scale: f32) -> &[Path<Pixels>] {
        if self.scale_factor != scale {
            self.paths = Default::default();
            self.scale_factor = scale;
        }
        self.paths
            .get(element, |element| stroke_paths(element, scale))
    }

    pub fn prune(&mut self) {
        self.paths.prune();
    }
}
fn paint(
    window: &mut Window,
    origin: Point<Pixels>,
    element: &Element,
    now: f64,
    paths: &[Path<Pixels>],
) {
    let [r, g, b] = element.color;
    let alpha = element.opacity(now)
        * if matches!(
            element.content,
            Content::Stroke {
                tool: Tool::Highlighter,
                ..
            }
        ) {
            0.5
        } else {
            1.0
        };
    let color =
        rgba(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (alpha * 255.0) as u32);
    for path in paths {
        let mut path = path.clone();
        path.bounds.origin += origin;
        for vertex in &mut path.vertices {
            vertex.xy_position += origin;
        }
        window.paint_path(path, color);
    }
}
pub fn element(
    window: &mut Window,
    cx: &mut App,
    origin: Point<Pixels>,
    element: &Element,
    now: f64,
) {
    if let Content::Text {
        at,
        text,
        font_size,
        ..
    } = &element.content
    {
        let [r, g, b] = element.color;
        let color = rgba(
            ((r as u32) << 24)
                | ((g as u32) << 16)
                | ((b as u32) << 8)
                | (element.opacity(now) * 255.0) as u32,
        );
        for (i, line) in text.split('\n').enumerate() {
            let run = TextRun {
                len: line.len(),
                font: font("sans-serif"),
                color: color.into_color(),
                ..Default::default()
            };
            let shaped =
                window
                    .text_system()
                    .shape_line(line.to_owned().into(), px(*font_size), &[run]);
            let _ = shaped.paint(
                origin + p(*at) + point(px(0.), px(i as f32 * font_size * 1.2)),
                px(font_size * 1.2),
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
    } else {
        paint(
            window,
            origin,
            element,
            now,
            &stroke_paths(element, window.scale_factor()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{RenderCache, curve_tolerance, stroke_paths};
    use epic_pen_rs::model::{Content, Element, Fade, Point as InkPoint, Sample, Tool};
    use std::sync::Arc;

    fn ink(tool: Tool) -> Arc<Element> {
        Arc::new(Element {
            content: Content::Stroke {
                ink: None,
                tool,
                points: vec![Sample::new(InkPoint::new(50.0, 50.0), None)],
            },
            color: [255, 0, 0],
            width: 40.0,
            fade: Fade::Off,
            created: 0.0,
        })
    }

    #[test]
    fn display_scale_refines_curves_and_invalidates_cached_tessellation() {
        let element = ink(Tool::Pen);
        let mut cache = RenderCache::default();
        let first = cache.paths_at_scale(&element, 1.0);
        let vertices = first[0].vertices.len();
        let ptr = first.as_ptr();
        assert_eq!(cache.paths_at_scale(&element, 1.0).as_ptr(), ptr);
        for scale in [1.25, 1.5, 2.0, 3.0] {
            let refined = cache.paths_at_scale(&element, scale);
            assert!(refined[0].vertices.len() >= vertices);
            assert!(curve_tolerance(scale) * scale <= 0.050_001);
        }
        assert!(cache.paths_at_scale(&element, 3.0)[0].vertices.len() > vertices);
        assert_eq!(
            cache.paths_at_scale(&element, 1.0)[0].vertices.len(),
            vertices
        );
    }

    #[test]
    fn self_overlapping_highlighter_is_a_single_filled_path() {
        let mut element = ink(Tool::Highlighter);
        Arc::make_mut(&mut element).content = Content::Stroke {
            ink: None,
            tool: Tool::Highlighter,
            points: [(0.0, 0.0), (100.0, 100.0), (0.0, 100.0), (100.0, 0.0)]
                .map(|(x, y)| Sample::new(InkPoint::new(x, y), None))
                .to_vec(),
        };
        let paths = stroke_paths(&element, 2.0);
        assert_eq!(paths.len(), 1);
        assert!(!paths[0].vertices.is_empty());
        assert!(paths[0].vertices.iter().all(|v| {
            f32::from(v.xy_position.x).is_finite() && f32::from(v.xy_position.y).is_finite()
        }));
    }
}
