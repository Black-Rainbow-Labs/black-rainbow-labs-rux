//! A tree of rows with expand arrows and three state checkboxes.
//!
//! The tree is for data that has a hierarchy and a choice at every level, such as the folders and files
//! a backup includes. Each row has an arrow that opens or closes it, a checkbox that is checked,
//! unchecked or partly checked, the row's label, and a quieter piece of text at the right hand end such
//! as a size.
//!
//! **The caller owns the data.** The nodes are a plain owned model, [`TreeNode`], that the caller builds
//! and changes. The open rows and the chosen row are a [`TreeState`], passed by `&mut`. [`Tree::show`]
//! answers a list of [`TreeEvent`] values that say what a person did, and the caller decides what each
//! one means. A node with `has_children` set and no children loaded yet shows an arrow, and the caller
//! loads the children when the `Toggled` event arrives. That is how a very large tree is filled lazily.
//!
//! **Only the rows that can be seen are drawn.** [`Tree::show`] works out which rows lie inside the
//! clip rectangle of the `Ui` and draws those, so a tree of a hundred thousand rows inside a scroll
//! area costs about as much as a tree of fifty. [`Tree::height`] answers how tall the whole tree is, so
//! the caller can allocate that much room inside the scroll area. Counting the rows that are open walks
//! the open nodes once and allocates nothing.
//!
//! [`set_checked`] is the helper for the checkboxes. It sets a node and everything under it, then works
//! out again whether each ancestor is checked, unchecked or partly checked.

use std::collections::HashSet;

use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, WidgetInfo, WidgetType};

use crate::icon::{Icon, Mark};
use crate::text::Style;
use crate::Rux;

/// How tall one row is, how far each level is indented, and the room the arrow and the checkbox take.
const ROW: f32 = 28.0;
const INDENT: f32 = 18.0;
const ARROW: f32 = 18.0;
const BOX: f32 = 16.0;
/// A row's label, and its secondary text.
const LABEL: Style = Style::sans(13.0);
const DETAIL: Style = Style::mono(11.0);

/// Whether a node is included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Check {
    #[default]
    Unchecked,
    Checked,
    /// Some of what is under the node is included and some is not. A person cannot choose this state.
    /// It is what [`set_checked`] works out for a node from its children.
    Partial,
}

impl Check {
    /// The state a press on the checkbox asks for. A checked box becomes unchecked, and an unchecked or
    /// partly checked box becomes checked.
    pub fn toggled(self) -> Self {
        match self {
            Check::Checked => Check::Unchecked,
            Check::Unchecked | Check::Partial => Check::Checked,
        }
    }
}

/// One node of the tree the caller owns.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeNode {
    /// The caller's name for the node, unique in the tree. An event reports it.
    pub id: u64,
    pub label: String,
    /// The quieter text at the right hand end, such as a size. Empty for none.
    pub detail: String,
    pub check: Check,
    /// The node can be opened even though `children` is empty, because the caller has not loaded them.
    pub has_children: bool,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// A node with no children and nothing checked.
    pub fn new(id: u64, label: &str) -> Self {
        Self {
            id,
            label: label.to_owned(),
            detail: String::new(),
            check: Check::Unchecked,
            has_children: false,
            children: Vec::new(),
        }
    }

    pub fn detail(mut self, detail: &str) -> Self {
        self.detail = detail.to_owned();
        self
    }

    pub fn checked(mut self, check: Check) -> Self {
        self.check = check;
        self
    }

    /// The node shows an arrow although its children are not loaded.
    pub fn lazy(mut self) -> Self {
        self.has_children = true;
        self
    }

    pub fn with_children(mut self, children: Vec<TreeNode>) -> Self {
        self.has_children = !children.is_empty();
        self.children = children;
        self
    }

    /// Whether the node has an arrow: it has children, or the caller says it will have.
    pub fn is_expandable(&self) -> bool {
        self.has_children || !self.children.is_empty()
    }
}

