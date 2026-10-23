use crate::{
    geometry::{paths, stroke_geometry},
    model::{Background, Content, Element, Point as InkPoint, Sample, Tool, Viewport},
};
use gpui::*;

fn p(p: InkPoint) -> Point<Pixels> {
    point(px(p.x), px(p.y))
}
fn disk(builder: &mut PathBuilder, center: InkPoint, radius: f32) {
    for i in 0_u8..32 {
        let angle = -f32::from(i) * std::f32::consts::TAU / 32.0;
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
        return Path::new(point(px(0.), px(0.)));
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
        let mut result = freehand_path(&points[..middle + 2], element, scale);
        let tail = freehand_path(&points[middle - 2..], element, scale);
        result.bounds = result.bounds.union(&tail.bounds);
        result.vertices.extend(tail.vertices);
        result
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
pub(crate) struct StrokeSections {
    samples: Vec<Sample>,
    style: Option<(Tool, Option<crate::model::InkOptions>, f32)>,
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
    #[allow(
        clippy::float_cmp,
        reason = "Cache identity and protocol sentinel values require exact comparison."
    )]
    pub(crate) fn paths(&mut self, element: &Element, scale: f32) -> &[Path<Pixels>] {
        let Content::Stroke { points, tool, ink } = &element.content else {
            *self = Self::default();
            return &self.merged;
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

#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
pub(crate) fn stroke_paths(element: &Element, scale_factor: f32) -> Vec<Path<Pixels>> {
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
    if let Some((offset, drawable)) = crate::geometry::rough_drawable(element) {
        let result: Vec<_> = drawable
            .sets
            .iter()
            .filter(|set| set.set_type == rough_rs::OpSetType::Path)
            .filter_map(|set| {
                rough_mesh(
                    set,
                    offset,
                    drawable.options.stroke_width as f32,
                    drawable.options.stroke_line_dash.as_deref(),
                    scale_factor,
                )
            })
            .collect();
        return result;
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

#[derive(Clone, Copy)]
pub struct ScenePaint {
    pub viewport: Viewport,
    pub background: Background,
}
struct HeadMesh {
    path: Path<Pixels>,
    background: bool,
}
#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
fn arrowhead_meshes(element: &Element, scale: f32) -> Vec<HeadMesh> {
    let Some((offset, shapes)) = crate::geometry::arrowhead_shapes(element) else {
        return Vec::new();
    };
    shapes
        .into_iter()
        .flat_map(|head| {
            let width = head.drawable.options.stroke_width as f32;
            let dash = head.drawable.options.stroke_line_dash;
            head.drawable.sets.into_iter().filter_map(move |set| {
                rough_mesh(&set, offset, width, dash.as_deref(), scale).map(|path| HeadMesh {
                    path,
                    background: head.background_fill
                        && set.set_type == rough_rs::OpSetType::FillPath,
                })
            })
        })
        .collect()
}

#[derive(Default)]
pub struct RenderCache {
    paths: crate::cache::ElementCache<Vec<Path<Pixels>>>,
    heads: crate::cache::ElementCache<Vec<HeadMesh>>,
    drafts: std::collections::HashMap<u64, StrokeSections>,
    scale_factor: f32,
    rasters: crate::cache::ElementCache<Option<std::sync::Arc<RenderImage>>>,
}

pub fn surface(
    cache: std::rc::Rc<std::cell::RefCell<RenderCache>>,
    element: std::sync::Arc<Element>,
    draft: Option<u64>,
    now: f64,
    scene: ScenePaint,
    clip: Option<(InkPoint, InkPoint)>,
) -> impl IntoElement {
    let alpha = element.opacity(now)
        * if matches!(
            element.content,
            Content::Stroke {
                tool: Tool::AutoShape,
                ..
            }
        ) {
            0.2
        } else {
            element.appearance.opacity
        }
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
            let viewport = scene.viewport;
            let clip = clip.map(|(min, max)| ContentMask {
                fade_out: Default::default(),
                bounds: Bounds::new(
                    bounds.origin + p(viewport.screen(min)),
                    size(
                        px((max.x - min.x) * viewport.zoom),
                        px((max.y - min.y) * viewport.zoom),
                    ),
                ),
            });
            window.with_content_mask(clip, |window| {
                cache
                    .borrow_mut()
                    .element(window, cx, bounds.origin, &element, draft, scene);
            });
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
    #[allow(
        clippy::float_cmp,
        reason = "Style values and cache identities require exact comparisons."
    )]
    pub fn element(
        &mut self,
        window: &mut Window,
        cx: &mut App,
        origin: Point<Pixels>,
        element: &std::sync::Arc<Element>,
        draft: Option<u64>,
        scene: ScenePaint,
    ) {
        let viewport = scene.viewport;
        let scale = window.scale_factor() * viewport.zoom;
        if self.scale_factor != scale {
            self.paths = Default::default();
            self.heads = Default::default();
            self.rasters = Default::default();
            self.scale_factor = scale;
        }
        if matches!(
            element.content,
            Content::Text { .. } | Content::Image { .. }
        ) {
            let image = self
                .rasters
                .get(element, |element| raster(element, scale, window, cx));
            if let Some(image) = image {
                let (min, max) = crate::engine::Engine::element_bounds(element);
                let bounds = Bounds::new(
                    origin + p(viewport.screen(min)),
                    size(
                        px((max.x - min.x) * viewport.zoom),
                        px((max.y - min.y) * viewport.zoom),
                    ),
                );
                let _ = window.paint_image(
                    bounds,
                    bounds,
                    Corners::default(),
                    0.,
                    image.clone(),
                    0,
                    false,
                );
            }
            self.scale_factor = scale;
        } else {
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
            paint(window, origin, element, paths, viewport);
            let [r, g, b] = element.color;
            let ink = rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32);
            let background = if scene.background == Background::Black {
                rgb(0)
            } else {
                rgb(0xffffff)
            };
            for head in self
                .heads
                .get(element, |element| arrowhead_meshes(element, scale))
            {
                paint_mesh(
                    window,
                    origin,
                    element,
                    &head.path,
                    viewport,
                    if head.background { background } else { ink },
                );
            }
        }
    }
    #[allow(
        clippy::float_cmp,
        reason = "Cache identity and protocol sentinel values require exact comparison."
    )]
    pub(crate) fn paths_at_scale(
        &mut self,
        element: &std::sync::Arc<Element>,
        scale: f32,
    ) -> &[Path<Pixels>] {
        if self.scale_factor != scale {
            self.paths = Default::default();
            self.scale_factor = scale;
        }
        self.paths
            .get(element, |element| stroke_paths(element, scale))
    }

    #[allow(
        clippy::float_cmp,
        reason = "Cache identity and protocol sentinel values require exact comparison."
    )]
    pub fn prune<'a>(
        &mut self,
        active: impl Iterator<Item = u64>,
        completed: impl Iterator<Item = &'a std::sync::Arc<Element>>,
    ) {
        self.paths.prune();
        self.heads.prune();
        self.rasters.prune();
        let active: std::collections::HashSet<_> = active.collect();
        let completed: Vec<_> = completed.collect();
        let finished: Vec<_> = self
            .drafts
            .keys()
            .filter(|id| !active.contains(id))
            .copied()
            .collect();
        for id in finished {
            let Some(mut sections) = self.drafts.remove(&id) else {
                continue;
            };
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
fn paint(
    window: &mut Window,
    origin: Point<Pixels>,
    element: &Element,
    paths: &[Path<Pixels>],
    viewport: Viewport,
) {
    let center = if element.appearance.angle == 0. {
        InkPoint::default()
    } else {
        element.center()
    };
    let [r, g, b] = element.color;
    let color = rgba(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | 255);
    if let Some([r, g, b]) = element.appearance.fill {
        let color = rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32);
        if let Some((offset, drawable)) = crate::geometry::rough_drawable(element) {
            for set in drawable
                .sets
                .iter()
                .filter(|set| set.set_type != rough_rs::OpSetType::Path)
            {
                if let Some(path) = rough_mesh(
                    set,
                    offset,
                    element.width / 2.,
                    None,
                    window.scale_factor() * viewport.zoom,
                ) {
                    paint_mesh(window, origin, element, &path, viewport, color);
                }
            }
        } else if let Content::Stroke { tool, points, .. } = &element.content
            && let Some(path) = crate::geometry::paths(*tool, points, element.width).first()
        {
            let path: Vec<_> = path
                .iter()
                .map(|at| {
                    let screen = viewport.screen(at.rotate(center, element.appearance.angle));
                    InkPoint::new(
                        screen.x + f32::from(origin.x),
                        screen.y + f32::from(origin.y),
                    )
                })
                .collect();
            paint_outline(window, &path, color);
        }
    }
    if element.appearance.fill_only {
        return;
    }
    for path in paths {
        paint_mesh(window, origin, element, path, viewport, color);
    }
}
fn paint_mesh(
    window: &mut Window,
    origin: Point<Pixels>,
    element: &Element,
    path: &Path<Pixels>,
    viewport: Viewport,
    color: Rgba,
) {
    let center = if element.appearance.angle == 0. {
        InkPoint::default()
    } else {
        element.center()
    };
    let mut path = path.clone();
    for vertex in &mut path.vertices {
        let at = InkPoint::new(vertex.xy_position.x.into(), vertex.xy_position.y.into());
        vertex.xy_position =
            origin + p(viewport.screen(at.rotate(center, element.appearance.angle)));
    }
    let corners = [
        path.bounds.origin,
        point(path.bounds.right(), path.bounds.top()),
        point(path.bounds.right(), path.bounds.bottom()),
        point(path.bounds.left(), path.bounds.bottom()),
    ];
    let mut min = InkPoint::new(f32::INFINITY, f32::INFINITY);
    let mut max = InkPoint::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
    for at in corners {
        let at = viewport.screen(
            InkPoint::new(at.x.into(), at.y.into()).rotate(center, element.appearance.angle),
        );
        min.x = min.x.min(at.x);
        min.y = min.y.min(at.y);
        max.x = max.x.max(at.x);
        max.y = max.y.max(at.y);
    }
    path.bounds = Bounds::new(origin + p(min), size(px(max.x - min.x), px(max.y - min.y)));
    window.paint_path(path, color);
}
#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
fn rough_mesh(
    set: &rough_rs::OpSet,
    offset: InkPoint,
    width: f32,
    dash: Option<&[f64]>,
    scale: f32,
) -> Option<Path<Pixels>> {
    let tolerance = curve_tolerance(scale);
    let mut builder = if set.set_type == rough_rs::OpSetType::FillPath {
        PathBuilder::fill().with_style(PathStyle::Fill(
            FillOptions::default().with_tolerance(tolerance),
        ))
    } else {
        PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(
            StrokeOptions::default()
                .with_line_width(width)
                .with_tolerance(tolerance)
                .with_line_cap(lyon_path::LineCap::Round)
                .with_line_join(lyon_path::LineJoin::Round),
        ))
    };
    let at = |data: &[f64], i: usize| {
        p(InkPoint::new(
            offset.x + data[i] as f32,
            offset.y + data[i + 1] as f32,
        ))
    };
    for op in &crate::geometry::stroke_ops(set, dash, scale) {
        match op.op {
            rough_rs::OpType::Move => builder.move_to(at(&op.data, 0)),
            rough_rs::OpType::LineTo => builder.line_to(at(&op.data, 0)),
            rough_rs::OpType::BCurveTo => {
                builder.cubic_bezier_to(at(&op.data, 4), at(&op.data, 0), at(&op.data, 2))
            }
        }
    }
    if set.set_type == rough_rs::OpSetType::FillPath {
        builder.close();
    }
    builder.build().ok()
}

