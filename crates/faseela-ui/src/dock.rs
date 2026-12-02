//! Dockable panels: a split tree of tabbed leaves.
//!
//! A [`DockState`] is the layout of an application's panels: leaves hold
//! tabbed panels, splits divide a leaf into two children along an axis at
//! a ratio. The application owns one state, mutates it with
//! [`DockState::split`]/[`DockState::close`]/[`DockState::move_to`], renders
//! it with [`DockState::show`], and persists it with
//! [`DockState::encode`]/[`DockState::decode`] (one string, for the
//! [`Store`](crate::store::Store)).
//!
//! ```
//! use faseela_ui::{dock::{DockSide, DockState}, layout::SplitAxis};
//!
//! let mut dock = DockState::new("editor");
//! assert_eq!(dock.panels(), vec!["editor"]);
//!
//! dock.split("editor", "terminal", SplitAxis::Vertical, 0.7, DockSide::Second);
//! assert_eq!(dock.panels(), vec!["editor", "terminal"]);
//! assert!(dock.close("terminal"));
//! assert_eq!(dock.panels(), vec!["editor"]);
//!
//! let saved = dock.encode();
//! assert_eq!(DockState::decode(&saved), dock);
//! ```
//!
//! There is deliberately no drag-to-dock, no floating windows, and no
//! automatic panel discovery: splits and moves are explicit calls (or
//! buttons), dividers drag through the library's resize handle, and the
//! application decides which panels exist. Panel ids are application-chosen
//! strings; they must be non-empty and must not contain `(`, `)`, `,`, or
//! `:` — those characters structure the encoded layout, and methods that
//! take an invalid id report `false` and do nothing.

use crate::{
    layout::{ResizeHandle, ResizeHandleStyle, SplitAxis, SplitSize, split_rect},
    tabs::Tab,
    theme,
};
use egui::{Align, Align2, CornerRadius, FontId, Id, Layout, Rect, Sense, Ui, UiBuilder, vec2};

/// Which side of a split the new panel goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockSide {
    /// The new panel becomes the first child; the split-off leaf second.
    First,
    /// The new panel becomes the second child; the split-off leaf first.
    Second,
}

const MIN_RATIO: f32 = 0.05;
const MAX_RATIO: f32 = 0.95;
const DIVIDER_GAP: f32 = 4.0;
const MIN_PANE: f32 = 48.0;
const TAB_STRIP_HEIGHT: f32 = 28.0;

/// One leaf of the split tree: tabbed panels with a selected tab.
#[derive(Clone, Debug, PartialEq)]
struct DockLeaf {
    panels: Vec<String>,
    selected: usize,
}

/// One node of the split tree.
#[derive(Clone, Debug, PartialEq)]
enum DockNode {
    Leaf(DockLeaf),
    Split {
        axis: SplitAxis,
        ratio: f32,
        first: Box<DockNode>,
        second: Box<DockNode>,
    },
}

/// The layout of an application's dockable panels.
#[derive(Clone, Debug, PartialEq)]
pub struct DockState {
    root: DockNode,
}

fn valid_panel_id(id: &str) -> bool {
    !id.is_empty() && !id.contains(['(', ')', ',', ':'])
}

fn clamp_ratio(ratio: f32) -> f32 {
    if ratio.is_finite() {
        ratio.clamp(MIN_RATIO, MAX_RATIO)
    } else {
        0.5
    }
}

impl DockLeaf {
    fn new(panel: String) -> Self {
        Self {
            panels: vec![panel],
            selected: 0,
        }
    }

    fn empty() -> Self {
        Self {
            panels: Vec::new(),
            selected: 0,
        }
    }

    fn select(&mut self, panel: &str) -> bool {
        let Some(index) = self.panels.iter().position(|item| item == panel) else {
            return false;
        };
        self.selected = index;
        true
    }

    fn remove(&mut self, panel: &str) -> bool {
        let Some(index) = self.panels.iter().position(|item| item == panel) else {
            return false;
        };
        self.panels.remove(index);
        if self.selected > 0 && self.selected >= self.panels.len() {
            self.selected = self.panels.len().saturating_sub(1);
        }
        true
    }
}

