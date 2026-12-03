# Toasts

A toast is a small card that tells a person something happened without taking the keyboard or the pointer
from what they were doing. `Toasts` is the queue, and `ToastStack` draws it at the bottom right of the
window.

Storybook: **Components → Toast**.

## Toast and ToastStack

![The Toast story in the dark theme: one card of each kind stacked at the bottom right](../images/toast/dark-neumorphic.png)

<details><summary>The Toast story in the light theme</summary>

![The Toast story in the light theme](../images/toast/light-neumorphic.png)

</details>

```rust
struct App { toasts: Toasts }

// When something happens:
let now = Toasts::now(ctx);
self.toasts.push(ToastKind::Success, "Backup finished", "4,212 files in 6 minutes.", now);

// Once a frame, after the pages are drawn:
let outcome = ToastStack::new(&mut self.toasts).show(rux, window, now);
```

The queue belongs to the application and is passed by `&mut`. `Toasts` never reads a clock. Every method
that needs the time is given `now` in seconds. `Toasts::now(ctx)` reads the time `egui` has run for, and a
test passes any number it likes.

`ToastStack::show` takes expired notices out of the queue, draws the cards with the newest at the bottom,
and answers a `ToastOutcome`. It asks `egui` for a frame at the moment the next notice expires, so a card
goes on time with nothing else moving in the window. The stack is drawn on one overlay layer, like a
menu. The cards sit above every page, and the pointer is blocked only inside the rectangle that holds the stack.

| Kind | Mark and color | Stays for |
|---|---|---|
| `ToastKind::Info` | The letter i, `accent.blue` | 5 seconds |
| `ToastKind::Success` | A tick, `semantic.success` | 4 seconds |
| `ToastKind::Warning` | An exclamation mark, `semantic.warning` | 8 seconds |
| `ToastKind::Error` | A cross, `semantic.danger` | 12 seconds |

| `Toasts` method | What it does |
|---|---|
| `Toasts::new()`, `Toasts::with_limit(n)` | An empty queue. The oldest cards go when there are more than the limit, which is 4 by default |
| `push(kind, title, body, now)` | Adds a notice and answers its id. `body` may be empty |
| `push_toast(Toast)` | Adds a notice built by hand. `Toast::lasting(seconds)` and `Toast::sticky()` replace the life of its kind |
| `expire(now)` | Takes out the notices whose time is up and answers their ids |
| `dismiss(id)`, `clear()` | Takes out one notice, or all of them |
| `items()`, `len()`, `is_empty()`, `next_expiry()` | Reads the queue |

`ToastOutcome::dismissed` holds the ids of the notices a person closed with the cross, and
`ToastOutcome::expired` holds the ids of the notices whose time was up. Both are already out of the queue.

A card is named for a screen reader as its kind, its title and its body, such as
"Error: Backup failed. The disk is full". The close button is named "Dismiss" followed by the title. A
body longer than four lines is cut with an ellipsis.

## Where to go next

- [Title bar](title-bar.md): the bar at the top of the same window.
- [Dialogs](modal.md): `Modal`, for something that needs an answer instead of a notice.
