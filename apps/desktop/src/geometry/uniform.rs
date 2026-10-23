//! Copyright (c) 2023 Excalidraw; MIT, see THIRD_PARTY_NOTICES.md.
use crate::model::{Point, Sample};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy)]
struct V(f64, f64);
impl V {
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1)
    }
    fn mul(self, s: f64) -> Self {
        Self(self.0 * s, self.1 * s)
    }
    fn mag(self) -> f64 {
        (self.0 * self.0 + self.1 * self.1).sqrt()
    }
    fn norm(self) -> Self {
        self.mul(1.0 / self.mag())
    }
    fn rot(self, a: f64) -> Self {
        Self(
            a.cos() * self.0 - a.sin() * self.1,
            a.sin() * self.0 + a.cos() * self.1,
        )
    }
    fn angle(self) -> f64 {
        self.1.atan2(self.0)
    }
}
fn normalized_angle(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}
fn arc(center: V, vector: V, start: f64, end: f64, step: f64) -> Vec<V> {
    let mut result = Vec::new();
    let mut theta = start;
    while theta <= end {
        result.push(center.add(vector.rot(theta)));
        theta += step;
    }
    result
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "Preserve the upstream outline algorithm for comparison; output points use f32 pixel precision."
)]
pub(super) fn outline(samples: &[Sample], radius: f64, precise: bool) -> Vec<Point> {
    let mut points: Vec<V> = Vec::new();
    let mut last_raw = None;
    for sample in samples {
        if last_raw == Some(sample.point) {
            continue;
        }
        last_raw = Some(sample.point);
        let raw = V(sample.point.x as f64, sample.point.y as f64);
        points.push(match points.last() {
            Some(prev) => prev.add(raw.sub(*prev).mul(if precise { 0.8 } else { 0.5 })),
            None => raw,
        });
    }
    mapped_outline(
        &points,
        &vec![radius; points.len()],
        &vec![radius; points.len()],
        false,
    )
}