/// What the tree remembers between frames. The caller owns it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TreeState {
    /// The ids of the nodes that are open.
    pub expanded: HashSet<u64>,
    /// The id of the chosen row.
    pub selected: Option<u64>,
}

impl TreeState {
    pub fn is_expanded(&self, id: u64) -> bool {
        self.expanded.contains(&id)
    }

    /// Open the node if it is shut and shut it if it is open. Answers whether it is open now.
    pub fn toggle(&mut self, id: u64) -> bool {
        if !self.expanded.remove(&id) {
            self.expanded.insert(id);
            return true;
        }
        false
    }
}

/// Something a person did to the tree this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeEvent {
    /// The arrow on this node was pressed. `TreeState::expanded` already has the new answer in it, and
    /// `open` says which it is. A caller that loads children lazily loads them when `open` is true.
    Toggled { id: u64, open: bool },
    /// The checkbox on this node was pressed and asks for this state. The caller changes its own nodes,
    /// usually with [`set_checked`].
    CheckChanged { id: u64, check: Check },
    /// This row was pressed. `TreeState::selected` already holds it.
    Selected { id: u64 },
}

/// What [`Tree::show`] answers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TreeOutcome {
    /// What a person did, in the order the rows were drawn.
    pub events: Vec<TreeEvent>,
    /// How many rows were drawn. A tree of any size draws about as many as fit in the clip rectangle.
    pub rows_drawn: usize,
}

/// One row that is open to be seen, as the walk over the open nodes finds it.
struct Visible<'n> {
    node: &'n TreeNode,
    depth: usize,
    index: usize,
}

/// How many rows are open to be seen: every root, and the children of every open node.
///
/// @param nodes - the roots
/// @param state - which nodes are open
pub fn visible_rows(nodes: &[TreeNode], state: &TreeState) -> usize {
    nodes
        .iter()
        .map(|node| match state.is_expanded(node.id) {
            true => 1 + visible_rows(&node.children, state),
            false => 1,
        })
        .sum()
}

/// Call `visit` on each open row whose index is in `first..last`, and stop walking once past `last`.
///
/// @param nodes - the roots
/// @param state - which nodes are open
/// @param range - the index of the first row wanted, and one past the index of the last
/// @param visit - what to do with each row
fn walk_visible<'n>(
    nodes: &'n [TreeNode],
    state: &TreeState,
    range: (usize, usize),
    visit: &mut impl FnMut(Visible<'n>),
) {
    let mut counter = 0;
    walk(nodes, state, 0, &mut counter, range, visit);
}

fn walk<'n>(
    nodes: &'n [TreeNode],
    state: &TreeState,
    depth: usize,
    counter: &mut usize,
    range: (usize, usize),
    visit: &mut impl FnMut(Visible<'n>),
) -> bool {
    for node in nodes {
        if *counter >= range.1 {
            return false;
        }
        if *counter >= range.0 {
            visit(Visible { node, depth, index: *counter });
        }
        *counter += 1;
        if state.is_expanded(node.id) && !walk(&node.children, state, depth + 1, counter, range, visit) {
            return false;
        }
    }
    true
}

/// A tree.
pub struct Tree<'a> {
    nodes: &'a [TreeNode],
    checkboxes: bool,
}

impl<'a> Tree<'a> {
    /// A tree of these roots, with a checkbox on every row.
    pub fn new(nodes: &'a [TreeNode]) -> Self {
        Self { nodes, checkboxes: true }
    }

    /// Draw the checkboxes or leave them out.
    pub fn checkboxes(mut self, checkboxes: bool) -> Self {
        self.checkboxes = checkboxes;
        self
    }

    /// How tall one row is at the current zoom and on the current screen.
    pub fn row_height(rux: &Rux<'_>) -> f32 {
        rux.screen().target_height(rux.z(ROW))
    }

