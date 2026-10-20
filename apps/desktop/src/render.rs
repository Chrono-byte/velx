use epic_pen_rs::{
    geometry::{paths, stroke_geometry},
    model::{Content, Element, Point as InkPoint, Sample, Tool},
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
const SECTION_SAMPLES: usize = 256;
const SECTION_OVERLAP: usize = 32;
const SECTION_STEP: usize = SECTION_SAMPLES - SECTION_OVERLAP;

fn freehand_path(points: &[Sample], element: &Element, scale: f32) -> Path<Pixels> {
    let Content::Stroke { tool, ink, .. } = &element.content else {
        unreachable!()
    };
    let outline = stroke_geometry(points, element.width, *tool == Tool::Highlighter, *ink);
    let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(
        FillOptions::default()
            .with_fill_rule(FillRule::NonZero)
            .with_tolerance(curve_tolerance(scale)),
    ));
    for (i, (from, control, to)) in outline.curves().enumerate() {
        if i == 0 {
            builder.move_to(p(from));
        }
        builder.curve_to(p(to), p(control));
    }
    builder.close();
    builder.build().unwrap_or_else(|_| {
        // Extremely tangled sections can exceed the tessellator's u16 index
        // limit. Subdivide those further instead of dropping the whole stroke.
        if points.len() <= 8 {
            return Path::new(p(points[0].point));
        }
        let middle = points.len() / 2;
        let mut result = Some(freehand_path(&points[..middle + 2], element, scale));
        append_path(
            &mut result,
            freehand_path(&points[middle - 2..], element, scale),
        );
        result.unwrap()
    })
}

fn append_path(target: &mut Option<Path<Pixels>>, path: Path<Pixels>) {
    if let Some(target) = target {
        target.bounds = target.bounds.union(&path.bounds);
        target.vertices.extend(path.vertices);
    } else {
        *target = Some(path);
    }
}

// Finished sections never change. Only the overlapping tail needs tessellation
// as samples arrive; intersection complexity is bounded by SECTION_SAMPLES.
#[derive(Default)]
struct StrokeSections {
    samples: Vec<Sample>,
    style: Option<(Tool, Option<epic_pen_rs::model::InkOptions>, f32)>,
    prefix: Option<Path<Pixels>>,
    start: usize,
    last_len: usize,
    scale: f32,
    merged: Vec<Path<Pixels>>,
    #[cfg(test)]
    built_samples: usize,
}
impl StrokeSections {
    fn can_continue(&self, element: &Element) -> bool {
        let Content::Stroke { tool, ink, points } = &element.content else {
            return false;
        };
        self.style == Some((*tool, *ink, element.width)) && points.starts_with(&self.samples)
    }
    fn paths(&mut self, element: &Element, scale: f32) -> &[Path<Pixels>] {
        let Content::Stroke { points, tool, ink } = &element.content else {
            unreachable!()
        };
        let style = Some((*tool, *ink, element.width));
        if self.scale != scale || points.len() < self.last_len || self.style != style {
            *self = Self::default();
            self.scale = scale;
            self.style = style;
        }
        if self.last_len == points.len() {
            return &self.merged;
        }
        while self.start + SECTION_SAMPLES < points.len() {
            let end = self.start + SECTION_SAMPLES;
            append_path(
                &mut self.prefix,
                freehand_path(&points[self.start..end], element, scale),
            );
            #[cfg(test)]
            {
                self.built_samples += SECTION_SAMPLES;
            }
            self.start += SECTION_STEP;
        }
        let mut merged = self.prefix.clone();
        append_path(
            &mut merged,
            freehand_path(&points[self.start..], element, scale),
        );
        #[cfg(test)]
        {
            self.built_samples += points.len() - self.start;
        }
        self.merged = merged.into_iter().collect();
        self.last_len = points.len();
        self.samples
            .extend_from_slice(&points[self.samples.len()..]);
        &self.merged
    }
}

fn stroke_paths(element: &Element, scale_factor: f32) -> Vec<Path<Pixels>> {
    let Content::Stroke { tool, points, .. } = &element.content else {
        return vec![];
    };
    if points.is_empty() {
        return vec![];
    }
    if matches!(tool, Tool::Pen | Tool::Highlighter) {
        let mut sections = StrokeSections::default();
        sections.paths(element, scale_factor);
        return sections.merged;
    }
    paths(*tool, points, element.width)
        .into_iter()
        .filter_map(|path| {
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
            builder.build().ok()
        })
        .collect()
}