/// Excalidraw laserTrails.ts: time and sample-count decay, eased to the fourth power.
#[allow(
    clippy::cast_precision_loss,
    reason = "Drawing coordinates and text layout use floating point pixel precision."
)]
pub fn laser_outline(samples: &[(Point, f64)], now: f64, zoom: f32) -> Vec<Point> {
    let mut points: Vec<V> = Vec::new();
    let mut times: Vec<f64> = Vec::new();
    let mut last_raw = None;
    for &(raw, time) in samples {
        if last_raw == Some(raw) {
            continue;
        }
        last_raw = Some(raw);
        let raw = V(raw.x as f64, raw.y as f64);
        points.push(match points.last() {
            Some(prev) => prev.add(raw.sub(*prev).mul(0.6)),
            None => raw,
        });
        times.push(times.last().map_or(time, |prev| prev + (time - prev) * 0.6));
    }
    let len = points.len();
    let ease = |t: f64| 1. - (1. - t).powi(4);
    let radius_at = |time: f64, i: usize| {
        let t = (1. - (now - time)).clamp(0., 1.);
        let l = (50. - (len - i).min(50) as f64) / 50.;
        2. / zoom as f64 * ease(t).min(ease(l))
    };
    let sizes: Vec<_> = times
        .iter()
        .enumerate()
        .map(|(i, time)| radius_at(*time, if len == 2 { 0 } else { i }))
        .collect();
    let caps: Vec<_> = times.iter().map(|time| radius_at(*time, 0)).collect();
    mapped_outline(&points, &sizes, &caps, true)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
fn mapped_outline(points: &[V], radii: &[f64], caps: &[f64], laser: bool) -> Vec<Point> {
    let len = points.len();
    let radius = radii.first().copied().unwrap_or(0.);
    let result = match points {
        [] => Vec::new(),
        [c] => {
            if radius < 0.5 {
                return Vec::new();
            }
            let mut result = arc(*c, V(radius, 0.0), 0.0, TAU, PI / 16.0);
            result.push(c.add(V(radius, 0.0)));
            result
        }
        [c, n] => {
            if radius < 0.5 {
                return Vec::new();
            }
            let end_radius = radii[1];
            if end_radius < 0.5 {
                return Vec::new();
            }
            let angle = n.sub(*c).angle() + FRAC_PI_2;
            let mut result = arc(*c, V(radius, 0.0), angle, PI + angle, PI / 16.0);
            result.extend(arc(
                *n,
                V(end_radius, 0.0),
                PI + angle,
                TAU + angle,
                PI / 16.0,
            ));
            result.push(result[0]);
            result
        }
        _ => {
            let mut forward = Vec::new();
            let mut backward = Vec::new();
            let mut speed = 0.0;
            let mut visible_start = 0;
            for (index, triplet) in points.windows(3).enumerate() {
                let radius = radii[index + 1];
                if radius == 0. {
                    visible_start = index + 2;
                    continue;
                }
                let [p, c, n] = [triplet[0], triplet[1], triplet[2]];
                speed += (p.sub(c).mag() - speed) * 0.2;
                let pc = p.sub(c).norm();
                let nc = n.sub(c).norm();
                let p1pc = pc.rot(FRAC_PI_2);
                let p2pc = pc.rot(-FRAC_PI_2);
                let p1nc = nc.rot(FRAC_PI_2);
                let p2nc = nc.rot(-FRAC_PI_2);
                let ft = p1pc.add(p2nc);
                let bt = p2pc.add(p1nc);
                let a_pc = c.add((if ft.mag() == 0.0 { pc } else { ft.norm() }).mul(radius));
                let a_nc = c.add((if bt.mag() == 0.0 { nc } else { bt.norm() }).mul(radius));
                let angle = normalized_angle(n.sub(c).angle() - p.sub(c).angle());
                let threshold = 75.0 / 180.0 * PI * if speed > 35.0 { 0.5 } else { 1.0 };
                if angle.abs() < threshold {
                    let turn = normalized_angle(PI - angle).abs();
                    if turn == 0.0 {
                        continue;
                    }
                    if angle < 0.0 {
                        backward.extend([c.add(p2pc.mul(radius)), a_nc]);
                        forward.extend(arc(c, p1pc.mul(radius), 0.0, turn, turn / 4.0));
                        let mut theta = turn;
                        while theta >= 0.0 {
                            backward.push(c.add(p1pc.mul(radius).rot(theta)));
                            theta -= turn / 4.0;
                        }
                        backward.extend([a_nc, c.add(p1nc.mul(radius))]);
                    } else {
                        forward.extend([c.add(p1pc.mul(radius)), a_pc]);
                        let mut theta = 0.0;
                        while theta <= turn {
                            backward.push(c.add(p1pc.mul(-radius).rot(-theta)));
                            theta += turn / 4.0;
                        }
                        let mut theta = turn;
                        while theta >= 0.0 {
                            forward.push(c.add(p1pc.mul(-radius).rot(-theta)));
                            theta -= turn / 4.0;
                        }
                        forward.extend([a_pc, c.add(p2nc.mul(radius))]);
                    }
                } else {
                    forward.push(a_pc);
                    backward.push(a_nc);
                }
            }
            if visible_start >= len - 2 {
                return Vec::new();
            }
            let first = points[visible_start];
            let second = points[visible_start + 1];
            let penultimate = points[len - 2];
            let ultimate = points[len - 1];
            let start_dir = second.sub(first).norm().rot(-FRAC_PI_2);
            let end_dir = penultimate.sub(ultimate).norm().rot(FRAC_PI_2);
            let radius = if laser { caps[visible_start] } else { radius };
            let mut start = if radius > if laser { 0.1 } else { 1.0 } {
                let mut cap = Vec::new();
                let mut theta = 0.0;
                while theta <= PI {
                    cap.push(first.add(start_dir.mul(radius).rot(-theta)));
                    theta += PI / 16.0;
                }
                cap.push(first.add(start_dir.mul(-radius)));
                cap.reverse();
                cap
            } else {
                vec![first]
            };
            let radius = radii[len - 2];
            let mut end = Vec::new();
            let mut theta = 0.0;
            while theta <= PI * 3.0 {
                end.push(ultimate.add(end_dir.mul(-radius).rot(-theta)));
                theta += PI / 16.0;
            }
            let closing = start[0];
            start.extend(forward);
            start.extend(end.into_iter().rev());
            start.extend(backward.into_iter().rev());
            start.push(closing);
            start
        }
    };
    result
        .into_iter()
        .map(|v| Point::new(v.0 as f32, v.1 as f32))
        .collect()
}
