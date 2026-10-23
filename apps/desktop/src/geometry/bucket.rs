//! Segment arrangement for enclosed-region paint. The upstream tool uses
//! bounded planar faces, six-pixel gap bridges, and keyhole contours for islands.
use super::{polygon_contains, segment_distance};
use crate::model::Point;

fn cross(a: Point, b: Point) -> f32 {
    a.x * b.y - a.y * b.x
}
fn sub(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}
fn at(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}
fn signed_area(points: &[Point]) -> f32 {
    (0..points.len())
        .map(|i| cross(points[i], points[(i + 1) % points.len()]))
        .sum::<f32>()
        / 2.
}

#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "Keep the drawing interaction state transitions together. Keep the drawing interaction sequence together in execution order."
)]
pub fn bucket_polygon(mut segments: Vec<(Point, Point)>, click: Point) -> Option<Vec<Point>> {
    segments.retain(|(a, b)| a.finite() && b.finite() && a.distance(*b) > 0.001);
    if segments.len() > 2048 {
        return None;
    }
    // Bridge loose endpoints without moving the source strokes.
    let mut loose = Vec::new();
    for &(a, b) in &segments {
        for p in [a, b] {
            let count = segments
                .iter()
                .filter(|(x, y)| p.distance(*x) < 0.01 || p.distance(*y) < 0.01)
                .count();
            if count == 1 && !loose.iter().any(|q: &Point| p.distance(*q) < 0.01) {
                loose.push(p);
            }
        }
    }
    for (i, a) in loose.iter().enumerate() {
        for b in &loose[i + 1..] {
            if a.distance(*b) <= 6. {
                segments.push((*a, *b));
            }
        }
    }
    let mut cuts = vec![vec![0., 1.]; segments.len()];
    for i in 0..segments.len() {
        for j in i + 1..segments.len() {
            let (a, b) = segments[i];
            let (c, d) = segments[j];
            let r = sub(b, a);
            let s = sub(d, c);
            let denom = cross(r, s);
            if denom.abs() < 0.00001 {
                continue;
            }
            let t = cross(sub(c, a), s) / denom;
            let u = cross(sub(c, a), r) / denom;
            if (-0.0001..=1.0001).contains(&t) && (-0.0001..=1.0001).contains(&u) {
                cuts[i].push(t.clamp(0., 1.));
                cuts[j].push(u.clamp(0., 1.));
            }
        }
    }
    let mut nodes: Vec<Point> = Vec::new();
    let mut edges: Vec<Vec<usize>> = Vec::new();
    fn node(nodes: &mut Vec<Point>, edges: &mut Vec<Vec<usize>>, p: Point) -> usize {
        if let Some(i) = nodes.iter().position(|q| q.distance(p) < 0.01) {
            return i;
        }
        nodes.push(p);
        edges.push(Vec::new());
        nodes.len() - 1
    }
    for ((a, b), mut cut) in segments.into_iter().zip(cuts) {
        cut.sort_by(f32::total_cmp);
        cut.dedup_by(|a, b| (*a - *b).abs() < 0.00001);
        for pair in cut.windows(2) {
            let from = node(&mut nodes, &mut edges, at(a, b, pair[0]));
            let to = node(&mut nodes, &mut edges, at(a, b, pair[1]));
            if from != to && !edges[from].contains(&to) {
                edges[from].push(to);
                edges[to].push(from);
            }
        }
    }
    for (i, edge) in edges.iter_mut().enumerate() {
        edge.sort_by(|a, b| {
            let a = sub(nodes[*a], nodes[i]);
            let b = sub(nodes[*b], nodes[i]);
            a.y.atan2(a.x).total_cmp(&b.y.atan2(b.x))
        });
    }
    let mut visited = std::collections::HashSet::new();
    let mut faces = Vec::new();
    for start in 0..nodes.len() {
        for &next in &edges[start] {
            if visited.contains(&(start, next)) {
                continue;
            }
            let mut ring = Vec::new();
            let (mut a, mut b) = (start, next);
            let mut closed = false;
            for _ in 0..nodes.len() * 4 {
                if !visited.insert((a, b)) {
                    break;
                }
                ring.push(nodes[a]);
                let index = edges[b].iter().position(|n| *n == a)?;
                let c = edges[b][(index + edges[b].len() - 1) % edges[b].len()];
                a = b;
                b = c;
                if (a, b) == (start, next) {
                    closed = true;
                    break;
                }
            }
            if closed && ring.len() >= 3 && signed_area(&ring) > 0.01 {
                faces.push(ring);
            }
        }
    }
    let candidate = faces
        .iter()
        .enumerate()
        .filter(|(_, p)| polygon_contains(p, click))
        .min_by(|(_, a), (_, b)| signed_area(a).total_cmp(&signed_area(b)))
        .map(|(i, _)| i)?;
    let mut ring = faces[candidate].clone();
    // Interior disconnected components are islands, never solid painted areas.
    let holes: Vec<_> = faces
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            *i != candidate
                && !polygon_contains(p, click)
                && p.iter().all(|point| polygon_contains(&ring, *point))
        })
        .map(|(_, p)| p.clone())
        .collect();
    let mut holes: Vec<_> = holes
        .iter()
        .filter(|hole| {
            !holes.iter().any(|other| {
                signed_area(other) > signed_area(hole) && polygon_contains(other, hole[0])
            })
        })
        .cloned()
        .collect();
    holes.sort_by(|a, b| signed_area(b).total_cmp(&signed_area(a)));
    for hole in holes {
        let mut closest = (0, 0, f32::INFINITY);
        for (i, a) in ring.iter().enumerate() {
            for (j, b) in hole.iter().enumerate() {
                let d = a.distance(*b);
                let clear = faces
                    .iter()
                    .flat_map(|p| (0..p.len()).map(move |k| (p[k], p[(k + 1) % p.len()])))
                    .all(|(x, y)| {
                        a.distance(x) < 0.01
                            || a.distance(y) < 0.01
                            || b.distance(x) < 0.01
                            || b.distance(y) < 0.01
                            || segment_distance(*a, *b, x, y) > 0.001
                    });
                if d < closest.2 && clear {
                    closest = (i, j, d);
                }
            }
        }
        if !closest.2.is_finite() {
            return None;
        }
        let (outer, inner, _) = closest;
        let mut path = vec![ring[outer], hole[inner]];
        for k in 1..hole.len() {
            path.push(hole[(inner + hole.len() - k) % hole.len()]);
        }
        path.extend([hole[inner], ring[outer]]);
        ring.splice(outer..=outer, path);
    }
    ring.push(ring[0]);
    Some(ring)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn square(x: f32, y: f32, size: f32) -> Vec<(Point, Point)> {
        let p = [
            Point::new(x, y),
            Point::new(x + size, y),
            Point::new(x + size, y + size),
            Point::new(x, y + size),
            Point::new(x, y),
        ];
        p.windows(2).map(|p| (p[0], p[1])).collect()
    }
    #[test]
    fn intersections_split_regions_and_islands_remain_unpainted() {
        let mut segments = square(0., 0., 100.);
        segments.push((Point::new(50., 0.), Point::new(50., 100.)));
        let region = bucket_polygon(segments, Point::new(20., 20.)).unwrap();
        assert!(polygon_contains(&region, Point::new(20., 20.)));
        assert!(!polygon_contains(&region, Point::new(80., 20.)));
        let mut segments = square(0., 0., 100.);
        segments.extend(square(40., 40., 20.));
        let region = bucket_polygon(segments, Point::new(10., 10.)).unwrap();
        assert!(polygon_contains(&region, Point::new(10., 10.)));
        assert!(!polygon_contains(&region, Point::new(50., 50.)));
    }
}