    /// How tall the whole tree is with the rows that are open now. Allocate this much inside a scroll
    /// area, then hand [`Tree::show`] a rectangle of that height.
    pub fn height(&self, rux: &Rux<'_>, state: &TreeState) -> f32 {
        visible_rows(self.nodes, state) as f32 * Self::row_height(rux)
    }

    /// Draw the rows that lie inside the clip rectangle, and answer what was done.
    ///
    /// `rect` is the whole tree: its top is the top of the first row and its height is
    /// [`Tree::height`]. The rows are placed from `rect.top()` by a fixed row height, and only the ones
    /// that overlap the `Ui`'s clip rectangle are visited, so the rest of the tree costs nothing.
    ///
    /// @param rux - where to draw
    /// @param rect - the whole tree
    /// @param state - the open rows and the chosen row, which a press changes
    pub fn show(self, rux: &mut Rux<'_>, rect: Rect, state: &mut TreeState) -> TreeOutcome {
        let row = Self::row_height(rux);
        let clip = rux.ui.clip_rect().intersect(rect);
        let mut outcome = TreeOutcome::default();
        if clip.height() <= 0.0 || row <= 0.0 {
            return outcome;
        }
        let first = ((clip.top() - rect.top()) / row).floor().max(0.0) as usize;
        let last = ((clip.bottom() - rect.top()) / row).ceil().max(0.0) as usize;
        let mut rows = Vec::new();
        walk_visible(self.nodes, state, (first, last), &mut |visible| rows.push(visible));
        for visible in rows {
            let place = Rect::from_min_size(
                Pos2::new(rect.left(), rect.top() + visible.index as f32 * row),
                Vec2::new(rect.width(), row),
            );
            self.draw_row(rux, &visible, place, state, &mut outcome);
        }
        outcome
    }

