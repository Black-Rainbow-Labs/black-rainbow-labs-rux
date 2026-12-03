//! The parts a desktop application is made of: the title bar, the toasts, the tree, and the table's
//! chosen row and large row counts (`task-3197`).
//!
//! These have no rule in `reference/image-creator.css`. They are composed from the theme's surfaces,
//! ink and accents, like the instruments.

use egui::{Rect, Sense, Vec2};
use rux::components::{
    find_node_mut, instrument, set_checked, Align, Button, Check, Column, Table, Toast, ToastKind, ToastStack,
    Toasts, TitleBar, TitleBarAction, Tree, TreeEvent, TreeNode, TreeState,
};
use rux::layout::Pen;
use rux::prelude::*;

use super::{group, note, wide, Demo, Story, GROUP_GAP};

pub fn stories() -> Vec<Story> {
    let rule = "no reference rule: composed from the theme's surfaces, shadows, ink and accents (task-3197)";
    vec![
        story("Title Bar", rule, &["buttons", "maximized", "title", "drag"], title_bar),
        story("Toast", rule, &["info", "success", "warning", "error", "close", "expiry"], toast),
        story("Tree", rule, &["expand", "checked", "partly checked", "lazy children", "100,000 rows"], tree),
        story("Table Rows", rule, &["chosen row", "fixed row height", "1,000,000 rows"], table_rows),
    ]
}

fn story(
    name: &'static str,
    rule: &'static str,
    states: &'static [&'static str],
    draw: fn(&mut Rux<'_>, &mut Demo, Rect) -> f32,
) -> Story {
    Story { section: "Components", name, rule, states, draw, full_bleed: false }
}

/// The notices the Toast story opens with. They stay until dismissed, so a picture of the story shows
/// every kind.
pub fn seed_toasts() -> Toasts {
    let mut toasts = Toasts::with_limit(6);
    let sticky = |kind, title: &str, body: &str| {
        Toast { id: 0, kind, title: title.to_owned(), body: body.to_owned(), born: 0.0, life: None }
    };
    toasts.push_toast(sticky(ToastKind::Info, "Backup started", "Copying 4,212 files to the backup drive."));
    toasts.push_toast(sticky(ToastKind::Success, "Backup finished", "4,212 files, 18.4 GB, in 6 minutes."));
    toasts.push_toast(sticky(ToastKind::Warning, "The backup drive is nearly full", "Only 2 GB are left."));
    toasts.push_toast(sticky(ToastKind::Error, "Could not read a folder", "Access is denied to C:\\Users\\Public."));
    toasts
}

/// The tree the Tree story opens with: three folders, one of them not loaded yet.
pub fn seed_tree() -> Vec<TreeNode> {
    let mut roots = vec![
        TreeNode::new(1, "Documents").detail("4.2 GB").with_children(vec![
            TreeNode::new(2, "Taxes").detail("120 MB").with_children(vec![
                TreeNode::new(3, "2024.pdf").detail("48 MB").checked(Check::Checked),
                TreeNode::new(4, "2025.pdf").detail("72 MB").checked(Check::Checked),
            ]),
            TreeNode::new(5, "Photos").detail("3.9 GB").lazy(),
            TreeNode::new(6, "notes.txt").detail("4 KB"),
        ]),
        TreeNode::new(10, "Music").detail("12.6 GB").with_children(vec![
            TreeNode::new(11, "Albums").detail("12.1 GB").lazy(),
            TreeNode::new(12, "Podcasts").detail("500 MB").lazy(),
        ]),
        TreeNode::new(20, "Downloads").detail("1.1 GB").lazy(),
    ];
    rux::components::refresh_checks(&mut roots);
    roots
}

pub fn seed_tree_state() -> TreeState {
    let mut state = TreeState::default();
    state.expanded.extend([1, 2]);
    state.selected = Some(2);
    state
}

