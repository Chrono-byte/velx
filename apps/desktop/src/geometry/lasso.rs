//! Lasso containment follows Excalidraw's nonzero winding and outline tests.
use crate::{
    engine::Engine,
    model::{Content, Element, Point, Tool},
};

const PRECISION: f64 = 0.0001;
fn cross(a: Point, b: Point, p: Point) -> f64 {
    (b.x as f64 - a.x as f64) * (p.y as f64 - a.y as f64)
        - (p.x as f64 - a.x as f64) * (b.y as f64 - a.y as f64)
}
fn edges(polygon: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    polygon
        .iter()
        .copied()
        .zip(polygon.iter().copied().cycle().skip(1))
        .take(polygon.len())
}
fn includes(polygon: &[Point], p: Point) -> bool {
    let mut winding = 0;
    for (a, b) in edges(polygon) {
        if super::point_segment_distance(p, a, b) as f64 <= PRECISION {
            return true;
        }
        let side = cross(a, b, p);
        if a.y <= p.y && b.y > p.y && side > 0. {
            winding += 1;
        } else if a.y > p.y && b.y <= p.y && side < 0. {
            winding -= 1;
        }
    }
    winding != 0
}
/// Test the entire segment, including intervals between boundary intersections.
/// Shared edges and touches are contained; crossing into a concave notch is not.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
fn contains_segment(polygon: &[Point], a: Point, b: Point) -> bool {
    if !includes(polygon, a) || !includes(polygon, b) {
        return false;
    }
    let mut cuts = vec![0., 1.];
    let dx = b.x as f64 - a.x as f64;
    let dy = b.y as f64 - a.y as f64;
    for (c, d) in edges(polygon) {
        let ex = d.x as f64 - c.x as f64;
        let ey = d.y as f64 - c.y as f64;
        let denom = dx * ey - dy * ex;
        if denom.abs() < 1e-12 {
            continue;
        }
        let cx = c.x as f64 - a.x as f64;
        let cy = c.y as f64 - a.y as f64;
        let t = (cx * ey - cy * ex) / denom;
        let u = (cx * dy - cy * dx) / denom;
        if (0. ..=1.).contains(&t) && (0. ..=1.).contains(&u) {
            cuts.push(t);
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.windows(2).all(|ts| {
        let t = (ts[0] + ts[1]) / 2.;
        includes(
            polygon,
            Point::new((a.x as f64 + dx * t) as f32, (a.y as f64 + dy * t) as f32),
        )
    })
}
pub(super) fn element_outlines(element: &Element) -> Vec<Vec<Point>> {
    let center = element.center();
    let outlines = if let Some(outline) = super::rounded_outline(element) {
        vec![outline]
    } else {
        match &element.content {
            Content::Stroke {
                tool: Tool::Arrow | Tool::Line,
                points,
                ..
            } => vec![points.iter().map(|p| p.point).collect()],
            Content::Stroke { tool, points, .. } => super::paths(*tool, points, element.width),
            Content::Text { at, bounds, .. } | Content::Image { at, bounds, .. } => vec![vec![
                *at,
                Point::new(at.x + bounds.x, at.y),
                Point::new(at.x + bounds.x, at.y + bounds.y),
                Point::new(at.x, at.y + bounds.y),
                *at,
            ]],
        }
    };
    if let Some(curves) = super::selection_curve::linear_outlines(element) {
        return curves;
    }
    outlines
        .into_iter()
        .map(|outline| {
            outline
                .into_iter()
                .map(|p| p.rotate(center, element.appearance.angle))
                .collect()
        })
        .collect()
}

pub fn lasso_contains(element: &Element, polygon: &[Point], clip: Option<(Point, Point)>) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let outlines = element_outlines(element);
    let mut segments = Vec::new();
    let mut has_outline = false;
    for outline in &outlines {
        for pair in outline.windows(2) {
            if pair[0] == pair[1] {
                continue;
            }
            has_outline = true;
            if let Some((a, b)) = clip.map_or(Some((pair[0], pair[1])), |bounds| {
                crate::engine::clip_segment(pair[0], pair[1], bounds, 0.)
            }) {
                segments.push((a, b));
            }
        }
    }
    if segments.is_empty() {
        // An actual dot has no outline; fully clipped elements stay unselected.
        if has_outline {
            return false;
        }
        let (mut min, mut max) = Engine::element_bounds(element);
        if let Some((lo, hi)) = clip {
            min.x = min.x.max(lo.x);
            min.y = min.y.max(lo.y);
            max.x = max.x.min(hi.x);
            max.y = max.y.min(hi.y);
            if min.x > max.x || min.y > max.y {
                return false;
            }
        }
        return [min, Point::new(max.x, min.y), max, Point::new(min.x, max.y)]
            .iter()
            .all(|p| includes(polygon, *p));
    }
    segments
        .into_iter()
        .all(|(a, b)| contains_segment(polygon, a, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn points(p: &[[f32; 2]]) -> Vec<Point> {
        p.iter().map(|p| Point::new(p[0], p[1])).collect()
    }
    #[test]
    fn enclosure_matches_upstream_nonzero_winding_and_boundary_cases() {
        #[derive(serde::Deserialize)]
        struct Case {
            polygon: Vec<[f32; 2]>,
            point: [f32; 2],
            inside: bool,
        }
        #[derive(serde::Deserialize)]
        struct Reference {
            revision: String,
            cases: Vec<Case>,
        }
        let reference: Reference =
            serde_json::from_str(include_str!("../tests/fixtures/excalidraw-lasso.json")).unwrap();
        assert_eq!(
            reference.revision,
            "b7de45e88111f5680ae4bb3c3f3541c7d3b279fe"
        );
        assert_eq!(reference.cases.len(), 507);
        for case in reference.cases {
            assert_eq!(
                includes(
                    &points(&case.polygon),
                    Point::new(case.point[0], case.point[1])
                ),
                case.inside,
                "{:?} {:?}",
                case.polygon,
                case.point
            );
        }
    }
    #[test]
    fn diamond_outline_and_frame_clipping_determine_containment() {
        use crate::model::{Appearance, Fade, Sample};
        let element = Element {
            content: Content::Stroke {
                tool: Tool::Diamond,
                points: points(&[[20., 20.], [80., 80.]])
                    .into_iter()
                    .map(|p| Sample::new(p, None))
                    .collect(),
                ink: None,
            },
            color: [0, 0, 0],
            width: 2.,
            fade: Fade::Off,
            created: 0.,
            appearance: Appearance::default(),
        };
        let lasso = points(&[[51., 18.], [82., 51.], [51., 82.], [18., 51.]]);
        assert!(lasso_contains(&element, &lasso, None));
        let rect = Element {
            content: Content::Stroke {
                tool: Tool::Rectangle,
                points: points(&[[0., 20.], [100., 80.]])
                    .into_iter()
                    .map(|p| Sample::new(p, None))
                    .collect(),
                ink: None,
            },
            ..element
        };
        let lasso = points(&[[39., 19.], [61., 19.], [61., 81.], [39., 81.]]);
        assert!(!lasso_contains(&rect, &lasso, None));
        assert!(lasso_contains(
            &rect,
            &lasso,
            Some((Point::new(40., 0.), Point::new(60., 100.)))
        ));
    }
    #[test]
    fn curved_shaft_bulge_is_not_replaced_by_its_vertex_polyline() {
        use crate::model::{Appearance, Fade, Sample};
        let element = Element {
            content: Content::Stroke {
                tool: Tool::Arrow,
                points: points(&[[0., 0.], [45., 80.], [100., 60.]])
                    .into_iter()
                    .map(|p| Sample::new(p, None))
                    .collect(),
                ink: None,
            },
            color: [0, 0, 0],
            width: 4.,
            fade: Fade::Off,
            created: 0.,
            appearance: Appearance {
                seed: 78,
                roughness: 2.,
                rounded: true,
                ..Default::default()
            },
        };
        let tight = points(&[[-10., -10.], [110., -10.], [110., 81.], [-10., 81.]]);
        assert!(!lasso_contains(&element, &tight, None));
        let wide = points(&[[-10., -10.], [110., -10.], [110., 90.], [-10., 90.]]);
        assert!(lasso_contains(&element, &wide, None));
    }
    #[test]
    fn concave_notch_rejects_segment_even_with_both_endpoints_inside() {
        let polygon = points(&[
            [0., 0.],
            [4., 0.],
            [5., 8.],
            [6., 0.],
            [10., 0.],
            [10., 10.],
            [0., 10.],
        ]);
        assert!(includes(&polygon, Point::new(2., 2.)));
        assert!(includes(&polygon, Point::new(8., 2.)));
        assert!(!contains_segment(
            &polygon,
            Point::new(2., 2.),
            Point::new(8., 2.)
        ));
        assert!(contains_segment(
            &polygon,
            Point::new(2., 9.),
            Point::new(8., 9.)
        ));
    }
    #[test]
    fn doubled_winding_and_boundary_are_contained() {
        let polygon = points(&[
            [0., 0.],
            [10., 0.],
            [10., 10.],
            [0., 10.],
            [0., 0.],
            [10., 0.],
            [10., 10.],
            [0., 10.],
        ]);
        assert!(includes(&polygon, Point::new(5., 5.)));
        assert!(contains_segment(
            &polygon,
            Point::new(0., 0.),
            Point::new(10., 0.)
        ));
    }
}