    /// Draw one row and record what a person did to it.
    fn draw_row(
        &self,
        rux: &mut Rux<'_>,
        visible: &Visible<'_>,
        place: Rect,
        state: &mut TreeState,
        outcome: &mut TreeOutcome,
    ) {
        let node = visible.node;
        let theme = rux.theme();
        let open = state.is_expanded(node.id);
        let chosen = state.selected == Some(node.id);
        let row_id = rux.ui.id().with(("rux-tree-row", node.id));
        let response = rux.ui.interact(place, row_id.with("row"), Sense::click());
        super::pointing(rux, &response, true);
        response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, chosen, node.label.clone()));
        if chosen {
            rux.wash(place.shrink2(Vec2::new(rux.z(2.0), 0.0)), theme.radius.sm, theme.interaction.accent_wash);
        } else if super::hovering(rux, &response) {
            rux.wash(place.shrink2(Vec2::new(rux.z(2.0), 0.0)), theme.radius.sm, theme.interaction.hover);
        }
        let mut pen = place.left() + rux.z(8.0) + visible.depth as f32 * rux.z(INDENT);
        let mut clicked_part = false;
        pen = self.draw_arrow(rux, node, open, place, pen, row_id, outcome, state, &mut clicked_part);
        if self.checkboxes {
            pen = self.draw_checkbox(rux, node, place, pen, row_id, outcome, &mut clicked_part);
        }
        self.draw_texts(rux, node, place, pen, chosen);
        if response.clicked() && !clicked_part {
            state.selected = Some(node.id);
            outcome.events.push(TreeEvent::Selected { id: node.id });
        }
        outcome.rows_drawn += 1;
    }

    /// The arrow at the start of a row, or the room it would take. Answers where the next part starts.
    #[allow(clippy::too_many_arguments)]
    fn draw_arrow(
        &self,
        rux: &mut Rux<'_>,
        node: &TreeNode,
        open: bool,
        place: Rect,
        pen: f32,
        row_id: egui::Id,
        outcome: &mut TreeOutcome,
        state: &mut TreeState,
        clicked_part: &mut bool,
    ) -> f32 {
        let side = rux.z(ARROW);
        if node.is_expandable() {
            let at = Rect::from_min_size(Pos2::new(pen, place.center().y - side / 2.0), Vec2::splat(side));
            let hit = rux.ui.interact(at, row_id.with("arrow"), Sense::click());
            super::pointing(rux, &hit, true);
            let name = format!("{} {}", if open { "Collapse" } else { "Expand" }, node.label);
            hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name.clone()));
            let ink = match super::hovering(rux, &hit) {
                true => rux.theme().ink.i900,
                false => rux.theme().ink.i500,
            };
            let turn = if open { std::f32::consts::FRAC_PI_2 } else { 0.0 };
            rux.mark(Mark::new(Icon::ChevRight, rux.z(11.0)).stroke(2.2).turn(turn), at.center(), ink);
            if hit.clicked() {
                *clicked_part = true;
                let now_open = state.toggle(node.id);
                outcome.events.push(TreeEvent::Toggled { id: node.id, open: now_open });
            }
        }
        pen + side + rux.z(2.0)
    }

    /// The three state checkbox. Answers where the label starts.
    fn draw_checkbox(
        &self,
        rux: &mut Rux<'_>,
        node: &TreeNode,
        place: Rect,
        pen: f32,
        row_id: egui::Id,
        outcome: &mut TreeOutcome,
        clicked_part: &mut bool,
    ) -> f32 {
        let theme = rux.theme();
        let side = rux.z(BOX);
        let at = Rect::from_min_size(Pos2::new(pen, place.center().y - side / 2.0), Vec2::splat(side));
        let hit = rux.ui.interact(at.expand(rux.z(3.0)), row_id.with("check"), Sense::click());
        super::pointing(rux, &hit, true);
        let name = format!("Include {}", node.label);
        let on = node.check != Check::Unchecked;
        hit.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, name.clone()));
        let painter = rux.painter().clone();
        let radius = rux.z(4.0);
        match node.check {
            Check::Unchecked => {
                painter.rect_filled(at, radius, theme.surface.sunken);
                painter.rect_stroke(at, radius, Stroke::new(1.0, theme.ink.i300), StrokeKind::Inside);
            }
            Check::Checked | Check::Partial => {
                painter.rect_filled(at, radius, theme.accent.blue);
            }
        }
        match node.check {
            Check::Checked => rux.mark(Mark::new(Icon::Check, rux.z(11.0)).stroke(2.6), at.center(), egui::Color32::WHITE),
            Check::Partial => {
                let half = side * 0.25;
                painter.line_segment(
                    [at.center() - Vec2::new(half, 0.0), at.center() + Vec2::new(half, 0.0)],
                    Stroke::new(rux.z(2.0), egui::Color32::WHITE),
                );
            }
            Check::Unchecked => {}
        }
        if hit.clicked() {
            *clicked_part = true;
            outcome.events.push(TreeEvent::CheckChanged { id: node.id, check: node.check.toggled() });
        }
        pen + side + rux.z(8.0)
    }

    /// The label, and the secondary text against the right edge.
    fn draw_texts(&self, rux: &mut Rux<'_>, node: &TreeNode, place: Rect, pen: f32, chosen: bool) {
        let theme = rux.theme();
        let right = place.right() - rux.z(10.0);
        let mut label_right = right;
        if !node.detail.is_empty() {
            let style = rux.zs(DETAIL);
            let galley = rux.text(style, &node.detail, theme.ink.i400);
            label_right = right - galley.size().x - rux.z(12.0);
            crate::text::draw_left_capitals(
                rux.painter(),
                Pos2::new(right - galley.size().x, place.center().y),
                galley,
                style,
                theme.ink.i400,
            );
        }
        let ink = if chosen { theme.ink.i900 } else { theme.ink.i700 };
        let style = rux.zs(LABEL);
        let galley = rux.elided(style, &node.label, ink, (label_right - pen).max(0.0));
        crate::text::draw_left_capitals(rux.painter(), Pos2::new(pen, place.center().y), galley, style, ink);
    }
}