/// The title bar in the two states of its middle button, with the last press named under it.
fn title_bar(rux: &mut Rux<'_>, demo: &mut Demo, area: Rect) -> f32 {
    let mut pen = Pen::new(area);
    note(
        rux,
        &mut pen,
        "A window with no operating system title bar draws this at its top. The empty part of the bar drags the window and a double click on it toggles maximize.",
    );
    group(rux, &mut pen, "Buttons at the right");
    let height = TitleBar::new("x").measure(rux).y;
    let sample = wide(rux, &mut pen, height, "press a button and the last press is named below");
    let outcome = TitleBar::new("Oblivion")
        .icon(Icon::Database)
        .maximized(demo.title_maximized)
        .show(rux, Rect::from_min_size(sample.min, Vec2::new(sample.width().min(760.0), height)));
    match outcome.action {
        Some(TitleBarAction::ToggleMaximize) => demo.title_maximized = !demo.title_maximized,
        _ => {}
    }
    if let Some(action) = outcome.action {
        demo.title_last = format!("{action:?}");
    }
    if outcome.drag_started {
        demo.title_last = "a drag on the empty part of the bar".to_owned();
    }
    let text = format!("Last press: {}", demo.title_last);
    note(rux, &mut pen, &text);
    pen.gap(GROUP_GAP / 2.0);
    group(rux, &mut pen, "Maximized, with a title too long for the room");
    let sample = wide(rux, &mut pen, height, "the middle button is named Restore");
    TitleBar::new("Oblivion: a backup of the documents on this computer to the drive in the back room")
        .maximized(true)
        .show(rux, Rect::from_min_size(sample.min, Vec2::new(420.0_f32.min(sample.width()), height)));
    pen.used()
}

/// The stack of cards, and a button for each kind that adds one.
fn toast(rux: &mut Rux<'_>, demo: &mut Demo, area: Rect) -> f32 {
    let mut pen = Pen::new(area);
    note(
        rux,
        &mut pen,
        "Cards stack at the bottom right of the window. The queue is the application's, and each kind goes away by itself after its own time: 5, 4, 8 and 12 seconds. The cards below stay until they are dismissed.",
    );
    group(rux, &mut pen, "Add a toast");
    let strip = wide(rux, &mut pen, 36.0, "each button pushes a toast of its kind");
    let mut x = strip.left();
    let now = Toasts::now(rux.ctx());
    for (label, kind) in [
        ("Info", ToastKind::Info),
        ("Success", ToastKind::Success),
        ("Warning", ToastKind::Warning),
        ("Error", ToastKind::Error),
    ] {
        let button = Button::new(label);
        let size = button.measure(rux);
        if button.show(rux, Rect::from_min_size(egui::pos2(x, strip.top()), size)).clicked() {
            demo.toasts.push(kind, &format!("{label} toast"), "A sentence that says what happened.", now);
        }
        x += size.x + 10.0;
    }
    pen.gap(GROUP_GAP / 2.0);
    group(rux, &mut pen, "The stack");
    let corner = pen.strip(430.0);
    ToastStack::new(&mut demo.toasts).show(rux, corner, now);
    pen.used()
}

/// A tree in a scroll area, a lazily loaded folder, and a tree of a hundred thousand rows.
fn tree(rux: &mut Rux<'_>, demo: &mut Demo, area: Rect) -> f32 {
    let mut pen = Pen::new(area);
    note(
        rux,
        &mut pen,
        "Arrows open and close a row. The checkbox has three states, and a folder is partly checked when only some of what is under it is. Photos, Albums, Podcasts and Downloads load their children the first time they are opened.",
    );
    group(rux, &mut pen, "Folders and files");
    let sample = wide(rux, &mut pen, 232.0, "");
    let box_ = Rect::from_min_size(sample.min, Vec2::new(sample.width().min(480.0), 232.0));
    let events = scrolled_tree(rux, box_, "story-tree", &demo.tree, &mut demo.tree_state);
    for event in events {
        apply_event(&mut demo.tree, &mut demo.tree_state, event);
        demo.tree_events = format!("{event:?}");
    }
    let text = format!("Last event: {}", demo.tree_events);
    note(rux, &mut pen, &text);
    pen.gap(GROUP_GAP / 2.0);
    group(rux, &mut pen, "100,000 rows");
    if demo.big_tree.is_none() {
        demo.big_tree_state.expanded.extend((0..100_u64).map(|folder| 1 + folder * 2000));
    }
    let big = demo.big_tree.get_or_insert_with(big_tree);
    let sample = wide(rux, &mut pen, 232.0, "only the rows inside the box are drawn");
    let box_ = Rect::from_min_size(sample.min, Vec2::new(sample.width().min(480.0), 232.0));
    let events = scrolled_tree(rux, box_, "story-big-tree", big, &mut demo.big_tree_state);
    for event in events {
        apply_event(big, &mut demo.big_tree_state, event);
    }
    pen.used()
}

/// A tree of a hundred folders of a thousand files each, every folder open.
fn big_tree() -> Vec<TreeNode> {
    (0..100_u64)
        .map(|folder| {
            let files = (0..1000_u64)
                .map(|file| TreeNode::new(1 + folder * 2000 + 1 + file, &format!("backup-{folder:03}-{file:04}.bin")).detail("12 KB"))
                .collect();
            TreeNode::new(1 + folder * 2000, &format!("Folder {folder:03}")).detail("12 MB").with_children(files)
        })
        .collect()
}