#[allow(
    clippy::cast_precision_loss,
    reason = "Drawing coordinates and text layout use floating point pixel precision."
)]
fn raster(
    element: &Element,
    scale: f32,
    window: &Window,
    cx: &App,
) -> Option<std::sync::Arc<RenderImage>> {
    let (min, max) = crate::engine::Engine::element_bounds(element);
    let center = element.center();
    let [r, g, b] = element.color;
    let body = match &element.content {
        Content::Text {
            at,
            text,
            font_size,
            bounds,
        } => {
            let note = element.appearance.note;
            let lines = if note {
                crate::geometry::wrap_text(text, bounds.x - 32., |line| {
                    let run = TextRun {
                        len: line.len(),
                        font: font(element.appearance.text_font.family()),
                        ..Default::default()
                    };
                    window
                        .text_system()
                        .shape_line(line.to_owned().into(), px(*font_size), &[run])
                        .width()
                        .into()
                })
            } else {
                text.split('\n').map(str::to_owned).collect()
            };
            let mut body = String::new();
            if note {
                let [r, g, b] = element.appearance.fill.unwrap_or([255, 223, 107]);
                let radius = (bounds.x * 0.04).min(16.);
                body.push_str(&format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{radius}\" opacity=\"0.16\"/><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{radius}\" fill=\"#{r:02x}{g:02x}{b:02x}\"/>",at.x+3.,at.y+3.,bounds.x,bounds.y,at.x,at.y,bounds.x,bounds.y));
            }
            let inset = if note { 16. } else { 0. };
            let y = if note {
                at.y + 16.
                    + ((bounds.y
                        - 52.
                        - lines.len() as f32
                            * font_size
                            * element.appearance.text_font.line_height())
                        / 2.)
                        .max(0.)
            } else {
                at.y
            };
            for (i, line) in lines.iter().enumerate() {
                body.push_str(&text_svg_line(
                    line,
                    InkPoint::new(
                        at.x + inset,
                        y + font_size * i as f32 * element.appearance.text_font.line_height(),
                    ),
                    *font_size,
                    element.appearance.text_font,
                    [r, g, b],
                ));
            }
            body
        }
        Content::Image {
            at,
            bounds,
            png,
            svg,
        } => image_svg(
            *at,
            *bounds,
            png,
            svg.as_deref().map(String::as_str),
            element.appearance.image_flip_x,
            element.appearance.image_flip_y,
        ),
        _ => return None,
    };
    let width = (max.x - min.x).max(1.);
    let height = (max.y - min.y).max(1.);
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"{} {} {width} {height}\"><g transform=\"rotate({} {} {})\">{body}</g></svg>",
        min.x,
        min.y,
        element.appearance.angle.to_degrees(),
        center.x,
        center.y
    );
    if matches!(element.content, Content::Text { .. })
        && element.appearance.text_font == crate::model::TextFont::Excalifont
    {
        crate::fonts::render_text_svg(svg.as_bytes(), scale)
    } else {
        cx.svg_renderer()
            .render_single_frame(svg.as_bytes(), scale)
            .ok()
    }
}