/// Set a node's check state and everything under it, then work out again each ancestor's state.
///
/// A node set to `Checked` or `Unchecked` makes every descendant the same. `Partial` cannot be chosen,
/// so it is treated as `Checked`. Each ancestor then becomes `Checked` when every child is checked,
/// `Unchecked` when every child is unchecked, and `Partial` otherwise. A node whose children have not
/// been loaded keeps the state it has.
///
/// @param nodes - the roots of the caller's tree
/// @param id - the node whose checkbox was pressed
/// @param check - the state to give it
/// @returns whether a node with this id was found
pub fn set_checked(nodes: &mut [TreeNode], id: u64, check: Check) -> bool {
    let check = if check == Check::Partial { Check::Checked } else { check };
    for node in nodes.iter_mut() {
        if node.id == id {
            set_subtree(node, check);
            return true;
        }
        if set_checked(&mut node.children, id, check) {
            node.check = rollup(&node.children);
            return true;
        }
    }
    false
}

/// Give a node and all its descendants one state.
fn set_subtree(node: &mut TreeNode, check: Check) {
    node.check = check;
    for child in node.children.iter_mut() {
        set_subtree(child, check);
    }
}

/// The state a parent has when its children are in these states.
///
/// @param children - the parent's children, which must not be empty
pub fn rollup(children: &[TreeNode]) -> Check {
    let all_checked = children.iter().all(|child| child.check == Check::Checked);
    let all_unchecked = children.iter().all(|child| child.check == Check::Unchecked);
    match (all_checked, all_unchecked) {
        (true, _) => Check::Checked,
        (_, true) => Check::Unchecked,
        _ => Check::Partial,
    }
}

/// Work out every node's state from the leaves up. Used after children are loaded or the whole model
/// is replaced, when no single node was pressed.
///
/// @param nodes - the roots of the caller's tree
pub fn refresh_checks(nodes: &mut [TreeNode]) {
    for node in nodes.iter_mut() {
        if !node.children.is_empty() {
            refresh_checks(&mut node.children);
            node.check = rollup(&node.children);
        }
    }
}

/// The node with this id, anywhere in the tree.
pub fn find_node(nodes: &[TreeNode], id: u64) -> Option<&TreeNode> {
    nodes.iter().find_map(|node| match node.id == id {
        true => Some(node),
        false => find_node(&node.children, id),
    })
}

