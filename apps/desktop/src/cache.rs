use crate::model::Element;
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

pub struct ElementCache<T> {
    entries: HashMap<usize, (Weak<Element>, T)>,
}
impl<T> Default for ElementCache<T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}
impl<T> ElementCache<T> {
    pub fn get(&mut self, element: &Arc<Element>, create: impl FnOnce(&Element) -> T) -> &T {
        let key = Arc::as_ptr(element) as usize;
        if self.entries.get(&key).is_some_and(|(owner, _)| {
            !owner
                .upgrade()
                .is_some_and(|owner| Arc::ptr_eq(&owner, element))
        }) {
            self.entries.remove(&key);
        }
        let entry = self
            .entries
            .entry(key)
            .or_insert_with(|| (Arc::downgrade(element), create(element)));
        &entry.1
    }
    pub fn prune(&mut self) {
        self.entries
            .retain(|_, (owner, _)| owner.strong_count() > 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Content, Fade, Point};
    #[test]
    fn completed_ink_reuses_geometry_but_edited_ink_does_not() {
        let mut cache = ElementCache::default();
        let mut element = Arc::new(Element {
            content: Content::Text {
                at: Point::default(),
                text: "test".into(),
                font_size: 12.0,
                bounds: Point::new(20.0, 12.0),
            },
            color: [255, 0, 0],
            width: 2.0,
            fade: Fade::Off,
            created: 0.0,
            appearance: Default::default(),
        });
        let first = cache.get(&element, |_| Arc::new(1)).clone();
        assert!(Arc::ptr_eq(
            &first,
            cache.get(&element, |_| panic!("unchanged ink rebuilt"))
        ));
        Arc::make_mut(&mut element).width = 4.0;
        assert_eq!(**cache.get(&element, |_| Arc::new(2)), 2);
        drop(element);
        cache.prune();
        assert!(cache.entries.is_empty());
    }
}
