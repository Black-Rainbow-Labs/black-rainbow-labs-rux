# Tree

`Tree` is a tree of rows. Each row has an arrow that opens or closes it, a checkbox with three states, a
label, and a quieter piece of text at the right hand end such as a size. It is made for data that has a
hierarchy and a choice at every level, such as the folders and files a backup includes.

Storybook: **Components → Tree**.

## Tree

![The Tree story in the dark theme: a tree of folders and files with checked, unchecked and partly checked rows](../images/tree/dark-neumorphic.png)

<details><summary>The Tree story in the light theme</summary>

![The Tree story in the light theme](../images/tree/light-neumorphic.png)

</details>

```rust
// The caller owns the model and the state.
struct App { roots: Vec<TreeNode>, tree: TreeState }

let tree = Tree::new(&self.roots);
let height = tree.height(rux, &self.tree);
egui::ScrollArea::vertical().show(ui, |ui| {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let mut rux = Rux { ui, state: rux.state, chrome: rux.chrome };
    for event in tree.show(&mut rux, rect, &mut self.tree).events {
        match event {
            TreeEvent::CheckChanged { id, check } => { set_checked(&mut self.roots, id, check); }
            TreeEvent::Toggled { id, open: true } => self.load_children(id),
            TreeEvent::Toggled { .. } | TreeEvent::Selected { .. } => {}
        }
    }
});
```

The nodes are an owned model, `TreeNode`, that the application builds and changes. The open rows and the
chosen row are a `TreeState`, passed by `&mut`. `Tree::show` answers `TreeOutcome::events`, a list of what a
person did, in the order the rows were drawn. `TreeState::expanded` and `TreeState::selected` are already
updated when an event arrives. The checkboxes are not, because the checked states live in the
application's nodes.

| `TreeNode` | What it holds |
|---|---|
| `TreeNode::new(id, label)` | A node. `id` is a `u64` that is unique in the tree, and every event reports it |
| `.detail(&str)` | The quieter text at the right hand end |
| `.checked(Check)` | `Check::Unchecked`, `Checked` or `Partial` |
| `.with_children(Vec<TreeNode>)` | Children that are loaded |
| `.lazy()` | An arrow with no children loaded yet. The application loads them when `Toggled { open: true }` arrives |

| `TreeEvent` | When it is answered |
|---|---|
| `Toggled { id, open }` | The arrow on a node was pressed. `open` is the new answer |
| `CheckChanged { id, check }` | The checkbox on a node was pressed. `check` is the state it asks for: a checked box asks for unchecked, and an unchecked or partly checked box asks for checked |
| `Selected { id }` | A row was pressed anywhere except its arrow and its checkbox |

## Checks that follow the tree

`set_checked(&mut roots, id, check)` is the helper for `CheckChanged`. It gives the node and everything
under it the new state, then works out again each ancestor: `Checked` when every child is checked,
`Unchecked` when every child is unchecked, and `Partial` otherwise. A person cannot choose `Partial`, so
the helper treats it as `Checked`. A node whose children have not been loaded keeps the state it has.
`refresh_checks(&mut roots)` works every state out from the leaves up, for use after children are loaded.
`find_node` and `find_node_mut` find a node by id.

## A tree of any size

`Tree::show` draws only the rows that overlap the clip rectangle of the `Ui`, so a tree of 100,000 open
rows inside a scroll area costs about as much as a tree of fifty. `Tree::height(rux, &state)` answers how
tall the whole tree is, and the application allocates that much inside the scroll area and hands
`show` a rectangle of that height. `TreeOutcome::rows_drawn` says how many rows were drawn, and a test in
`crates/rux/tests/draw.rs` checks that 100,000 rows draw about a screen of them.

| Builder | What it does |
|---|---|
| `Tree::new(&[TreeNode])` | A tree of these roots, with a checkbox on every row |
| `.checkboxes(bool)` | Draw the checkboxes or leave them out |

Rows are 28 points tall and each level is indented 18 points. Every row has the name of its label for a
screen reader. The arrow is named "Expand" or "Collapse" followed by the label, and the checkbox is named
"Include" followed by the label.

## Where to go next

- [Instruments](instruments.md#key-and-checkbox): `Checkbox`, the key cap with a tick.
- [Instruments](instruments.md#table-and-timeline): `Table`, which draws only the rows in view in the
  same way.