/// The node with this id, anywhere in the tree, to change it. Used to load a node's children.
pub fn find_node_mut(nodes: &mut [TreeNode], id: u64) -> Option<&mut TreeNode> {
    for node in nodes.iter_mut() {
        if node.id == id {
            return Some(node);
        }
        if let Some(found) = find_node_mut(&mut node.children, id) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// root(1) has a(2), which has x(4) and y(5), and b(3).
    fn model() -> Vec<TreeNode> {
        vec![TreeNode::new(1, "root").with_children(vec![
            TreeNode::new(2, "a").with_children(vec![TreeNode::new(4, "x"), TreeNode::new(5, "y")]),
            TreeNode::new(3, "b"),
        ])]
    }

    fn check_of(nodes: &[TreeNode], id: u64) -> Check {
        find_node(nodes, id).expect("a node").check
    }

    #[test]
    fn checking_a_folder_checks_everything_under_it() {
        let mut nodes = model();
        assert!(set_checked(&mut nodes, 2, Check::Checked));
        assert_eq!(check_of(&nodes, 4), Check::Checked);
        assert_eq!(check_of(&nodes, 5), Check::Checked);
        assert_eq!(check_of(&nodes, 2), Check::Checked);
    }

    #[test]
    fn an_ancestor_is_partly_checked_when_only_some_of_its_children_are() {
        let mut nodes = model();
        set_checked(&mut nodes, 4, Check::Checked);
        assert_eq!(check_of(&nodes, 2), Check::Partial);
        assert_eq!(check_of(&nodes, 1), Check::Partial);
        assert_eq!(check_of(&nodes, 3), Check::Unchecked);
    }

    #[test]
    fn checking_every_child_checks_the_parent_and_unchecking_one_makes_it_partial_again() {
        let mut nodes = model();
        set_checked(&mut nodes, 4, Check::Checked);
        set_checked(&mut nodes, 5, Check::Checked);
        assert_eq!(check_of(&nodes, 2), Check::Checked);
        assert_eq!(check_of(&nodes, 1), Check::Partial);
        set_checked(&mut nodes, 3, Check::Checked);
        assert_eq!(check_of(&nodes, 1), Check::Checked);
        set_checked(&mut nodes, 5, Check::Unchecked);
        assert_eq!(check_of(&nodes, 2), Check::Partial);
        assert_eq!(check_of(&nodes, 1), Check::Partial);
    }

    #[test]
    fn unchecking_the_last_checked_child_unchecks_every_ancestor() {
        let mut nodes = model();
        set_checked(&mut nodes, 4, Check::Checked);
        set_checked(&mut nodes, 4, Check::Unchecked);
        assert_eq!(check_of(&nodes, 2), Check::Unchecked);
        assert_eq!(check_of(&nodes, 1), Check::Unchecked);
    }

    #[test]
    fn unchecking_a_partly_checked_folder_clears_everything_under_it() {
        let mut nodes = model();
        set_checked(&mut nodes, 4, Check::Checked);
        set_checked(&mut nodes, 2, Check::Unchecked);
        assert_eq!(check_of(&nodes, 4), Check::Unchecked);
        assert_eq!(check_of(&nodes, 1), Check::Unchecked);
    }

    #[test]
    fn a_press_on_a_partly_checked_box_asks_for_checked() {
        assert_eq!(Check::Partial.toggled(), Check::Checked);
        assert_eq!(Check::Checked.toggled(), Check::Unchecked);
        assert_eq!(Check::Unchecked.toggled(), Check::Checked);
    }

    #[test]
    fn a_node_that_is_not_there_changes_nothing() {
        let mut nodes = model();
        let before = nodes.clone();
        assert!(!set_checked(&mut nodes, 99, Check::Checked));
        assert_eq!(nodes, before);
    }

    #[test]
    fn a_node_whose_children_are_not_loaded_keeps_its_state_when_a_sibling_changes() {
        let mut nodes = vec![TreeNode::new(1, "root").with_children(vec![
            TreeNode::new(2, "loaded"),
            TreeNode::new(3, "lazy").lazy().checked(Check::Checked),
        ])];
        set_checked(&mut nodes, 2, Check::Checked);
        assert_eq!(check_of(&nodes, 3), Check::Checked);
        assert_eq!(check_of(&nodes, 1), Check::Checked);
    }

    #[test]
    fn refreshing_works_every_state_out_from_the_leaves() {
        let mut nodes = model();
        find_node_mut(&mut nodes, 4).expect("x").check = Check::Checked;
        refresh_checks(&mut nodes);
        assert_eq!(check_of(&nodes, 2), Check::Partial);
        assert_eq!(check_of(&nodes, 1), Check::Partial);
    }

    #[test]
    fn only_the_children_of_open_nodes_are_rows() {
        let nodes = model();
        let mut state = TreeState::default();
        assert_eq!(visible_rows(&nodes, &state), 1);
        state.toggle(1);
        assert_eq!(visible_rows(&nodes, &state), 3);
        state.toggle(2);
        assert_eq!(visible_rows(&nodes, &state), 5);
    }

    #[test]
    fn the_walk_gives_the_rows_in_the_range_with_their_depths() {
        let nodes = model();
        let mut state = TreeState::default();
        state.toggle(1);
        state.toggle(2);
        let mut seen = Vec::new();
        walk_visible(&nodes, &state, (1, 4), &mut |row| seen.push((row.node.id, row.depth, row.index)));
        assert_eq!(seen, vec![(2, 1, 1), (4, 2, 2), (5, 2, 3)]);
    }
}
