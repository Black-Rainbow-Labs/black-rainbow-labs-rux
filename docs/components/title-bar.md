# Title bar

`TitleBar` is the bar along the top of a window that has no operating system title bar. An application
turns the window's decorations off, draws this bar in their place, and gets the same behavior back: a drag
moves the window, a double click toggles maximize, and three buttons minimize, maximize or restore, and
close.

Storybook: **Components → Title Bar**.

## TitleBar

![The Title Bar story in the dark theme: the bar with its three buttons, and a maximized bar with a long title](../images/title-bar/dark-neumorphic.png)

<details><summary>The Title Bar story in the light theme</summary>

![The Title Bar story in the light theme](../images/title-bar/light-neumorphic.png)

</details>

```rust
let bar = TitleBar::new("Oblivion").icon(Icon::Database).maximized(self.maximized);
let height = bar.measure(rux).y;
let outcome = bar.show(rux, Rect::from_min_size(rect.min, Vec2::new(rect.width(), height)));
outcome.apply(rux.ctx());
```

`TitleBar` decides nothing about the window. `show` draws the bar and answers a `TitleBarOutcome`.
`TitleBarOutcome::apply(ctx)` turns that answer into `egui` viewport commands, so most applications write
the three lines above and nothing else. An application that wants different behavior reads the fields
instead and does not call `apply`.

| Builder | What it does |
|---|---|
| `TitleBar::new(&str)` | A bar with this title. A title too long for the room is cut with an ellipsis |
| `.icon(Icon)` | The mark drawn in the slot at the left |
| `.maximized(bool)` | Whether the window is maximized now. The middle button draws two squares and is named "Restore" when it is |

| `TitleBarOutcome` field | What it holds |
|---|---|
| `action` | `Some(TitleBarAction::Minimize)`, `ToggleMaximize` or `Close` in the frame a button was pressed. A double click on the empty part of the bar is `ToggleMaximize` |
| `drag_started` | A press on the empty part of the bar moved far enough to start dragging the window |
| `slot` | The rectangle of the slot at the left, for an application that paints its own logo there |

`apply` sends `ViewportCommand::StartDrag` for a drag, `Minimized(true)` for minimize, `Maximized(!now)`
for maximize and restore, where `now` is what the viewport reports, and `Close` for close. A close handler
in the application can still cancel the close.

Every control has a name for a screen reader. The buttons are "Minimize", "Maximize" or "Restore", and
"Close". The empty part of the bar is "Move window". `button_name(action, maximized)` answers the name.

The bar is 36 points tall and each button is 46 points wide, which is the width Windows gives its own. On
a phone `measure` answers at least the minimum touch target.

## Where to go next

- [Toasts](toasts.md): the notification cards that stack at a corner of the same window.
- [Navigation](navigation.md): `TopNav`, the bar that goes under this one.
