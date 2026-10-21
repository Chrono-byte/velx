//! CPU drawing diagnostics. Run explicitly with:
//! cargo run --release --locked --example profile_drawing
#[cfg(not(test))]
#[allow(dead_code)]
mod drawing {
    // Profile the actual private renderer without adding profiling APIs to the app.
    include!("../src/render.rs");
    use epic_pen_rs::model::{Fade, InkOptions};
    use std::sync::Arc;

    pub fn run() {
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
                points: vec![Sample::new(InkPoint::new(50., 50.), None)],
            },
            color: [255, 0, 0],
            width: 40.,
            fade: Fade::Off,
            created: 0.,
        })
    }
}

fn main() {
    #[cfg(not(test))]
    drawing::run();
}