fn text_svg_line(
    text: &str,
    at: InkPoint,
    font_size: f32,
    text_font: crate::model::TextFont,
    color: [u8; 3],
) -> String {
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let family = text_font.family();
    let x = at.x;
    let y = at.y + font_size * text_font.baseline();
    let [r, g, b] = color;
    format!(
        "<text x=\"{x}\" y=\"{y}\" font-family=\"{family}\" font-size=\"{font_size}\" fill=\"#{r:02x}{g:02x}{b:02x}\">{text}</text>"
    )
}

fn image_svg(
    at: InkPoint,
    bounds: InkPoint,
    png: &[u8],
    svg: Option<&str>,
    flip_x: bool,
    flip_y: bool,
) -> String {
    use base64::Engine as _;
    let sx = if flip_x { -1 } else { 1 };
    let sy = if flip_y { -1 } else { 1 };
    let tx = if flip_x { 2. * at.x + bounds.x } else { 0. };
    let ty = if flip_y { 2. * at.y + bounds.y } else { 0. };
    let (mime, data) = if let Some(svg) = svg {
        ("image/svg+xml", svg.as_bytes())
    } else {
        ("image/png", png)
    };
    format!(
        "<image transform=\"matrix({sx} 0 0 {sy} {tx} {ty})\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"data:{mime};base64,{}\"/>",
        at.x,
        at.y,
        bounds.x,
        bounds.y,
        base64::engine::general_purpose::STANDARD.encode(data)
    )
}

