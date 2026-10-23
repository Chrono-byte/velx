//! CPU drawing diagnostics. Run explicitly with:
//! cargo test --release --locked -- --ignored --nocapture profile_drawing
//!
//! Ported from examples/profile_drawing.rs when the crate became bin-only:
//! profiling now exercises the real `render` module instead of include!'ing it.

mod drawing {
    use crate::model::{
        Content, Element, Fade, InkOptions, Point as InkPoint, Sample, Tool,
    };
    use crate::render::StrokeSections;
    use std::{hint::black_box, time::Instant};

    pub fn run() {
        for (tool, pressure) in
            [(Tool::Pen, false), (Tool::Pen, true), (Tool::Highlighter, false)]
        {
            for count in [64, 256, 1024, 4096] {
                let mut element = (*ink(tool)).clone();
                element.width = 8.;
                let Content::Stroke {
                    points,
                    ink,
                    ..
                } = &mut element.content
                else {
                    unreachable!()
                };
                *ink = (tool == Tool::Pen)
                    .then(|| InkOptions::new(pressure, None));
                *points = (0..count)
                    .map(|i| {
                        let t = i as f32 * 0.035;
                        Sample::new(
                            InkPoint::new(
                                600. + 400. * t.sin(),
                                400. + 250. * (t * 1.3).sin(),
                            ),
                            None,
                        )
                    })
                    .collect();
                let start = Instant::now();
                black_box(crate::geometry::stroke_geometry(
                    points,
                    element.width,
                    tool == Tool::Highlighter,
                    *ink,
                ));
                let outline_ms = start.elapsed().as_secs_f64() * 1000.;
                let start = Instant::now();
                let paths = black_box(crate::render::stroke_paths(
                    black_box(&element),
                    1.5,
                ));
                let build_ms = start.elapsed().as_secs_f64() * 1000.;
                let mut sections = StrokeSections::default();
                sections.paths(&element, 1.5);
                let mut extended = element.clone();
                let Content::Stroke {
                    points,
                    ..
                } = &mut extended.content
                else {
                    unreachable!()
                };
                points.push(Sample::new(InkPoint::new(600., 400.), None));
                let start = Instant::now();
                black_box(sections.paths(&extended, 1.5));
                let extend_ms = start.elapsed().as_secs_f64() * 1000.;
                let element = std::sync::Arc::new(element);
                let mut cache = crate::render::RenderCache::default();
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

    fn ink(tool: Tool) -> std::sync::Arc<Element> {
        std::sync::Arc::new(Element {
            content: Content::Stroke {
                ink: None,
                tool,
                points: vec![Sample::new(InkPoint::new(50., 50.), None)],
            },
            color: [255, 0, 0],
            width: 40.,
            fade: Fade::Off,
            created: 0.,
        })
    }
}

#[test]
#[ignore = "manual CPU profiling"]
fn profile_drawing() {
    drawing::run();
}
