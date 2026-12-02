//! App-wide shared state: typed values the application, its views, and its
//! extensions read and write through one container.
//!
//! A [`AppState`] is a type-keyed slot map: one value per type, stored and
//! retrieved by that type, with a version counter that bumps on every
//! successful mutation so the application can tell whether anything
//! changed since the last frame it looked.
//!
//! ```
//! use faseela_ui::state::AppState;
//!
//! #[derive(Clone, Debug, PartialEq)]
//! struct Selection {
//!     open_note: usize,
//! }
//!
//! let mut state = AppState::new();
//! assert_eq!(state.version(), 0);
//! assert_eq!(state.get::<Selection>(), None);
//!
//! state.set(Selection { open_note: 3 });
//! assert_eq!(state.get(), Some(Selection { open_note: 3 }));
//! assert_eq!(state.version(), 1);
//!
//! state.update::<Selection>(|selection| selection.open_note = 4);
//! assert_eq!(state.get_ref::<Selection>().unwrap().open_note, 4);
//! assert!(state.changed_since(1));
//! ```
//!
//! The state is global to the application, not a process global: the
//! application owns one instance and shares it with views and extensions
//! through the [`AppContext`](crate::context::AppContext). That keeps it
//! testable (a fresh state per test) and keeps two applications in one
//! process independent. It complements the [`Store`](crate::store::Store):
//! the store is persisted string data, the state is live typed values.
//! There is deliberately no subscription list: the version counter is the
//! whole change signal, and anything that needs to react reads the state
//! when it renders.

use std::any::{Any, TypeId};
use std::collections::HashMap;

/// One typed value per type, shared across the application.
///
/// Values must be `'static` (no borrowed data). Retrieving a value clones
/// it ([`AppState::get`]) or borrows it ([`AppState::get_ref`]).
#[derive(Default)]
pub struct AppState {
    values: HashMap<TypeId, Box<dyn Any>>,
    version: u64,
}

impl AppState {
    /// An empty state at version 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Store `value` as the value of its type, replacing any previous one
    /// of the same type. Bumps the version.
    pub fn set<T: 'static>(&mut self, value: T) {
        self.values.insert(TypeId::of::<T>(), Box::new(value));
        self.version += 1;
    }

    /// A clone of the value of type `T`, or `None` when none was stored.
    pub fn get<T: Clone + 'static>(&self) -> Option<T> {
        self.get_ref().cloned()
    }

    /// A borrow of the value of type `T`, or `None` when none was stored.
    pub fn get_ref<T: 'static>(&self) -> Option<&T> {
        self.values
            .get(&TypeId::of::<T>())
            .and_then(|value| value.downcast_ref())
    }

    /// Run `f` on the stored value of type `T`. Returns whether a value
    /// was present (and so whether the version bumped).
    pub fn update<T: 'static>(&mut self, f: impl FnOnce(&mut T)) -> bool {
        let Some(value) = self
            .values
            .get_mut(&TypeId::of::<T>())
            .and_then(|value| value.downcast_mut())
        else {
            return false;
        };
        f(value);
        self.version += 1;
        true
    }

    /// Take the value of type `T` out of the state, leaving its slot empty.
    /// Returns whether a value was present (and so whether the version
    /// bumped).
    pub fn take<T: 'static>(&mut self) -> Option<T> {
        let value = self
            .values
            .remove(&TypeId::of::<T>())
            .and_then(|value| value.downcast().ok())
            .map(|boxed| *boxed);
        if value.is_some() {
            self.version += 1;
        }
        value
    }

    /// Remove the value of type `T`. Returns whether one was present (and
    /// so whether the version bumped).
    pub fn remove<T: 'static>(&mut self) -> bool {
        self.take::<T>().is_some()
    }

    /// Whether a value of type `T` is stored.
    pub fn contains<T: 'static>(&self) -> bool {
        self.values.contains_key(&TypeId::of::<T>())
    }

    /// The number of stored values.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether the state holds no values.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Drop all stored values. Bumps the version when anything was stored.
    pub fn clear(&mut self) {
        if !self.values.is_empty() {
            self.values.clear();
            self.version += 1;
        }
    }

    /// The version counter: 0 when empty, bumped on every successful
    /// mutation. Compare with a version remembered earlier to tell whether
    /// anything changed.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Whether any successful mutation happened since `version`.
    pub fn changed_since(&self, version: u64) -> bool {
        self.version != version
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Counter(usize);

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Label(String);

    #[test]
    fn state_starts_empty_at_version_zero() {
        let state = AppState::new();
        assert_eq!(state.version(), 0);
        assert!(state.is_empty());
        assert_eq!(state.len(), 0);
        assert_eq!(state.get::<Counter>(), None);
        assert_eq!(state.get_ref::<Counter>(), None);
        assert!(!state.contains::<Counter>());
        assert!(!state.changed_since(0));
    }

    #[test]
    fn set_get_and_get_ref_round_trip() {
        let mut state = AppState::new();
        state.set(Counter(3));
        assert_eq!(state.version(), 1);
        assert_eq!(state.get(), Some(Counter(3)));
        assert_eq!(state.get_ref::<Counter>(), Some(&Counter(3)));
        assert!(state.contains::<Counter>());
        assert_eq!(state.len(), 1);

        // Replacing the same type overwrites it and bumps the version.
        state.set(Counter(4));
        assert_eq!(state.version(), 2);
        assert_eq!(state.get(), Some(Counter(4)));
    }

    #[test]
    fn different_types_do_not_collide() {
        let mut state = AppState::new();
        state.set(Counter(1));
        state.set(Label("hello".to_owned()));
        assert_eq!(state.len(), 2);
        assert_eq!(state.get(), Some(Counter(1)));
        assert_eq!(state.get(), Some(Label("hello".to_owned())));
    }

    #[test]
    fn update_runs_only_when_present() {
        let mut state = AppState::new();
        assert!(!state.update::<Counter>(|counter| counter.0 += 1));
        assert_eq!(state.version(), 0);

        state.set(Counter(1));
        assert!(state.update::<Counter>(|counter| counter.0 += 1));
        assert_eq!(state.version(), 2);
        assert_eq!(state.get(), Some(Counter(2)));
    }

    #[test]
    fn take_and_remove_drop_the_slot() {
        let mut state = AppState::new();
        state.set(Counter(7));
        state.set(Label("x".to_owned()));
        assert_eq!(state.take::<Counter>(), Some(Counter(7)));
        assert_eq!(state.version(), 3);
        assert_eq!(state.get::<Counter>(), None);
        assert!(state.remove::<Label>());
        assert_eq!(state.version(), 4);
        assert!(state.is_empty());
        assert!(!state.remove::<Label>());
        assert_eq!(state.version(), 4);
        assert_eq!(state.take::<Counter>(), None);
    }

    #[test]
    fn clear_empties_and_bumps_only_when_non_empty() {
        let mut state = AppState::new();
        state.clear();
        assert_eq!(state.version(), 0);
        state.set(Counter(1));
        state.clear();
        assert!(state.is_empty());
        assert_eq!(state.version(), 2);
        assert!(!state.changed_since(2));
        assert!(state.changed_since(1));
    }
}
