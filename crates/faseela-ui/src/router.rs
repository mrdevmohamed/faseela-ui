//! A tiny dependency-free router for GUI applications.
//!
//! A [`Route`] is a normalized path such as `/notes/3`. A [`Router`] keeps a
//! history stack over routes: push a route when the user opens something,
//! go back when they dismiss it, and read [`Router::current`] every frame to
//! decide what to show. The router owns navigation only — what a route means,
//! and what state it needs, stays with the application.
//!
//! ```
//! use faseela_ui::router::{Route, Router};
//!
//! let mut router = Router::new("/");
//! router.push("/notes/3");
//! assert_eq!(router.current().path(), "/notes/3");
//! assert!(router.back());
//! assert_eq!(router.current().path(), "/");
//! assert_eq!(router.current().segment(0), None);
//!
//! let captures = Route::new("/notes/3").matches("/notes/:id").unwrap();
//! assert_eq!(captures["id"], "3");
//! ```
//!
//! There is deliberately no query string, no route guards, and no deep
//! linking to storage: those belong to the application. A route's parameters
//! live in its segments (`/notes/3`), matched with `:name` placeholders.

use std::collections::HashMap;

/// A normalized application path, such as `/`, `/notes`, or `/notes/3`.
///
/// Construction normalizes the input: a missing leading slash is added,
/// empty segments are dropped, and a trailing slash is removed, so
/// `"notes/"`, `"//notes//"`, and `"/notes"` are the same route. The root
/// path is `/`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    path: String,
    segments: Vec<String>,
}

impl Route {
    /// Build a route from a path, normalizing it (see the type docs).
    pub fn new(path: impl Into<String>) -> Self {
        let raw: String = path.into();
        let segments: Vec<String> = raw
            .split('/')
            .filter(|segment| !segment.is_empty())
            .map(str::to_owned)
            .collect();
        let path = if segments.is_empty() {
            "/".to_owned()
        } else {
            format!("/{}", segments.join("/"))
        };
        Self { path, segments }
    }

    /// The normalized path, always starting with `/` and never ending with
    /// one (except the root `/` itself).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The path split into segments, without slashes: `/notes/3` gives
    /// `["notes", "3"]`; `/` gives an empty slice.
    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    /// The segment at `index`, or `None` when the route is shorter.
    pub fn segment(&self, index: usize) -> Option<&str> {
        self.segments.get(index).map(String::as_str)
    }

    /// The first segment, or `None` for the root route. Applications use
    /// this to pick a shell section from the current route.
    pub fn first_segment(&self) -> Option<&str> {
        self.segment(0)
    }

    /// Whether this is the root route `/`.
    pub fn is_root(&self) -> bool {
        self.segments.is_empty()
    }

    /// Whether this route starts with the segments of `prefix`, so
    /// `/notes/3` starts with `/notes` but not with `/note`.
    pub fn starts_with(&self, prefix: &str) -> bool {
        let prefix = Route::new(prefix);
        self.segments.len() >= prefix.segments.len()
            && self.segments[..prefix.segments.len()] == prefix.segments[..]
    }

    /// Match this route against a pattern such as `/notes/:id`. Literal
    /// segments must match exactly; a segment starting with `:` captures
    /// the route's segment under that name. Returns the captures, or `None`
    /// when the pattern does not match.
    pub fn matches(&self, pattern: &str) -> Option<HashMap<String, String>> {
        let pattern = Route::new(pattern);
        if pattern.segments.len() != self.segments.len() {
            return None;
        }
        let mut captures = HashMap::new();
        for (pattern_segment, segment) in pattern.segments.iter().zip(self.segments.iter()) {
            if let Some(name) = pattern_segment.strip_prefix(':') {
                captures.insert(name.to_owned(), segment.clone());
            } else if pattern_segment != segment {
                return None;
            }
        }
        Some(captures)
    }
}

impl From<&str> for Route {
    fn from(path: &str) -> Self {
        Self::new(path)
    }
}

impl From<String> for Route {
    fn from(path: String) -> Self {
        Self::new(path)
    }
}

/// A history stack over [`Route`]s.
///
/// Pushing a route drops any forward history (the routes after the current
/// one), the way a browser does after navigating from a backed-up page.
/// [`Router::back`] and [`Router::forward`] move the current position and
/// report whether they moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Router {
    history: Vec<Route>,
    position: usize,
}

impl Router {
    /// Start a router at `initial`.
    pub fn new(initial: impl Into<Route>) -> Self {
        Self {
            history: vec![initial.into()],
            position: 0,
        }
    }

    /// The route at the current history position.
    pub fn current(&self) -> &Route {
        &self.history[self.position]
    }

    /// Push a route and make it current, dropping any forward history.
    pub fn push(&mut self, route: impl Into<Route>) {
        self.history.truncate(self.position + 1);
        self.history.push(route.into());
        self.position = self.history.len() - 1;
    }