#[derive(Default)]
pub struct RenderCache {
    paths: epic_pen_rs::cache::ElementCache<Vec<Path<Pixels>>>,
    drafts: std::collections::HashMap<u64, StrokeSections>,
    scale_factor: f32,
}

pub fn surface(
    cache: std::rc::Rc<std::cell::RefCell<RenderCache>>,
    element: std::sync::Arc<Element>,
    draft: Option<u64>,
    now: f64,
) -> impl IntoElement {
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
    // Apply opacity once to the union of opaque sections, including fading pen
    // marks. Self-intersections and section joins cannot accumulate alpha.
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            cache
                .borrow_mut()
                .element(window, cx, bounds.origin, &element, draft);
        },
    )
    .absolute()
    .size_full()
    .opacity(alpha)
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
        draft: Option<u64>,
    ) {
        if matches!(element.content, Content::Text { .. }) {
            self::element(window, cx, origin, element);
        } else {
            let scale = window.scale_factor();
            let paths = if let Some(id) = draft.filter(|_| {
                matches!(
                    element.content,
                    Content::Stroke {
                        tool: Tool::Pen | Tool::Highlighter,
                        ..
                    }
                )
            }) {
                self.drafts.entry(id).or_default().paths(element, scale)
            } else {
                self.paths_at_scale(element, scale)
            };
            paint(window, origin, element, paths);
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

    pub fn prune<'a>(
        &mut self,
        active: impl Iterator<Item = u64>,
        completed: impl Iterator<Item = &'a std::sync::Arc<Element>>,
    ) {
        self.paths.prune();
        let active: std::collections::HashSet<_> = active.collect();
        let completed: Vec<_> = completed.collect();
        let finished: Vec<_> = self
            .drafts
            .keys()
            .filter(|id| !active.contains(id))
            .copied()
            .collect();
        for id in finished {
            let mut sections = self.drafts.remove(&id).unwrap();
            if let Some(element) = completed
                .iter()
                .find(|element| sections.can_continue(element))
            {
                if self.scale_factor != sections.scale {
                    self.paths = Default::default();
                    self.scale_factor = sections.scale;
                }
                sections.paths(element, sections.scale);
                let mesh = sections.merged;
                self.paths.get(element, |_| mesh);
            }
        }
    }
}
fn paint(window: &mut Window, origin: Point<Pixels>, element: &Element, paths: &[Path<Pixels>]) {
    let [r, g, b] = element.color;
    let color = rgba(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | 255);
    for path in paths {
        let mut path = path.clone();
        path.bounds.origin += origin;
        for vertex in &mut path.vertices {
            vertex.xy_position += origin;
        }
        window.paint_path(path, color);
    }
}
pub fn element(window: &mut Window, cx: &mut App, origin: Point<Pixels>, element: &Element) {
    if let Content::Text {
        at,
        text,
        font_size,
        ..
    } = &element.content
    {
        let [r, g, b] = element.color;
        let color = rgba(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | 255);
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
            &stroke_paths(element, window.scale_factor()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{RenderCache, SECTION_SAMPLES, StrokeSections, curve_tolerance, stroke_paths};
    use epic_pen_rs::model::{Content, Element, Fade, InkOptions, Point as InkPoint, Sample, Tool};
    use std::sync::Arc;

    #[test]
    #[ignore = "CPU drawing-path timing harness; run with --ignored --nocapture"]
    fn profile_drawing_paths() {
        use std::{hint::black_box, time::Instant};
        for (tool, pressure) in [
            (Tool::Pen, false),
            (Tool::Pen, true),
            (Tool::Highlighter, false),
        ] {
            for count in [64, 256, 1024, 4096] {
                let mut element = (*ink(tool)).clone();
                element.width = 8.;
                let Content::Stroke { points, ink, .. } = &mut element.content else {
                    unreachable!()
                };
                *ink = (tool == Tool::Pen).then(|| InkOptions::new(pressure, None));
                *points = (0..count)
                    .map(|i| {
                        let t = i as f32 * 0.035;
                        Sample::new(
                            InkPoint::new(600. + 400. * t.sin(), 400. + 250. * (t * 1.3).sin()),
                            None,
                        )
                    })
                    .collect();
                let start = Instant::now();
                black_box(epic_pen_rs::geometry::stroke_geometry(
                    points,
                    element.width,
                    tool == Tool::Highlighter,
                    *ink,
                ));
                let outline_ms = start.elapsed().as_secs_f64() * 1000.;
                let start = Instant::now();
                let paths = black_box(stroke_paths(black_box(&element), 1.5));
                let build_ms = start.elapsed().as_secs_f64() * 1000.;
                assert!(!paths.is_empty());
                let mut sections = StrokeSections::default();
                sections.paths(&element, 1.5);
                let mut extended = element.clone();
                let Content::Stroke { points, .. } = &mut extended.content else {
                    unreachable!()
                };
                points.push(Sample::new(InkPoint::new(600., 400.), None));
                let start = Instant::now();
                black_box(sections.paths(&extended, 1.5));
                let extend_ms = start.elapsed().as_secs_f64() * 1000.;
                let element = Arc::new(element);
                let mut cache = RenderCache::default();
                cache.paths_at_scale(&element, 1.5);
                let start = Instant::now();
                for _ in 0..60 {
                    black_box(cache.paths_at_scale(black_box(&element), 1.5));
                }
                println!(
                    "{tool:?} pressure={pressure} samples={count} outline_ms={outline_ms:.3} rebuild_ms={build_ms:.3} extend_ms={extend_ms:.3} vertices={} cached_geometry_60_lookups_ms={:.3}",
                    paths.iter().map(|p| p.vertices.len()).sum::<usize>(),
                    start.elapsed().as_secs_f64() * 1000.
                );
            }
        }
    }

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

    fn long_ink(tool: Tool, pressure: bool, count: usize) -> Element {
        let mut element = (*ink(tool)).clone();
        element.width = 8.;
        element.content = Content::Stroke {
            tool,
            ink: (tool == Tool::Pen).then(|| InkOptions::new(pressure, None)),
            points: (0..count)
                .map(|i| {
                    let t = i as f32 * 0.035;
                    Sample::new(
                        InkPoint::new(200. + 150. * t.sin(), 150. + 100. * (t * 1.3).sin()),
                        None,
                    )
                })
                .collect(),
        };
        element
    }

    #[test]
    fn extending_long_strokes_only_tessellates_a_bounded_tail() {
        for tool in [Tool::Pen, Tool::Highlighter] {
            let mut element = long_ink(tool, false, 4096);
            let mut sections = StrokeSections::default();
            sections.paths(&element, 1.5);
            let built = sections.built_samples;
            sections.paths(&element, 1.5);
            assert_eq!(sections.built_samples, built);
            for i in 0..512 {
                let Content::Stroke { points, .. } = &mut element.content else {
                    unreachable!()
                };
                points.push(Sample::new(
                    InkPoint::new(200. + i as f32 * 0.1, 200.),
                    None,
                ));
                let before = sections.built_samples;
                sections.paths(&element, 1.5);
                assert!(sections.built_samples - before <= 2 * SECTION_SAMPLES);
            }
            // Committing does not replace the preview with a different shape.
            let committed = stroke_paths(&element, 1.5);
            let vertices = |path: &gpui::Path<gpui::Pixels>| {
                path.vertices
                    .iter()
                    .map(|v| (v.xy_position, v.st_position))
                    .collect::<Vec<_>>()
            };
            assert_eq!(vertices(&sections.merged[0]), vertices(&committed[0]));
        }
    }

    #[test]
    fn committing_a_long_draft_promotes_its_mesh_without_rebuilding_history() {
        let element = long_ink(Tool::Pen, false, 4096);
        let mut sections = StrokeSections::default();
        sections.paths(&element, 1.5);
        let mesh = sections.merged.as_ptr();
        let mut cache = RenderCache::default();
        cache.drafts.insert(1, sections);
        let mut committed = element;
        committed.created = 10.;
        let committed = Arc::new(committed);
        cache.prune(std::iter::empty(), std::iter::once(&committed));
        assert!(cache.drafts.is_empty());
        assert_eq!(cache.paths_at_scale(&committed, 1.5).as_ptr(), mesh);
    }

    #[test]
    fn section_joins_preserve_stroke_coverage() {
        for (tool, pressure) in [
            (Tool::Pen, false),
            (Tool::Pen, true),
            (Tool::Highlighter, false),
        ] {
            let element = long_ink(tool, pressure, 1024);
            let Content::Stroke { points, ink, .. } = &element.content else {
                unreachable!()
            };
            let outline = epic_pen_rs::geometry::stroke_geometry(
                points,
                element.width,
                tool == Tool::Highlighter,
                *ink,
            );
            let mut reference = tiny_skia::PathBuilder::new();
            for (i, (a, b, c)) in outline.curves().enumerate() {
                if i == 0 {
                    reference.move_to(a.x, a.y);
                }
                reference.quad_to(b.x, b.y, c.x, c.y);
            }
            reference.close();
            let mut mesh = tiny_skia::PathBuilder::new();
            for path in stroke_paths(&element, 1.5) {
                for triangle in path.vertices.chunks_exact(3) {
                    let [a, b, c] = [&triangle[0], &triangle[1], &triangle[2]];
                    let p = |v: &gpui::PathVertex<gpui::Pixels>| {
                        (f32::from(v.xy_position.x), f32::from(v.xy_position.y))
                    };
                    let (a, mut b, mut c) = (p(a), p(b), p(c));
                    if (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) < 0. {
                        std::mem::swap(&mut b, &mut c);
                    }
                    mesh.move_to(a.0, a.1);
                    mesh.line_to(b.0, b.1);
                    mesh.line_to(c.0, c.1);
                    mesh.close();
                }
            }
            let raster = |path: tiny_skia::Path| {
                let mut pixmap = tiny_skia::Pixmap::new(400, 300).unwrap();
                let mut paint = tiny_skia::Paint::default();
                paint.set_color_rgba8(255, 255, 255, 255);
                paint.anti_alias = false;
                pixmap.fill_path(
                    &path,
                    &paint,
                    tiny_skia::FillRule::Winding,
                    tiny_skia::Transform::identity(),
                    None,
                );
                pixmap
            };
            let reference = raster(reference.finish().unwrap());
            let sections = raster(mesh.finish().unwrap());
            let mut union = 0;
            let mut difference = 0;
            for (a, b) in reference.pixels().iter().zip(sections.pixels()) {
                union += usize::from(a.alpha() > 0 || b.alpha() > 0);
                difference += usize::from((a.alpha() > 0) != (b.alpha() > 0));
            }
            assert!(
                difference as f32 / (union as f32) < 0.02,
                "{tool:?} pressure={pressure}: {difference}/{union} differing coverage pixels"
            );
        }
    }

    #[test]
    fn active_ink_reuses_tessellation_until_a_new_sample_without_copying_samples() {
        use epic_pen_rs::{
            editor::{Edit, Editor, InkStyle, Phase, PointerEvent},
            model::Settings,
        };
        let mut editor = Editor::new(InkStyle::from(&Settings::default()), Default::default());
        editor.edit(Edit::Tool(Tool::Pen), 0.);
        let input = |editor: &mut Editor, phase, x| {
            editor.pointer(
                "display",
                PointerEvent {
                    id: 0,
                    phase,
                    point: InkPoint::new(x, 20.),
                    force: None,
                },
                0.,
            )
        };
        input(&mut editor, Phase::Start, 10.);
        input(&mut editor, Phase::Move, 20.);
        input(&mut editor, Phase::Move, 30.);
        let draft = editor.drafts().next().unwrap();
        let Content::Stroke { points, .. } = &draft.element.content else {
            unreachable!()
        };
        assert!(points.capacity() > points.len());
        let samples = points.as_ptr();
        let owner = Arc::downgrade(&draft.element);
        let mut cache = RenderCache::default();
        let mesh = cache.paths_at_scale(&draft.element, 1.5).as_ptr();
        for _ in 0..60 {
            assert_eq!(cache.paths_at_scale(&draft.element, 1.5).as_ptr(), mesh);
        }
        input(&mut editor, Phase::Move, 30.);
        assert!(owner.upgrade().is_some());
        let draft = editor.drafts().next().unwrap();
        assert_eq!(cache.paths_at_scale(&draft.element, 1.5).as_ptr(), mesh);
        input(&mut editor, Phase::Move, 40.);
        assert!(owner.upgrade().is_none());
        let draft = editor.drafts().next().unwrap();
        let Content::Stroke { points, .. } = &draft.element.content else {
            unreachable!()
        };
        assert_eq!(points.len(), 4);
        assert_eq!(points.as_ptr(), samples);
        assert_ne!(cache.paths_at_scale(&draft.element, 1.5).as_ptr(), mesh);
        cache.prune(std::iter::empty(), std::iter::empty());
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