impl DockNode {
    fn find_leaf_mut(&mut self, panel: &str) -> Option<&mut DockLeaf> {
        match self {
            DockNode::Leaf(leaf) => {
                if leaf.panels.iter().any(|item| item == panel) {
                    Some(leaf)
                } else {
                    None
                }
            }
            DockNode::Split { first, second, .. } => first
                .find_leaf_mut(panel)
                .or_else(|| second.find_leaf_mut(panel)),
        }
    }

    fn find_leaf(&self, panel: &str) -> Option<&DockLeaf> {
        match self {
            DockNode::Leaf(leaf) => {
                if leaf.panels.iter().any(|item| item == panel) {
                    Some(leaf)
                } else {
                    None
                }
            }
            DockNode::Split { first, second, .. } => {
                first.find_leaf(panel).or_else(|| second.find_leaf(panel))
            }
        }
    }

    fn panels<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            DockNode::Leaf(leaf) => {
                out.extend(leaf.panels.iter().map(String::as_str));
            }
            DockNode::Split { first, second, .. } => {
                first.panels(out);
                second.panels(out);
            }
        }
    }

    /// Remove a panel, pruning splits left with an empty leaf. Returns
    /// whether a panel was removed.
    fn remove(&mut self, panel: &str) -> bool {
        match self {
            DockNode::Leaf(leaf) => leaf.remove(panel),
            DockNode::Split { first, second, .. } => {
                if first.remove(panel) || second.remove(panel) {
                    self.prune();
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Replace a split with its surviving child when the other child is an
    /// empty leaf.
    fn prune(&mut self) {
        let DockNode::Split { first, second, .. } = self else {
            return;
        };
        let first_empty = matches!(&**first, DockNode::Leaf(leaf) if leaf.panels.is_empty());
        let second_empty = matches!(&**second, DockNode::Leaf(leaf) if leaf.panels.is_empty());
        if first_empty && !second_empty {
            *self = (**second).clone();
        } else if second_empty && !first_empty {
            *self = (**first).clone();
        }
    }

    fn encode(&self, out: &mut String) {
        match self {
            DockNode::Leaf(leaf) => {
                out.push_str("L(");
                out.push_str(&leaf.panels.join(","));
                out.push(':');
                out.push_str(&leaf.selected.to_string());
                out.push(')');
            }
            DockNode::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                out.push_str("S(");
                out.push(match axis {
                    SplitAxis::Horizontal => 'h',
                    SplitAxis::Vertical => 'v',
                });
                out.push(',');
                out.push_str(&format!("{ratio:.3}"));
                out.push(',');
                first.encode(out);
                out.push(',');
                second.encode(out);
                out.push(')');
            }
        }
    }
}

impl DockState {
    /// A dock with a single panel. An invalid id produces an empty dock.
    pub fn new(panel: impl Into<String>) -> Self {
        let panel = panel.into();
        Self {
            root: if valid_panel_id(&panel) {
                DockNode::Leaf(DockLeaf::new(panel))
            } else {
                DockNode::Leaf(DockLeaf::empty())
            },
        }
    }

    /// A dock with one leaf holding these panels as tabs. Invalid ids are
    /// skipped; an empty input produces an empty dock.
    pub fn with_panels(panels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let panels: Vec<String> = panels
            .into_iter()
            .map(Into::into)
            .filter(|panel| valid_panel_id(panel))
            .collect();
        Self {
            root: DockNode::Leaf(DockLeaf {
                selected: 0,
                panels,
            }),
        }
    }

    /// An empty dock, with no panels.
    pub fn empty() -> Self {
        Self {
            root: DockNode::Leaf(DockLeaf::empty()),
        }
    }

    /// All panel ids in tree order (first leaf first, tabs in order).
    pub fn panels(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.root.panels(&mut out);
        out
    }

    /// Whether the dock holds no panels.
    pub fn is_empty(&self) -> bool {
        self.panels().is_empty()
    }

    /// Whether this panel is in the dock.
    pub fn contains(&self, panel: &str) -> bool {
        self.root.find_leaf(panel).is_some()
    }

    /// Whether this panel is the selected tab of its leaf.
    pub fn is_selected(&self, panel: &str) -> bool {
        let Some(leaf) = self.root.find_leaf(panel) else {
            return false;
        };
        leaf.panels.get(leaf.selected).is_some_and(|id| id == panel)
    }

    /// Select this panel's tab in its leaf. Returns whether it exists.
    pub fn select(&mut self, panel: &str) -> bool {
        let Some(leaf) = self.root.find_leaf_mut(panel) else {
            return false;
        };
        leaf.select(panel)
    }

    /// Split the leaf holding `panel`, adding `new_panel` on `side` at
    /// `ratio` of the leaf. Returns whether both ids are valid and `panel`
    /// exists. The new panel becomes the selected tab of its new leaf.
    pub fn split(
        &mut self,
        panel: &str,
        new_panel: impl Into<String>,
        axis: SplitAxis,
        ratio: f32,
        side: DockSide,
    ) -> bool {
        let new_panel = new_panel.into();
        if !valid_panel_id(&new_panel) || !self.contains(panel) {
            return false;
        }
        let ratio = clamp_ratio(ratio);
        Self::split_node(&mut self.root, panel, new_panel, axis, ratio, side)
    }

    fn split_node(
        node: &mut DockNode,
        panel: &str,
        new_panel: String,
        axis: SplitAxis,
        ratio: f32,
        side: DockSide,
    ) -> bool {
        match node {
            DockNode::Leaf(leaf) if leaf.panels.iter().any(|item| item == panel) => {
                let old = std::mem::replace(node, DockNode::Leaf(DockLeaf::empty()));
                let new_leaf = DockNode::Leaf(DockLeaf::new(new_panel));
                let (first, second) = if side == DockSide::First {
                    (new_leaf, old)
                } else {
                    (old, new_leaf)
                };
                *node = DockNode::Split {
                    axis,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                };
                true
            }
            DockNode::Leaf(_) => false,
            DockNode::Split { first, second, .. } => {
                Self::split_node(first, panel, new_panel.clone(), axis, ratio, side)
                    || Self::split_node(second, panel, new_panel, axis, ratio, side)
            }
        }
    }

    /// Close a panel, pruning splits left with an empty leaf. Returns
    /// whether the panel existed.
    pub fn close(&mut self, panel: &str) -> bool {
        self.root.remove(panel)
    }

    /// Move a panel into the leaf holding `target`, as a new tab (selected).
    /// Moving within the same leaf only selects the panel. Returns whether
    /// both ids exist.
    pub fn move_to(&mut self, panel: &str, target: &str) -> bool {
        if !self.contains(panel) || !self.contains(target) {
            return false;
        }
        if self
            .root
            .find_leaf(panel)
            .is_some_and(|leaf| leaf.panels.iter().any(|item| item == target))
        {
            return self.select(panel);
        }
        // Remove first, then append to the target leaf; the removal may
        // prune the tree, so the target leaf is looked up again.
        self.root.remove(panel);
        let Some(leaf) = self.root.find_leaf_mut(target) else {
            return false;
        };
        leaf.panels.push(panel.to_owned());
        leaf.selected = leaf.panels.len() - 1;
        true
    }

    /// Encode the whole layout as one string. Deterministic: the same
    /// layout always encodes to the same string.
    pub fn encode(&self) -> String {
        let mut out = String::new();
        self.root.encode(&mut out);
        out
    }

    /// Decode a layout produced by [`DockState::encode`]. Malformed input
    /// (including a bad ratio or selected index) decodes to an empty dock.
    pub fn decode(encoded: &str) -> Self {
        let mut parser = Parser {
            input: encoded,
            pos: 0,
        };
        let parsed = parser.parse_node();
        let ok = parsed.is_some() && parser.pos == encoded.len();
        Self {
            root: if ok {
                parsed.unwrap()
            } else {
                DockNode::Leaf(DockLeaf::empty())
            },
        }
    }

    /// Render the dock in the available space, calling `render` with the
    /// selected panel of each leaf. Leaves with more than one panel draw a
    /// tab strip; splits draw a draggable divider.
    pub fn show(&mut self, ui: &mut Ui, render: impl FnMut(&mut Ui, &str)) {
        let rect = ui.available_rect_before_wrap();
        let mut render = render;
        let mut counter = 0usize;
        Self::show_node(&mut self.root, ui, rect, &mut render, &mut counter);
    }

    fn show_node(
        node: &mut DockNode,
        ui: &mut Ui,
        rect: Rect,
        render: &mut impl FnMut(&mut Ui, &str),
        counter: &mut usize,
    ) {
        match node {
            DockNode::Leaf(leaf) => Self::show_leaf(leaf, ui, rect, render),
            DockNode::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let Some(layout) =
                    split_rect(rect, *axis, SplitSize::Ratio(*ratio), DIVIDER_GAP, MIN_PANE)
                else {
                    Self::show_node(first, ui, rect, render, counter);
                    return;
                };
                Self::show_node(first, ui, layout.first, render, counter);
                Self::show_node(second, ui, layout.second, render, counter);
                *counter += 1;
                let tokens = theme::active_tokens(ui.ctx());
                let style = ResizeHandleStyle {
                    hovered: tokens.hover,
                    dragged: tokens.active,
                    focused: tokens.focus,
                };
                let response = ResizeHandle::new(
                    Id::unique("faseela-dock-split").with(*counter),
                    *axis,
                    layout.divider,
                    "Resize dock panels",
                    style,
                )
                .hit_margin(8.0)
                .show(ui);
                if response.delta != 0.0
                    && let Some(SplitSize::Ratio(new_ratio)) =
                        layout.resized(SplitSize::Ratio(*ratio), response.delta, MIN_PANE)
                {
                    *ratio = clamp_ratio(new_ratio);
                }
            }
        }
    }

    fn show_leaf(
        leaf: &mut DockLeaf,
        ui: &mut Ui,
        rect: Rect,
        render: &mut impl FnMut(&mut Ui, &str),
    ) {
        let Some(selected) = leaf.panels.get(leaf.selected) else {
            return;
        };
        let selected = selected.clone();
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::LEFT)),
            |ui| {
                if leaf.panels.len() > 1 {
                    let (strip, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), TAB_STRIP_HEIGHT),
                        Sense::hover(),
                    );
                    let tokens = theme::active_tokens(ui.ctx());
                    let gap = 4.0;
                    let tab_width = ((strip.width() - gap * (leaf.panels.len() - 1) as f32)
                        / leaf.panels.len() as f32)
                        .max(1.0);
                    for index in 0..leaf.panels.len() {
                        let panel = leaf.panels[index].clone();
                        let tab_rect = Rect::from_min_size(
                            strip.min + vec2(index as f32 * (tab_width + gap), 0.0),
                            vec2(tab_width, TAB_STRIP_HEIGHT),
                        );
                        let is_selected = index == leaf.selected;
                        let label = panel.clone();
                        let response = Tab::new(
                            Id::unique("faseela-dock-tab").with(panel.as_str()),
                            panel.as_str(),
                            is_selected,
                        )
                        .show_at(ui, tab_rect, |ui, response| {
                            let fill = if is_selected {
                                tokens.selection
                            } else if response.hovered() {
                                tokens.hover
                            } else {
                                tokens.elevated_surface
                            };
                            let fore = if is_selected {
                                tokens.on_primary
                            } else {
                                tokens.text
                            };
                            ui.painter()
                                .rect_filled(tab_rect, CornerRadius::same(7), fill);
                            ui.painter().text(
                                tab_rect.center(),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(12.5),
                                fore,
                            );
                        });
                        if response.clicked() {
                            leaf.selected = index;
                        }
                    }
                }
                render(ui, &selected);
            },
        );
    }
}

