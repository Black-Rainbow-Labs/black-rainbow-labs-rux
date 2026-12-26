# Unluminous kit

The parts Oblivion took from Unluminous in Oblivion task-3255, so any rux application can look like
Unluminous: the agent chat's prompt, bubbles, header, tool strip, notices, markdown and transcript, the
tab strip, the side list from Unluminous's Settings dialog, and the settings card. Unluminous still draws
its own copies; they were transcribed from `components/agent_chat/`, `file_tabs.rs`, `settings_dialog.rs`
and `settings_kit.rs`.

Storybook: **Components → Unluminous Kit**.

![The Unluminous Kit story in the dark theme](../images/unluminous-kit/dark-neumorphic.png)

<details><summary>The Unluminous Kit story in the light theme</summary>

![The Unluminous Kit story in the light theme](../images/unluminous-kit/light-neumorphic.png)

</details>

## Themes

`Theme::named("unluminous-dark")` and `Theme::named("unluminous-light")` are `dark-neumorphic` and
`light-neumorphic` retoned with Unluminous's default palettes, the way Unluminous's own `theme::retoned_rux`
makes them. The dark one's page is `#1A1F26`, its lane `#1F232A`, a card `#232933`, a well `#1D212A` and its
accent `#489FF8`.

## PromptBox

The carved prompt well. It is one line, 60 points tall, and grows a line at a time to six, after which its
words scroll. Enter sends and Shift+Enter starts a new line. The round send button sits at its right; while
an answer arrives the same place holds stop.

```rust
let height = PromptBox::new(&mut text).hint("Ask about the code").height(rux, rect.width());
let outcome = PromptBox::new(&mut text).hint("Ask about the code").label("Message").busy(answering).show(rux, rect);
if outcome.send { send(std::mem::take(&mut text)); }
if outcome.stop { stop(); }
```

| Builder | What it does |
|---|---|
| `hint(&str)` | The words shown while the box is empty |
| `label(&str)` | The text box's accessibility name |
| `busy(bool)` | The disc is stop, and Enter sends nothing |
| `enabled(bool)` | Typing and sending are refused |
| `id_salt(..)` | The text box's id, so the keyboard stays in it when the layout moves |

`PromptBoxOutcome` has `send`, `stop`, `changed` and `focused`.

## Transcript

A scrolled conversation. It clips **both** egui's painting and the surfaces recorded in rux's chrome to its
rectangle. `Ui::set_clip_rect` does not reach the chrome, so without the second clip a bubble scrolled past
the top of the conversation was drawn over whatever was above it. It follows the newest message until the
person scrolls up, and follows again once they scroll back to the bottom. The caller keeps a
`TranscriptState` between frames; `to_bottom()` goes to the newest message.

```rust
Transcript::new(&mut self.transcript).show(rux, area, |rux, page, seen| {
    let mut pen = Pen::new(page);
    // draw each message with pen.strip(height); skip one whose strip does not intersect `seen`
    pen.used()
});
```

## UserBubble, AgentHeader, ToolRuns, ChatNotice

- `UserBubble::new(words)`: the person's words in a raised bubble at the right, at most four fifths of the
  row. `measure(rux, width)` answers its size. Named `You: <words>`.
- `AgentHeader::new("claude").time("14 s").working(bool)`: the agent's mark in a raised disc with its name;
  an arc turns round the mark while it works. 34 points tall.
- `ToolRuns::new(&runs).open(bool)`: a carved strip, `4 tool calls  oblivion_plans, oblivion_run  3.4 s`,
  with a mark that turns while a call runs, is coral when one failed, and green when all are done. Pressed,
  it answers `toggled`, and the caller opens it to one row a call. `took_words(ms)` writes a time the way
  the strip does.
- `ChatNotice::new(NoticeKind::Working, "Starting claude").detail("7 s")`: a note in a well with a turning
  arc (`Working`), a coral mark and title (`Failed`) or a quiet mark (`Info`).

## Markdown

`Markdown::new(source)` draws what an agent writes: headings, paragraphs (a single line break stays a line
break), bullet and numbered lists nested by indentation, fenced code in a carved well, quotes, rules, tables,
bold, italic, inline code, struck text and links. `layout(rux, width)` lays it out once and answers its
height, and `rux::components::markdown::paint` draws a laid out document, so a transcript can measure a
message without laying it out twice. A pressed link is opened and reported in `MarkdownOutcome::link`.
`code_colour(ink)` draws code
inside a line in that ink with nothing behind it, as Unluminous's own chat does. `rux::components::markdown::parse` answers the blocks, for a caller that wants them.

## Tabs

```rust
let tabs = [Tab::new("Errors and warnings").count("0"), Tab::new("Info").count("14,036")];
if let Some(chosen) = Tabs::new(&tabs, self.tab).show(rux, row).chosen { self.tab = chosen; }
```

Flat tabs on a hairline, as Unluminous's file tabs are. The chosen tab is the strong ink with a short accent
bar under it. A tab can have a mark before its words and a count after them in a small well. Each tab is
named by its label alone. `TABS_HEIGHT` is 36.

## SideNav

```rust
let entries = [NavEntry::Caption("Backups"), NavEntry::item("Plans", Icon::Docs).note("3"), NavEntry::Spacer, NavEntry::item("Settings", Icon::Settings)];
if let Some(index) = SideNav::new(&entries, Some(active)).show(rux, rect).chosen { /* index into entries */ }
```

Small quiet captions with rows under them: a mark, the words and a quiet note at the right. The chosen row
is carved in as a pill and the others wash faintly under the pointer. A `Spacer` sends the rows after it to
the bottom of the rectangle.

## SettingsCard and SettingRow

```rust
let card = Rect::from_min_size(at, Vec2::new(width, SettingsCard::height_for(rows_height)));
let inner = SettingsCard::new("Window").note("2 settings").show(rux, card);
let control = SettingRow::new("Start with Windows").description("The agent starts when you sign in.").show(rux, row);
Switch::new(on).show(rux, control_rect_inside(control));
```

A raised card with a bold title and a quiet note at its right. A row draws its label in a 180 point column
and its description under the control line, and answers the rectangle the control goes in.
`SettingRow::height(rux, width)` includes the description.