pub fn paint_line(window: &mut Window, points: &[InkPoint], color: Rgba, width: f32) {
    let mut builder = PathBuilder::stroke(px(width));
    for (i, at) in points.iter().enumerate() {
        if i == 0 {
            builder.move_to(p(*at));
        } else {
            builder.line_to(p(*at));
        }
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}
pub fn paint_outline(window: &mut Window, points: &[InkPoint], color: Rgba) {
    let mut builder = PathBuilder::fill();
    for (i, at) in points.iter().enumerate() {
        if i == 0 {
            builder.move_to(p(*at));
        } else {
            builder.line_to(p(*at));
        }
    }
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod tests {
    use super::{RenderCache, SECTION_SAMPLES, StrokeSections, curve_tolerance, stroke_paths};
    use crate::model::{Content, Element, Fade, InkOptions, Point as InkPoint, Sample, Tool};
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
            appearance: Default::default(),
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
            let outline = crate::geometry::stroke_geometry(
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
    fn hollow_arrowheads_mask_the_shaft_and_solid_arrowheads_keep_ink() {
        use crate::model::{Appearance, Arrowhead};
        fn raster_mesh(
            pixmap: &mut tiny_skia::Pixmap,
            path: &gpui::Path<gpui::Pixels>,
            color: [u8; 4],
        ) {
            let mut builder = tiny_skia::PathBuilder::new();
            for triangle in path.vertices.chunks_exact(3) {
                let at = |i: usize| {
                    (
                        f32::from(triangle[i].xy_position.x),
                        f32::from(triangle[i].xy_position.y),
                    )
                };
                let (a, mut b, mut c) = (at(0), at(1), at(2));
                if (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) < 0. {
                    std::mem::swap(&mut b, &mut c);
                }
                builder.move_to(a.0, a.1);
                builder.line_to(b.0, b.1);
                builder.line_to(c.0, c.1);
                builder.close();
            }
            if let Some(path) = builder.finish() {
                let mut paint = tiny_skia::Paint::default();
                paint.set_color_rgba8(color[0], color[1], color[2], color[3]);
                paint.anti_alias = false;
                pixmap.fill_path(
                    &path,
                    &paint,
                    tiny_skia::FillRule::Winding,
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
        }
        for (head, hollow) in [
            (Arrowhead::Circle, false),
            (Arrowhead::CircleOutline, true),
            (Arrowhead::Triangle, false),
            (Arrowhead::TriangleOutline, true),
            (Arrowhead::Diamond, false),
            (Arrowhead::DiamondOutline, true),
        ] {
            let element = Element {
                content: Content::Stroke {
                    tool: Tool::Arrow,
                    points: vec![
                        Sample::new(InkPoint::new(40., 60.), None),
                        Sample::new(InkPoint::new(140., 60.), None),
                    ],
                    ink: None,
                },
                color: [200, 0, 0],
                width: 2.,
                fade: Fade::Off,
                created: 0.,
                appearance: Appearance {
                    seed: 42,
                    end_head: Some(head),
                    ..Default::default()
                },
            };
            let mut pixmap = tiny_skia::Pixmap::new(180, 120).unwrap();
            for body in stroke_paths(&element, 1.) {
                raster_mesh(&mut pixmap, &body, [200, 0, 0, 255]);
            }
            for cap in super::arrowhead_meshes(&element, 1.) {
                raster_mesh(
                    &mut pixmap,
                    &cap.path,
                    if cap.background {
                        [255, 255, 255, 255]
                    } else {
                        [200, 0, 0, 255]
                    },
                );
            }
            let pixel = pixmap.pixel(135, 60).unwrap();
            assert_eq!(
                (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()),
                if hollow {
                    (255, 255, 255, 255)
                } else {
                    (200, 0, 0, 255)
                },
                "{head:?}"
            );
        }
    }

    #[test]
    fn excalifont_text_raster_matches_the_bundled_glyph_outline() {
        use std::fmt::Write as _;
        struct Outline(String);
        impl ttf_parser::OutlineBuilder for Outline {
            fn move_to(&mut self, x: f32, y: f32) {
                write!(&mut self.0, "M{x} {y}").unwrap();
            }
            fn line_to(&mut self, x: f32, y: f32) {
                write!(&mut self.0, "L{x} {y}").unwrap();
            }
            fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
                write!(&mut self.0, "Q{x1} {y1} {x} {y}").unwrap();
            }
            fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
                write!(&mut self.0, "C{x1} {y1} {x2} {y2} {x} {y}").unwrap();
            }
            fn close(&mut self) {
                self.0.push('Z');
            }
        }
        let face = ttf_parser::Face::parse(crate::fonts::EXCALIFONT, 0).unwrap();
        let mut outline = Outline(String::new());
        face.outline_glyph(face.glyph_index('A').unwrap(), &mut outline)
            .unwrap();
        let font = crate::model::TextFont::Excalifont;
        let size = 40.;
        let baseline = 10. + size * font.baseline();
        let scale = size / face.units_per_em() as f32;
        let actual = super::text_svg_line("A", InkPoint::new(10., 10.), size, font, [200, 0, 0]);
        let expected = format!(
            "<path d=\"{}\" transform=\"translate(10 {baseline}) scale({scale} -{scale})\" fill=\"#c80000\"/>",
            outline.0
        );
        let render = |body| {
            crate::fonts::render_text_svg(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"80\" height=\"80\">{body}</svg>").as_bytes(),1.).unwrap()
        };
        let actual = render(actual);
        let expected = render(expected);
        let actual = actual.as_bytes(0).unwrap();
        let expected = expected.as_bytes(0).unwrap();
        assert!(actual.chunks_exact(4).any(|p| p[3] > 0));
        assert_eq!(actual.len(), expected.len());
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(*b) <= 1)
        );
    }

    #[test]
    #[allow(
        clippy::cast_sign_loss,
        reason = "Raster dimensions are validated positive before conversion."
    )]
    fn svg_image_renders_vector_source_instead_of_png_fallback_at_multiple_sizes() {
        let renderer = gpui::SvgRenderer::new(Arc::new(gpui::AssetRegistry::default()));
        let fallback = image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 255, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        fallback
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let source = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="5" height="10" fill="#ff0000"/><rect x="5" width="5" height="10" fill="#00ff00"/></svg>"##;
        for size in [20., 200.] {
            for flip_x in [false, true] {
                let body = super::image_svg(
                    InkPoint::new(0., 0.),
                    InkPoint::new(size, size),
                    png.get_ref(),
                    Some(source),
                    flip_x,
                    false,
                );
                let svg = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\">{body}</svg>"
                );
                let raster = renderer.render_single_frame(svg.as_bytes(), 1.).unwrap();
                let width = raster.size(0).width.0 as usize;
                let data = raster.as_bytes(0).unwrap();
                for (x, expected) in [
                    (
                        width / 4,
                        if flip_x {
                            [0, 255, 0, 255]
                        } else {
                            [0, 0, 255, 255]
                        },
                    ),
                    (
                        3 * width / 4,
                        if flip_x {
                            [0, 0, 255, 255]
                        } else {
                            [0, 255, 0, 255]
                        },
                    ),
                ] {
                    let offset = (width * (width / 2) + x) * 4;
                    assert_eq!(&data[offset..offset + 4], &expected);
                }
            }
        }
    }

    #[test]
    #[allow(
        clippy::cast_sign_loss,
        reason = "Raster dimensions are validated positive before conversion."
    )]
    fn image_flip_raster_preserves_all_four_pixel_quadrants() {
        let mut pixels = image::RgbaImage::new(20, 20);
        let colors = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 0, 255],
        ];
        for (x, y, pixel) in pixels.enumerate_pixels_mut() {
            *pixel = image::Rgba(colors[(x >= 10) as usize + 2 * (y >= 10) as usize]);
        }
        let mut png = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let renderer = gpui::SvgRenderer::new(Arc::new(gpui::AssetRegistry::default()));
        for (flip_x, flip_y) in [(false, false), (true, false), (false, true), (true, true)] {
            let body = super::image_svg(
                InkPoint::new(10., 20.),
                InkPoint::new(20., 20.),
                png.get_ref(),
                None,
                flip_x,
                flip_y,
            );
            let svg = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\" viewBox=\"10 20 20 20\">{body}</svg>"
            );
            let raster = renderer.render_single_frame(svg.as_bytes(), 1.).unwrap();
            let size = raster.size(0);
            let width = size.width.0 as usize;
            let height = size.height.0 as usize;
            let data = raster.as_bytes(0).unwrap();
            for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let offset = (((1 + 2 * y) * height / 4) * width + (1 + 2 * x) * width / 4) * 4;
                let expected = colors[(x ^ usize::from(flip_x)) + 2 * (y ^ usize::from(flip_y))];
                assert_eq!(
                    &data[offset..offset + 4],
                    &[expected[2], expected[1], expected[0], expected[3]],
                    "flip {flip_x} {flip_y} quadrant {x} {y}"
                );
            }
        }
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