/// Draw `nodes` in a recessed box that scrolls, and answer what happened.
fn scrolled_tree(rux: &mut Rux<'_>, rect: Rect, id: &str, nodes: &[TreeNode], state: &mut TreeState) -> Vec<TreeEvent> {
    instrument::screen(rux, rect, 9.0, false);
    let (ui_state, chrome) = (rux.state, rux.chrome);
    let inner = rect.shrink(4.0);
    let mut child = rux.ui.new_child(egui::UiBuilder::new().max_rect(inner));
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(inner.height())
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let mut rux = Rux { ui, state: ui_state, chrome };
            let tree = Tree::new(nodes);
            let height = tree.height(&rux, state);
            let (place, _) = rux.ui.allocate_exact_size(Vec2::new(inner.width(), height), Sense::hover());
            tree.show(&mut rux, place, state).events
        })
        .inner
}

/// What the application does with each event: a check change goes into its own nodes, and a folder
/// opened for the first time gets its children.
fn apply_event(nodes: &mut Vec<TreeNode>, state: &mut TreeState, event: TreeEvent) {
    match event {
        TreeEvent::CheckChanged { id, check } => {
            set_checked(nodes, id, check);
        }
        TreeEvent::Toggled { id, open: true } => {
            if let Some(node) = find_node_mut(nodes, id).filter(|node| node.has_children && node.children.is_empty()) {
                let check = node.check;
                node.children = (1..=3_u64)
                    .map(|n| TreeNode::new(id * 100 + n, &format!("{} {n}", node.label)).detail("1.2 GB").checked(check))
                    .collect();
            }
        }
        TreeEvent::Toggled { .. } | TreeEvent::Selected { .. } => {}
    }
    let _ = state;
}

/// A table with a chosen row, and one of a million rows.
fn table_rows(rux: &mut Rux<'_>, demo: &mut Demo, area: Rect) -> f32 {
    let mut pen = Pen::new(area);
    note(
        rux,
        &mut pen,
        "A press on a row chooses it. The choice is the application's, kept in a TableState. A table given a row height draws only the rows that are in view, so a million rows cost the same as fifty.",
    );
    let columns = [
        Column { label: "Name", align: Align::Left },
        Column { label: "Kind", align: Align::Left },
        Column { label: "Size", align: Align::Right },
    ];
    group(rux, &mut pen, "Chosen row");
    let rows: Vec<Vec<String>> = (0..6).map(|i| row_cells(i)).collect();
    let table = Table::new(egui::Id::new("story-rows"), &columns, &rows).row_height(30.0).selected(demo.table_state.selected);
    let height = table.height_at(rux, 520.0);
    let sample = wide(rux, &mut pen, height, "press a row");
    let outcome = table.show(rux, Rect::from_min_size(sample.min, Vec2::new(sample.width().min(520.0), height)));
    demo.table_state.apply(&outcome);
    pen.gap(GROUP_GAP / 2.0);
    group(rux, &mut pen, "1,000,000 rows");
    let cells = |index: usize| row_cells(index);
    let table = Table::lazy(egui::Id::new("story-million"), &columns, 1_000_000, 28.0, &cells).selected(demo.table_state.selected);
    let sample = wide(rux, &mut pen, 252.0, "scroll it, and press a row");
    let outer = Rect::from_min_size(sample.min, Vec2::new(sample.width().min(520.0), 252.0));
    let (state, chrome) = (rux.state, rux.chrome);
    let mut child = rux.ui.new_child(egui::UiBuilder::new().max_rect(outer));
    let outcome = egui::ScrollArea::vertical()
        .id_salt("story-million-scroll")
        .max_height(outer.height())
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let mut rux = Rux { ui, state, chrome };
            let height = table.height_at(&rux, outer.width());
            let (place, _) = rux.ui.allocate_exact_size(Vec2::new(outer.width(), height), Sense::hover());
            table.show(&mut rux, place)
        })
        .inner;
    demo.table_state.apply(&outcome);
    pen.used()
}

/// The cells of the story's row `index`.
fn row_cells(index: usize) -> Vec<String> {
    let kinds = ["Folder", "Document", "Photo", "Archive"];
    vec![format!("backup-{index:07}"), kinds[index % 4].to_owned(), format!("{} KB", 12 + index % 977)]
}
