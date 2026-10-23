//! Adapted from perfect_freehand 0.1.1 (MIT); see THIRD_PARTY_NOTICES.md.
use perfect_freehand::get_stroke_radius;
use perfect_freehand::types::{StrokeOptions, StrokePoint, TaperType};
use perfect_freehand::vec::{
    add, dist2, dpr, lrp, mul, neg, per, prj, rot_around, sub, uni,
};
use std::f64::consts::PI;
const RATE_OF_PRESSURE_CHANGE: f64 = 0.275;
const FIXED_PI: f64 = PI + 0.0001;
#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "Preserve the upstream outline algorithm for comparison; output points use f32 pixel precision."
)]
pub(super) fn outline(
    points: &[StrokePoint],
    options: &StrokeOptions,
) -> Vec<[f64; 2]> {
    let size = options.size.unwrap_or(16.0);
    let smoothing = options.smoothing.unwrap_or(0.5);
    let thinning = options.thinning.unwrap_or(0.5);
    let simulate_pressure = options.simulate_pressure.unwrap_or(true);
    let easing_fn = options.easing.unwrap_or(|t| t);
    let start_options = options.start.clone().unwrap_or_default();
    let end_options = options.end.clone().unwrap_or_default();
    let is_complete = options.last.unwrap_or(false);
    let cap_start = start_options.cap.unwrap_or(true);
    let taper_start_ease = start_options.easing.unwrap_or(|t| t * (2.0 - t));
    let cap_end = end_options.cap.unwrap_or(true);
    let taper_end_ease = end_options.easing.unwrap_or(|t| {
        let t = t - 1.0;
        t * t * t + 1.0
    });
    if points.is_empty() || size <= 0.0 {
        return vec![];
    }
    let Some(last) = points.last() else {
        return Vec::new();
    };
    let total_length = last.running_length;
    let taper_start = match start_options.taper {
        Some(TaperType::Bool(false)) => 0.0,
        Some(TaperType::Bool(true)) => f64::max(size, total_length),
        Some(TaperType::Number(v)) => v,
        None => 0.0,
    };
    let taper_end = match end_options.taper {
        Some(TaperType::Bool(false)) => 0.0,
        Some(TaperType::Bool(true)) => f64::max(size, total_length),
        Some(TaperType::Number(v)) => v,
        None => 0.0,
    };
    let min_distance = (size * smoothing).powi(2);
    let mut left_pts: Vec<[f64; 2]> = Vec::new();
    let mut right_pts: Vec<[f64; 2]> = Vec::new();
    let mut prev_pressure =
        points.iter().take(10).fold(points[0].pressure, |acc, curr| {
            let mut pressure = curr.pressure;
            if simulate_pressure {
                let sp = f64::min(1.0, curr.distance / size);
                let rp = f64::min(1.0, 1.0 - sp);
                pressure = f64::min(
                    1.0,
                    acc + (rp - acc) * (sp * RATE_OF_PRESSURE_CHANGE),
                );
            }
            (acc + pressure) / 2.0
        });
    let mut radius =
        get_stroke_radius(size, thinning, last.pressure, Some(easing_fn));
    let mut first_radius: Option<f64> = None;
    let mut prev_vector = points[0].vector;
    let mut pl = points[0].point;
    let mut pr = pl;
    let mut tl = pl;
    let mut tr = pr;
    let mut is_prev_point_sharp_corner = false;
    for i in 0..points.len() {
        let mut pressure = points[i].pressure;
        let point = points[i].point;
        let vector = points[i].vector;
        let distance = points[i].distance;
        let running_length = points[i].running_length;
        if i < points.len() - 1 && total_length - running_length < 3.0 {
            continue;
        }
        if thinning > 0.0 {
            if simulate_pressure {
                let sp = f64::min(1.0, (distance) / size);
                let rp = f64::min(1.0, 1.0 - sp);
                pressure = f64::min(
                    1.0,
                    prev_pressure
                        + (rp - prev_pressure) * (sp * RATE_OF_PRESSURE_CHANGE),
                );
            }
            radius =
                get_stroke_radius(size, thinning, pressure, Some(easing_fn));
        } else {
            radius = size / 2.0;
        }
        if first_radius.is_none() {
            first_radius = Some(radius);
        }
        let ts = if running_length < taper_start {
            taper_start_ease(running_length / taper_start)
        } else {
            1.0
        };
        let te = if total_length - running_length < taper_end {
            taper_end_ease((total_length - running_length) / taper_end)
        } else {
            1.0
        };
        radius = f64::max(0.01, radius * f64::min(ts, te));
        let next_vector = if i < points.len() - 1 {
            points[i + 1].vector
        } else {
            points[i].vector
        };
        let next_dpr = if i < points.len() - 1 {
            dpr(vector, next_vector)
        } else {
            1.0
        };
        let prev_dpr = dpr(vector, prev_vector);
        let is_point_sharp_corner =
            prev_dpr < 0.0 && !is_prev_point_sharp_corner;
        let is_next_point_sharp_corner = next_dpr < 0.0;
        if is_point_sharp_corner || is_next_point_sharp_corner {
            let offset = mul(per(prev_vector), radius);
            for i in 0..=13 {
                let t = i as f64 / 13.0;
                tl = rot_around(sub(point, offset), point, FIXED_PI * t);
                left_pts.push(tl);
                tr = rot_around(add(point, offset), point, FIXED_PI * -t);
                right_pts.push(tr);
            }
            pl = tl;
            pr = tr;
            if is_next_point_sharp_corner {
                is_prev_point_sharp_corner = true;
            }
            continue;
        }
        is_prev_point_sharp_corner = false;
        if i == points.len() - 1 {
            let offset = mul(per(vector), radius);
            left_pts.push(sub(point, offset));
            right_pts.push(add(point, offset));
            continue;
        }
        let offset = mul(per(lrp(next_vector, vector, next_dpr)), radius);
        tl = sub(point, offset);
        if i <= 1 || dist2(pl, tl) > min_distance {
            left_pts.push(tl);
            pl = tl;
        }
        tr = add(point, offset);
        if i <= 1 || dist2(pr, tr) > min_distance {
            right_pts.push(tr);
            pr = tr;
        }
        prev_pressure = pressure;
        prev_vector = vector;
    }
    let first_point = points[0].point;
    let last_point = if points.len() > 1 {
        last.point
    } else {
        add(points[0].point, [1.0, 1.0])
    };
    let mut start_cap: Vec<[f64; 2]> = Vec::new();
    let mut end_cap: Vec<[f64; 2]> = Vec::new();
    if points.len() == 1 {
        if !(taper_start > 0.0 || taper_end > 0.0) || is_complete {
            let start = prj(
                first_point,
                uni(per(sub(first_point, last_point))),
                -(first_radius.unwrap_or(radius)),
            );
            let mut dot_pts: Vec<[f64; 2]> = Vec::new();
            for i in 1..=13 {
                let t = i as f64 / 13.0;
                dot_pts.push(rot_around(
                    start,
                    first_point,
                    FIXED_PI * 2.0 * t,
                ));
            }
            return dot_pts;
        }
    } else {
        if taper_start > 0.0 || (taper_end > 0.0 && points.len() == 1) {
        } else if cap_start {
            for i in 1..=13 {
                let t = i as f64 / 13.0;
                let pt = rot_around(right_pts[0], first_point, FIXED_PI * t);
                start_cap.push(pt);
            }
        } else {
            let corners_vector = sub(left_pts[0], right_pts[0]);
            let offset_a = mul(corners_vector, 0.5);
            let offset_b = mul(corners_vector, 0.51);
            start_cap.push(sub(first_point, offset_a));
            start_cap.push(sub(first_point, offset_b));
            start_cap.push(add(first_point, offset_b));
            start_cap.push(add(first_point, offset_a));
        }
        let direction = per(neg(last.vector));
        if taper_end > 0.0 || (taper_start > 0.0 && points.len() == 1) {
            end_cap.push(last_point);
        } else if cap_end {
            let start = prj(last_point, direction, radius);
            for i in 1..=29 {
                let t = i as f64 / 29.0;
                end_cap.push(rot_around(start, last_point, FIXED_PI * 3.0 * t));
            }
        } else {
            end_cap.push(add(last_point, mul(direction, radius)));
            end_cap.push(add(last_point, mul(direction, radius * 0.99)));
            end_cap.push(sub(last_point, mul(direction, radius * 0.99)));
            end_cap.push(sub(last_point, mul(direction, radius)));
        }
    }
    let mut result = Vec::new();
    result.extend(left_pts);
    result.extend(end_cap);
    right_pts.reverse();
    result.extend(right_pts);
    result.extend(start_cap);
    result
}