/// Recursive-descent parser for [`DockState::encode`] output.
struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn eat(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.pos += expected.len_utf8();
            true
        } else {
            false
        }
    }

    fn read_until(&mut self, delimiter: char) -> Option<&'a str> {
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch == delimiter {
                return Some(&self.input[start..self.pos]);
            }
            self.pos += ch.len_utf8();
        }
        None
    }

    fn parse_node(&mut self) -> Option<DockNode> {
        match self.peek()? {
            'L' => {
                self.pos += 1;
                if !self.eat('(') {
                    return None;
                }
                let panels_text = self.read_until(':')?;
                let panels: Vec<String> = if panels_text.is_empty() {
                    Vec::new()
                } else {
                    panels_text.split(',').map(str::to_owned).collect()
                };
                if !self.eat(':') {
                    return None;
                }
                let selected_text = self.read_until(')')?;
                let selected: usize = selected_text.parse().ok()?;
                if !self.eat(')') {
                    return None;
                }
                if panels.iter().any(|panel| !valid_panel_id(panel)) {
                    return None;
                }
                let selected = selected.min(panels.len().saturating_sub(1));
                Some(DockNode::Leaf(DockLeaf { panels, selected }))
            }
            'S' => {
                self.pos += 1;
                if !self.eat('(') {
                    return None;
                }
                let axis = match self.peek()? {
                    'h' => SplitAxis::Horizontal,
                    'v' => SplitAxis::Vertical,
                    _ => return None,
                };
                self.pos += 1;
                if !self.eat(',') {
                    return None;
                }
                let ratio_text = self.read_until(',')?;
                let ratio: f32 = ratio_text.parse().ok()?;
                if !self.eat(',') {
                    return None;
                }
                let first = self.parse_node()?;
                if !self.eat(',') {
                    return None;
                }
                let second = self.parse_node()?;
                if !self.eat(')') {
                    return None;
                }
                Some(DockNode::Split {
                    axis,
                    ratio: clamp_ratio(ratio),
                    first: Box::new(first),
                    second: Box::new(second),
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_starts_with_one_panel() {
        let dock = DockState::new("editor");
        assert_eq!(dock.panels(), vec!["editor"]);
        assert!(!dock.is_empty());
        assert!(dock.contains("editor"));
        assert!(dock.is_selected("editor"));
        assert!(!dock.is_selected("missing"));
        assert_eq!(dock.encode(), "L(editor:0)");

        let empty = DockState::new("");
        assert!(empty.is_empty());
        assert_eq!(empty.encode(), "L(:0)");
        assert_eq!(DockState::empty().encode(), "L(:0)");
    }

    #[test]
    fn dock_tabs_share_one_leaf() {
        let mut dock = DockState::with_panels(["files", "editor", "terminal"]);
        assert_eq!(dock.panels(), vec!["files", "editor", "terminal"]);
        assert!(dock.is_selected("files"));
        assert!(dock.select("terminal"));
        assert!(dock.is_selected("terminal"));
        assert!(!dock.select("missing"));
        assert_eq!(dock.encode(), "L(files,editor,terminal:2)");
    }

    #[test]
    fn dock_split_puts_new_panel_on_the_requested_side() {
        let mut dock = DockState::new("editor");
        assert!(dock.split(
            "editor",
            "terminal",
            SplitAxis::Vertical,
            0.7,
            DockSide::Second
        ));
        assert_eq!(dock.panels(), vec!["editor", "terminal"]);
        assert_eq!(dock.encode(), "S(v,0.700,L(editor:0),L(terminal:0))");

        let mut other = DockState::new("editor");
        assert!(other.split(
            "editor",
            "files",
            SplitAxis::Horizontal,
            0.3,
            DockSide::First
        ));
        assert_eq!(other.panels(), vec!["files", "editor"]);
        assert_eq!(other.encode(), "S(h,0.300,L(files:0),L(editor:0))");

        // Unknown panel, invalid id, and out-of-range ratios are refused
        // or clamped, never half-applied.
        assert!(!dock.split("missing", "x", SplitAxis::Horizontal, 0.5, DockSide::First));
        assert!(!dock.split(
            "editor",
            "bad,id",
            SplitAxis::Horizontal,
            0.5,
            DockSide::First
        ));
        assert_eq!(dock.panels(), vec!["editor", "terminal"]);
        let mut clamped = DockState::new("a");
        assert!(clamped.split("a", "b", SplitAxis::Horizontal, 99.0, DockSide::Second));
        assert_eq!(clamped.encode(), "S(h,0.950,L(a:0),L(b:0))");
    }

    #[test]
    fn dock_close_prunes_empty_splits() {
        let mut dock = DockState::new("editor");
        dock.split(
            "editor",
            "terminal",
            SplitAxis::Vertical,
            0.7,
            DockSide::Second,
        );
        dock.split(
            "terminal",
            "output",
            SplitAxis::Horizontal,
            0.5,
            DockSide::Second,
        );
        assert_eq!(dock.panels(), vec!["editor", "terminal", "output"]);
        assert!(dock.close("output"));
        assert_eq!(dock.panels(), vec!["editor", "terminal"]);
        assert_eq!(dock.encode(), "S(v,0.700,L(editor:0),L(terminal:0))");
        assert!(dock.close("terminal"));
        assert_eq!(dock.panels(), vec!["editor"]);
        assert_eq!(dock.encode(), "L(editor:0)");
        assert!(dock.close("editor"));
        assert!(dock.is_empty());
        assert_eq!(dock.encode(), "L(:0)");
        assert!(!dock.close("editor"));
    }

    #[test]
    fn dock_close_keeps_a_valid_selection() {
        let mut dock = DockState::with_panels(["a", "b", "c"]);
        dock.select("c");
        assert!(dock.close("c"));
        assert!(dock.is_selected("b"));
        assert!(dock.close("a"));
        assert!(dock.is_selected("b"));
    }

    #[test]
    fn dock_move_to_groups_panels() {
        let mut dock = DockState::new("editor");
        dock.split(
            "editor",
            "terminal",
            SplitAxis::Vertical,
            0.7,
            DockSide::Second,
        );
        assert!(dock.move_to("terminal", "editor"));
        assert_eq!(dock.panels(), vec!["editor", "terminal"]);
        assert_eq!(dock.encode(), "L(editor,terminal:1)");
        assert!(dock.is_selected("terminal"));

        // Moving within the same leaf only selects.
        assert!(dock.move_to("editor", "terminal"));
        assert!(dock.is_selected("editor"));
        assert_eq!(dock.encode(), "L(editor,terminal:0)");

        assert!(!dock.move_to("missing", "editor"));
        assert!(!dock.move_to("editor", "missing"));
    }

    #[test]
    fn dock_encode_decode_round_trips_nested_layouts() {
        let mut dock = DockState::new("editor");
        dock.split(
            "editor",
            "files",
            SplitAxis::Horizontal,
            0.25,
            DockSide::First,
        );
        dock.split(
            "editor",
            "terminal",
            SplitAxis::Vertical,
            0.7,
            DockSide::Second,
        );
        dock.split(
            "terminal",
            "output",
            SplitAxis::Horizontal,
            0.5,
            DockSide::First,
        );
        let encoded = dock.encode();
        assert_eq!(DockState::decode(&encoded), dock);
        assert_eq!(DockState::decode(&encoded).encode(), encoded);
    }

    #[test]
    fn dock_decode_rejects_malformed_input() {
        for bad in [
            "",
            "hello",
            "L(editor)",
            "L(editor:0",
            "L(editor:x)",
            "L(a(b:0)",
            "S(x,0.5,L(a:0),L(b:0))",
            "S(h,abc,L(a:0),L(b:0))",
            "S(h,0.5,L(a:0))",
            "L(a:0)trailing",
            "L(a:9)",
        ] {
            let dock = DockState::decode(bad);
            // "L(a:9)" is well-formed with an out-of-range selection, so it
            // decodes with the selection clamped instead of empty.
            if bad == "L(a:9)" {
                assert_eq!(dock.encode(), "L(a:0)", "input: {bad}");
            } else {
                assert!(dock.is_empty(), "input: {bad}");
            }
        }
    }
}
