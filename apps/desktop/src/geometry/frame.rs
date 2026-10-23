//! Individual-element frame membership rules from Excalidraw frame.ts.
use crate::model::{Element, Point};

pub fn outline_bounds(element: &Element) -> (Point, Point) {
    let mut min = Point::new(f32::INFINITY, f32::INFINITY);
    let mut max = Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
    for p in super::lasso::element_outlines(element)
        .into_iter()
        .flatten()
    {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
    }
    (min, max)
}
fn contains((min, max): (Point, Point), (a, b): (Point, Point)) -> bool {
    min.x - 0.0001 <= a.x && min.y - 0.0001 <= a.y && max.x + 0.0001 >= b.x && max.y + 0.0001 >= b.y
}
pub fn frame_contains(frame: &Element, child: &Element) -> bool {
    contains(outline_bounds(frame), outline_bounds(child))
}
/// New members must be entirely enclosed. Existing members remain while their
/// outline intersects the frame, or their bounds contain the entire frame.
pub fn resized_frame_member(frame: &Element, child: &Element, previous: bool) -> bool {
    if frame_contains(frame, child) {
        return true;
    }
    if !previous {
        return false;
    }
    if contains(outline_bounds(child), outline_bounds(frame)) {
        return true;
    }
    let frame = super::lasso::element_outlines(frame);
    let child = super::lasso::element_outlines(child);
    frame.iter().flat_map(|p| p.windows(2)).any(|a| {
        child
            .iter()
            .flat_map(|p| p.windows(2))
            .any(|b| super::segment_distance(a[0], a[1], b[0], b[1]) < 0.0001)
    })
}
