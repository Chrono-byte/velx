use gpui::{Bounds, Pixels};

/// One cache tracks every native input-region writer for this window.
/// Separate panel/root caches can mistake a stale empty region for the actual
/// panel region, leaving an invisible panel intercepting canvas input.
#[derive(Default)]
pub(super) struct InputRegionCache {
    applied: Option<(Vec<Bounds<Pixels>>, f32)>,
}
impl InputRegionCache {
    pub fn update(&mut self, regions: &[Bounds<Pixels>], scale: f32) -> bool {
        let state = (regions.to_vec(), scale);
        if self.applied.as_ref() == Some(&state) {
            return false;
        }
        self.applied = Some(state);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};
    #[test]
    fn closing_reopened_tool_panel_always_releases_native_input_region() {
        let mut cache = InputRegionCache::default();
        let bounds = Bounds::new(point(px(100.), px(100.)), size(px(350.), px(280.)));
        for cycle in 0..3 {
            assert!(cache.update(&[bounds], 1.), "open {cycle}");
            assert!(
                cache.update(&[], 1.),
                "close {cycle} must clear the real native input region"
            );
        }
    }
}