    /// Replace the current route without growing the history.
    pub fn replace(&mut self, route: impl Into<Route>) {
        self.history[self.position] = route.into();
    }

    /// Move one step back in history. Returns `false` (and stays put) at
    /// the first route.
    pub fn back(&mut self) -> bool {
        if self.can_go_back() {
            self.position -= 1;
            true
        } else {
            false
        }
    }

    /// Move one step forward in history. Returns `false` (and stays put) at
    /// the newest route.
    pub fn forward(&mut self) -> bool {
        if self.can_go_forward() {
            self.position += 1;
            true
        } else {
            false
        }
    }

    /// Whether [`Router::back`] would move.
    pub fn can_go_back(&self) -> bool {
        self.position > 0
    }

    /// Whether [`Router::forward`] would move.
    pub fn can_go_forward(&self) -> bool {
        self.position + 1 < self.history.len()
    }

    /// The number of routes in the history.
    pub fn depth(&self) -> usize {
        self.history.len()
    }

    /// The current position in the history (0 is the first route).
    pub fn position(&self) -> usize {
        self.position
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::new(Route::new("/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_normalizes_paths() {
        assert_eq!(Route::new("").path(), "/");
        assert_eq!(Route::new("/").path(), "/");
        assert_eq!(Route::new("notes").path(), "/notes");
        assert_eq!(Route::new("/notes/").path(), "/notes");
        assert_eq!(Route::new("//notes//3//").path(), "/notes/3");
        assert_eq!(Route::new("/notes/3"), Route::new("notes/3/"));
    }

    #[test]
    fn route_segments_and_accessors() {
        let route = Route::new("/notes/3");
        assert_eq!(route.segments(), ["notes", "3"]);
        assert_eq!(route.segment(0), Some("notes"));
        assert_eq!(route.segment(1), Some("3"));
        assert_eq!(route.segment(2), None);
        assert_eq!(route.first_segment(), Some("notes"));
        assert!(!route.is_root());
        assert!(Route::new("/").is_root());
        assert_eq!(Route::new("/").first_segment(), None);
    }

    #[test]
    fn route_starts_with_compares_segments() {
        assert!(Route::new("/notes/3").starts_with("/notes"));
        assert!(Route::new("/notes/3").starts_with("/notes/3"));
        assert!(!Route::new("/notes/3").starts_with("/note"));
        assert!(!Route::new("/notes").starts_with("/notes/3"));
        assert!(Route::new("/notes/3").starts_with("/"));
    }

    #[test]
    fn route_matches_captures_parameters() {
        let captures = Route::new("/notes/3").matches("/notes/:id").unwrap();
        assert_eq!(captures.len(), 1);
        assert_eq!(captures["id"], "3");

        let captures = Route::new("/notes/3/edit")
            .matches("/notes/:id/:action")
            .unwrap();
        assert_eq!(captures["id"], "3");
        assert_eq!(captures["action"], "edit");

        assert!(Route::new("/notes/3").matches("/notes").is_none());
        assert!(Route::new("/notes").matches("/notes/:id").is_none());
        assert!(Route::new("/about").matches("/notes/:id").is_none());
        assert!(Route::new("/").matches("/").unwrap().is_empty());
    }

    #[test]
    fn router_starts_at_the_initial_route() {
        let router = Router::new("/notes");
        assert_eq!(router.current().path(), "/notes");
        assert_eq!(router.depth(), 1);
        assert_eq!(router.position(), 0);
        assert!(!router.can_go_back());
        assert!(!router.can_go_forward());
        assert_eq!(Router::default().current().path(), "/");
    }

    #[test]
    fn router_push_back_and_forward() {
        let mut router = Router::new("/");
        router.push("/notes");
        router.push("/notes/3");
        assert_eq!(router.current().path(), "/notes/3");
        assert_eq!(router.depth(), 3);

        assert!(router.back());
        assert_eq!(router.current().path(), "/notes");
        assert!(router.back());
        assert_eq!(router.current().path(), "/");
        assert!(!router.back());
        assert_eq!(router.current().path(), "/");

        assert!(router.forward());
        assert_eq!(router.current().path(), "/notes");
        assert!(router.forward());
        assert_eq!(router.current().path(), "/notes/3");
        assert!(!router.forward());
    }

    #[test]
    fn router_push_drops_forward_history() {
        let mut router = Router::new("/");
        router.push("/notes");
        router.push("/notes/3");
        assert!(router.back());
        router.push("/about");
        assert_eq!(router.current().path(), "/about");
        assert_eq!(router.depth(), 3);
        assert!(!router.can_go_forward());
        assert!(router.back());
        assert_eq!(router.current().path(), "/notes");
    }

    #[test]
    fn router_replace_keeps_depth() {
        let mut router = Router::new("/");
        router.push("/notes");
        router.replace("/notes/9");
        assert_eq!(router.current().path(), "/notes/9");
        assert_eq!(router.depth(), 2);
        assert!(router.back());
        assert_eq!(router.current().path(), "/");
    }
}
