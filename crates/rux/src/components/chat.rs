//! An agent chat's conversation and prompt, from Unluminous's Agent-Chat pane.
//!
//! Oblivion `task-3255`. Unluminous draws its chat in `components/agent_chat/` (`composer.rs`, `message.rs`,
//! `tool_view.rs` and the pane in `mod.rs`); these are the same parts, on rux's chat surfaces, for any
//! application with an agent chat in it:
//!
//! - [`PromptBox`]: the carved prompt well, `border-radius: 30px; padding: 8px 8px 8px 20px`, that grows from
//!   one line to six. Enter sends and Shift+Enter starts a new line. The round 44 point send button sits at
//!   its right, and while an answer arrives the same place holds stop, a coral square on a raised disc.
//! - [`UserBubble`]: what the person said, a raised bubble at the right.
//! - [`AgentHeader`]: the agent's mark and name over its answer, with an arc going round the mark while it
//!   works and how long it has taken at the right.
//! - [`ToolRuns`]: the tool calls of an answer as one carved strip, `4 tool calls  git, search  3.4 s`, which
//!   opens to one row a call.
//! - [`ChatNotice`]: a note in a well with a state mark: the agent is starting, or the turn failed and why.
//! - [`Transcript`]: the scrolled conversation. It clips **both** what egui paints and the surfaces recorded
//!   in rux's chrome, which `Ui::set_clip_rect` alone does not reach, so a bubble scrolled out of the top
//!   is cut at the edge of the transcript rather than drawn over whatever is above it. It follows the
//!   newest message until the person scrolls up, and again once they scroll back to the bottom.
//!
//! Every part reads [`crate::theme::Chat`], so the chat follows whichever pane it is on.

use egui::{Color32, Pos2, Rect, Response, Sense, Vec2};

use super::answer::{chat_raised_sm, chat_well, chat_well_deep};
use super::round::RoundButton;
use super::{interact, pointing, Scrollbar};
use crate::icon::{Icon, Mark};
use crate::text::Style;
use crate::Rux;

/// The prompt well's height with one line in it: the 44 point send disc and eight points above and below.
pub const PROMPT_HEIGHT: f32 = 60.0;
/// The most lines the prompt grows to before its words scroll.
pub const PROMPT_ROWS: usize = 6;
/// `padding-left: 20px` inside the prompt well.
const PROMPT_LEFT: f32 = 20.0;
/// `padding-right: 8px`, and the gap between the words and the disc.
const PROMPT_RIGHT: f32 = 8.0;
const PROMPT_GAP: f32 = 10.0;
/// The send and stop disc.
const DISC: f32 = 44.0;

/// What happened to the prompt this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PromptBoxOutcome {
    /// Enter was pressed, or send was pressed, with words in the box and no answer arriving.
    pub send: bool,
    /// Stop was pressed while an answer was arriving.
    pub stop: bool,
    pub changed: bool,
    pub focused: bool,
}

/// The prompt: a carved well that grows with what is typed, and send or stop at its right.
pub struct PromptBox<'a> {
    text: &'a mut String,
    hint: &'a str,
    label: &'a str,
    busy: bool,
    enabled: bool,
    salt: Option<egui::Id>,
    style: Style,
}

impl<'a> PromptBox<'a> {
    pub fn new(text: &'a mut String) -> Self {
        Self { text, hint: "", label: "Message", busy: false, enabled: true, salt: None, style: Style::sans(14.0).leading(1.45) }
    }

    /// The words shown while the box is empty.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    /// The accessibility name of the text box.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// An answer is arriving: the disc is stop, and Enter sends nothing.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The id of the text box, so the keyboard stays in it when what is around it moves.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = Some(egui::Id::new(salt));
        self
    }

    /// How tall the well is at `width`: one line is [`PROMPT_HEIGHT`], and it grows a line at a time to
    /// [`PROMPT_ROWS`].
    pub fn height(&self, rux: &Rux<'_>, width: f32) -> f32 {
        let line = rux.measure(self.style, "Ag").y;
        let words = if self.text.is_empty() { self.hint } else { self.text.as_str() };
        let wrapped = crate::text::wrapped(rux.painter(), self.style, words, Color32::WHITE, text_width(width)).size().y;
        let shown = wrapped.clamp(line, line * PROMPT_ROWS as f32);
        PROMPT_HEIGHT + shown - line
    }

    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> PromptBoxOutcome {
        let theme = rux.theme();
        chat_well_deep(rux, rect, (rect.height() / 2.0).min(30.0));
        let id = match self.salt {
            Some(salt) => rux.ui.id().with(("rux-prompt", salt)),
            None => rux.ui.id().with("rux-prompt"),
        };
        let focused = rux.ui.memory(|memory| memory.has_focus(id));
        // Enter is taken before the box sees it, so it sends rather than starting a new line. The box is
        // told that only Shift+Enter is its return key.
        // `consume_key` matches Enter whether or not Shift is held, so Shift is looked at first.
        let enter = focused && rux.ctx().input_mut(|input| !input.modifiers.shift && input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let line = rux.measure(self.style, "Ag").y;
        let top = rect.top() + (PROMPT_HEIGHT - line) / 2.0;
        let body = Rect::from_min_max(Pos2::new(rect.left() + PROMPT_LEFT, top), Pos2::new(rect.left() + PROMPT_LEFT + text_width(rect.width()), rect.bottom() - (PROMPT_HEIGHT - line) / 2.0));
        super::field::style_the_box(rux, theme);
        let hint = self.hint;
        let style = self.style;
        let enabled = self.enabled;
        let label = self.label.to_owned();
        let mut child = rux.ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt(("rux-prompt-scroll", id)));
        let response = egui::ScrollArea::vertical()
            .id_salt(("rux-prompt-scroll", id))
            .max_height(body.height())
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .show(&mut child, |ui| {
                ui.add(
                    egui::TextEdit::multiline(self.text)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .desired_width(body.width())
                        .desired_rows(1)
                        .font(style.font())
                        .text_color(theme.ink.i900)
                        .hint_text(egui::RichText::new(hint).font(style.font()))
                        .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter))
                        .interactive(enabled),
                )
            })
            .inner;
        let text = self.text.clone();
        response.widget_info(move || egui::WidgetInfo::text_edit(enabled, "", &text, &label));
        let disc = Rect::from_center_size(Pos2::new(rect.right() - PROMPT_RIGHT - DISC / 2.0, rect.bottom() - PROMPT_HEIGHT / 2.0), Vec2::splat(DISC));
        let has_words = !self.text.trim().is_empty();
        let pressed = match self.busy {
            true => RoundButton::stop("Stop").show(rux, disc).clicked(),
            false => RoundButton::send("Send").enabled(has_words && enabled).show(rux, disc).clicked(),
        };
        PromptBoxOutcome {
            send: !self.busy && has_words && enabled && (enter || pressed),
            stop: self.busy && pressed,
            changed: response.changed(),
            focused: focused || response.has_focus(),
        }
    }
}

/// The width the prompt's words wrap at in a well `width` wide.
fn text_width(width: f32) -> f32 {
    (width - PROMPT_LEFT - PROMPT_GAP - DISC - PROMPT_RIGHT).max(40.0)
}

/// `padding: 10px 16px` inside a bubble.
const BUBBLE_PAD: Vec2 = Vec2::new(16.0, 10.0);
/// `border-radius: 18px`.
const BUBBLE_RADIUS: f32 = 18.0;

/// What the person said: a raised bubble at the right, at most four fifths of the width.
pub struct UserBubble<'a> {
    text: &'a str,
}

impl<'a> UserBubble<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text }
    }

    /// The bubble's size in a row `width` wide.
    pub fn measure(&self, rux: &Rux<'_>, width: f32) -> Vec2 {
        let wrap = (width * 0.8 - BUBBLE_PAD.x * 2.0).max(60.0);
        let galley = crate::text::wrapped(rux.painter(), Style::PROSE, self.text.trim(), Color32::WHITE, wrap);
        galley.size() + BUBBLE_PAD * 2.0
    }

    /// Draw the bubble at the right of `row`, from its top. Returns its response, named "You: <words>".
    pub fn show(self, rux: &mut Rux<'_>, row: Rect) -> Response {
        let theme = rux.theme();
        let size = self.measure(rux, row.width());
        let bubble = Rect::from_min_size(Pos2::new(row.right() - size.x, row.top()), size);
        chat_raised_sm(rux, bubble, BUBBLE_RADIUS);
        let galley = crate::text::wrapped(rux.painter(), Style::PROSE, self.text.trim(), theme.ink.i900, size.x - BUBBLE_PAD.x * 2.0);
        rux.ui.painter().galley(bubble.min + BUBBLE_PAD, galley, theme.ink.i900);
        let response = interact(rux, bubble, "rux-user-bubble", Sense::hover());
        let label = format!("You: {}", self.text.trim());
        response.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label.clone()));
        response
    }
}

/// The row over an answer: the agent's mark in a raised disc, its name, and how long it took.
pub struct AgentHeader<'a> {
    name: &'a str,
    time: &'a str,
    working: bool,
    colour: Option<Color32>,
}

/// The header's height.
pub const AGENT_HEADER_HEIGHT: f32 = 34.0;

impl<'a> AgentHeader<'a> {
    pub fn new(name: &'a str) -> Self {
        Self { name, time: "", working: false, colour: None }
    }

    /// What is written at the right: `14 s`, `working, 6 s`.
    pub fn time(mut self, time: &'a str) -> Self {
        self.time = time;
        self
    }

    /// An arc goes round the mark while the agent works.
    pub fn working(mut self, working: bool) -> Self {
        self.working = working;
        self
    }

    /// The agent's own colour, which its mark and arc are drawn in. The chat's sky when not given.
    pub fn colour(mut self, colour: Color32) -> Self {
        self.colour = Some(colour);
        self
    }

    pub fn show(self, rux: &mut Rux<'_>, row: Rect) -> Response {
        let theme = rux.theme();
        let colour = self.colour.unwrap_or(theme.accent.violet);
        let disc = Rect::from_min_size(Pos2::new(row.left(), row.center().y - 15.0), Vec2::splat(30.0));
        chat_raised_sm(rux, disc, 15.0);
        let centre = disc.center();
        if self.working {
            spin(rux, centre, 11.0, colour);
        }
        rux.mark(Mark::new(Icon::Spark, 13.0).stroke(2.0), centre, colour);
        let name = rux.text(Style::sans(13.0).semibold(), self.name, theme.ink.i900);
        let name_width = name.size().x;
        crate::text::draw_left_centre(rux.painter(), Pos2::new(disc.right() + 10.0, row.center().y), name, theme.ink.i900);
        if !self.time.is_empty() {
            let room = (row.right() - disc.right() - 24.0 - name_width).max(20.0);
            let time = rux.elided(Style::sans(11.5), self.time, theme.ink.i400, room);
            let at = Pos2::new(row.right() - time.size().x, row.center().y);
            crate::text::draw_left_centre(rux.painter(), at, time, theme.ink.i400);
        }
        let response = interact(rux, row, "rux-agent-header", Sense::hover());
        let label = match (self.working, self.time.is_empty()) {
            (true, _) => format!("{} is working", self.name),
            (false, true) => self.name.to_owned(),
            (false, false) => format!("{}, {}", self.name, self.time),
        };
        response.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label.clone()));
        response
    }
}

/// An arc turning round `centre`, which is how a part says it is still going.
fn spin(rux: &mut Rux<'_>, centre: Pos2, radius: f32, colour: Color32) {
    let theme = rux.theme();
    rux.chrome.ring(centre, radius, 2.0, theme.chat.track);
    let turn = match rux.state.is_still() {
        true => 0.0,
        false => {
            rux.ctx().request_repaint();
            let time = rux.ctx().input(|input| input.time);
            ((time / 1.4).fract() * std::f64::consts::TAU) as f32
        }
    };
    let painter = rux.painter().clone();
    crate::icon::paint_arc(&painter, &mut rux.state.icons.borrow_mut(), centre, radius, 2.0, 22.0 / 13.0, turn, colour, colour);
}

/// Where a tool call has got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolState {
    Running,
    Done,
    Failed,
}

/// One tool call in a [`ToolRuns`] strip.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRun {
    pub name: String,
    pub state: ToolState,
    /// How long it took, in milliseconds, when it is known.
    pub took_ms: Option<u64>,
}

/// What happened to a tool strip this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ToolRunsOutcome {
    /// The strip was pressed, so the caller should open or close it.
    pub toggled: bool,
}

/// The strip's height, and a row's when it is open.
const TOOL_STRIP: f32 = 36.0;
const TOOL_ROW: f32 = 24.0;

/// The tool calls of an answer: one carved strip that opens to a row a call.
pub struct ToolRuns<'a> {
    runs: &'a [ToolRun],
    open: bool,
}

impl<'a> ToolRuns<'a> {
    pub fn new(runs: &'a [ToolRun]) -> Self {
        Self { runs, open: false }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// How tall it is, open or closed.
    pub fn height(&self) -> f32 {
        match self.open {
            true => TOOL_STRIP + 6.0 + self.runs.len() as f32 * TOOL_ROW,
            false => TOOL_STRIP,
        }
    }

    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> ToolRunsOutcome {
        let theme = rux.theme();
        let strip = Rect::from_min_size(rect.min, Vec2::new(rect.width(), TOOL_STRIP));
        let response = interact(rux, strip, "rux-tool-runs", Sense::click());
        pointing(rux, &response, true);
        chat_well(rux, Rect::from_min_size(rect.min, Vec2::new(rect.width(), self.height())), 14.0);
        let running = self.runs.iter().any(|run| run.state == ToolState::Running);
        let failed = self.runs.iter().any(|run| run.state == ToolState::Failed);
        let mark = Pos2::new(strip.left() + 18.0, strip.center().y);
        match (running, failed) {
            (true, _) => spin(rux, mark, 6.0, theme.chat.sky),
            (false, true) => rux.chrome.disc(mark, 4.0, theme.chat.slower),
            (false, false) => rux.chrome.disc(mark, 4.0, theme.chat.faster),
        }
        let count = match self.runs.len() {
            1 => "1 tool call".to_owned(),
            n => format!("{n} tool calls"),
        };
        let total: u64 = self.runs.iter().filter_map(|run| run.took_ms).sum();
        let time = (total > 0).then(|| took_words(total)).unwrap_or_default();
        let time_width = rux.measure(Style::mono(11.5), &time).x;
        let mut x = strip.left() + 34.0;
        let words = rux.text(Style::sans(12.5), &count, theme.ink.i500);
        let words_width = words.size().x;
        crate::text::draw_left_centre(rux.painter(), Pos2::new(x, strip.center().y), words, theme.ink.i500);
        x += words_width + 10.0;
        let names = distinct_names(self.runs);
        let room = (strip.right() - 34.0 - time_width - x).max(0.0);
        let names_galley = rux.elided(Style::sans(12.5), &names, theme.ink.i300, room);
        crate::text::draw_left_centre(rux.painter(), Pos2::new(x, strip.center().y), names_galley, theme.ink.i300);
        let time_galley = rux.text(Style::mono(11.5), &time, theme.ink.i300);
        crate::text::draw_left_centre(rux.painter(), Pos2::new(strip.right() - 30.0 - time_width, strip.center().y), time_galley, theme.ink.i300);
        let chevron = if self.open { Icon::ChevDown } else { Icon::ChevRight };
        rux.mark(Mark::new(chevron, 11.0), Pos2::new(strip.right() - 15.0, strip.center().y), theme.ink.i400);
        let label = format!("{count}: {names}");
        response.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone()));
        if self.open {
            self.rows(rux, Rect::from_min_max(Pos2::new(rect.left(), strip.bottom() + 2.0), rect.max));
        }
        ToolRunsOutcome { toggled: response.clicked() }
    }

    /// One row a call: its state, its name, and its time or what became of it.
    fn rows(&self, rux: &mut Rux<'_>, area: Rect) {
        let theme = rux.theme();
        for (index, run) in self.runs.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(area.left(), area.top() + index as f32 * TOOL_ROW), Vec2::new(area.width(), TOOL_ROW));
            let (colour, words) = match run.state {
                ToolState::Running => (theme.chat.sky, "running".to_owned()),
                ToolState::Failed => (theme.chat.slower, "failed".to_owned()),
                ToolState::Done => (theme.chat.faster, run.took_ms.map(|ms| took_words(ms)).unwrap_or_else(|| "done".to_owned())),
            };
            rux.ui.painter().circle_filled(Pos2::new(row.left() + 34.0, row.center().y), 3.0, colour);
            let state = rux.text(Style::mono(11.0), &words, theme.ink.i400);
            let state_width = state.size().x;
            crate::text::draw_left_centre(rux.painter(), Pos2::new(row.right() - 30.0 - state_width, row.center().y), state, theme.ink.i400);
            let name = rux.elided(Style::mono(11.5), &run.name, theme.ink.i500, (row.width() - 90.0 - state_width).max(0.0));
            crate::text::draw_left_centre(rux.painter(), Pos2::new(row.left() + 46.0, row.center().y), name, theme.ink.i500);
            let response = interact(rux, row, &format!("rux-tool-run-{index}"), Sense::hover());
            let label = format!("Tool {} ({words})", run.name);
            response.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label.clone()));
        }
    }
}

/// How long something took, from milliseconds: `0.4 s`, `3.4 s`, `14 s`, `3 min 4 s`.
pub fn took_words(ms: u64) -> String {
    match ms {
        ms if ms < 10_000 => format!("{:.1} s", ms as f64 / 1000.0),
        ms if ms < 60_000 => format!("{} s", ms / 1000),
        ms => format!("{} min {} s", ms / 60_000, (ms / 1000) % 60),
    }
}

/// The names of the calls, each once, in the order they were first made.
fn distinct_names(runs: &[ToolRun]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for run in runs {
        if !seen.contains(&run.name.as_str()) {
            seen.push(&run.name);
        }
    }
    seen.join(", ")
}

/// What a notice is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// Something is under way: an arc turns at the left.
    Working,
    /// Something failed: a coral mark, and the title in coral.
    Failed,
    /// A plain note.
    Info,
}

/// `padding: 10px 14px` inside a notice, and the room its mark takes.
const NOTICE_PAD: Vec2 = Vec2::new(14.0, 10.0);
const NOTICE_MARK: f32 = 28.0;

/// A note in a well: a mark that says its state, a title, and quieter words under it.
pub struct ChatNotice<'a> {
    kind: NoticeKind,
    title: &'a str,
    detail: &'a str,
}

impl<'a> ChatNotice<'a> {
    pub fn new(kind: NoticeKind, title: &'a str) -> Self {
        Self { kind, title, detail: "" }
    }

    pub fn detail(mut self, detail: &'a str) -> Self {
        self.detail = detail;
        self
    }

    /// How tall it is at `width`.
    pub fn height(&self, rux: &Rux<'_>, width: f32) -> f32 {
        let wrap = (width - NOTICE_PAD.x * 2.0 - NOTICE_MARK).max(40.0);
        let title = crate::text::wrapped(rux.painter(), Style::sans(13.0).semibold(), self.title, Color32::WHITE, wrap).size().y;
        let detail = match self.detail.is_empty() {
            true => 0.0,
            false => 2.0 + crate::text::wrapped(rux.painter(), Style::sans(12.0).leading(1.45), self.detail, Color32::WHITE, wrap).size().y,
        };
        title + detail + NOTICE_PAD.y * 2.0
    }

    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> Response {
        let theme = rux.theme();
        chat_well(rux, rect, 16.0);
        let mark = Pos2::new(rect.left() + NOTICE_PAD.x + 8.0, rect.top() + NOTICE_PAD.y + 9.0);
        let title_ink = match self.kind {
            NoticeKind::Working => {
                spin(rux, mark, 7.0, theme.accent.violet);
                theme.ink.i900
            }
            NoticeKind::Failed => {
                rux.chrome.disc(mark, 4.5, theme.chat.slower);
                theme.chat.slower
            }
            NoticeKind::Info => {
                rux.chrome.disc(mark, 4.0, theme.ink.i400);
                theme.ink.i900
            }
        };
        let left = rect.left() + NOTICE_PAD.x + NOTICE_MARK;
        let wrap = (rect.right() - NOTICE_PAD.x - left).max(40.0);
        let title = crate::text::wrapped(rux.painter(), Style::sans(13.0).semibold(), self.title, title_ink, wrap);
        let title_height = title.size().y;
        rux.ui.painter().galley(Pos2::new(left, rect.top() + NOTICE_PAD.y), title, title_ink);
        if !self.detail.is_empty() {
            let detail = crate::text::wrapped(rux.painter(), Style::sans(12.0).leading(1.45), self.detail, theme.ink.i400, wrap);
            rux.ui.painter().galley(Pos2::new(left, rect.top() + NOTICE_PAD.y + title_height + 2.0), detail, theme.ink.i400);
        }
        let response = interact(rux, rect, "rux-chat-notice", Sense::hover());
        let label = match self.detail.is_empty() {
            true => self.title.to_owned(),
            false => format!("{}. {}", self.title, self.detail),
        };
        response.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label.clone()));
        response
    }
}

/// Where a transcript is scrolled to, kept by the caller between frames.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TranscriptState {
    pub offset: f32,
    /// How tall the conversation was last frame.
    pub content: f32,
    /// Whether it keeps the newest message in view. Scrolling up turns it off and scrolling back to the
    /// bottom turns it on.
    pub follow: bool,
}

impl Default for TranscriptState {
    fn default() -> Self {
        Self { offset: 0.0, content: 0.0, follow: true }
    }
}

impl TranscriptState {
    /// Go to the newest message and keep following.
    pub fn to_bottom(&mut self) {
        self.follow = true;
        self.offset = f32::MAX;
    }
}

/// The width kept at the right of a transcript for its scrollbar.
pub const TRANSCRIPT_GUTTER: f32 = 12.0;

/// A scrolled conversation, clipped to its rectangle.
pub struct Transcript<'s> {
    state: &'s mut TranscriptState,
}

impl<'s> Transcript<'s> {
    pub fn new(state: &'s mut TranscriptState) -> Self {
        Self { state }
    }

    /// Draw the conversation into `area`. `draw` is given the rectangle to lay it out in, already lifted
    /// by the scroll, and the part of it that can be seen, and returns the height it used.
    pub fn show(self, rux: &mut Rux<'_>, area: Rect, draw: impl FnOnce(&mut Rux<'_>, Rect, Rect) -> f32) {
        let state = self.state;
        let bar = Scrollbar::new(area, state.content.max(1.0));
        let bottom = (state.content - area.height()).max(0.0);
        let at = state.offset.min(bottom);
        let grabbed = bar.grab(rux, at);
        let inside = rux.pointer().is_some_and(|pointer| area.contains(pointer));
        let wheel = if inside { rux.ctx().input(|input| input.smooth_scroll_delta.y) } else { 0.0 };
        // A wheel turned up, or the bar dragged up, stops the following; reaching the bottom starts it again.
        if wheel > 0.0 || grabbed < at - 0.5 {
            state.follow = false;
        }
        state.offset = match state.follow {
            true => bottom,
            false => (grabbed - wheel).clamp(0.0, bottom),
        };
        if state.offset >= bottom - 1.0 {
            state.follow = true;
        }
        let was = rux.ui.clip_rect();
        rux.ui.set_clip_rect(area.intersect(was));
        rux.chrome.clip(area, 0.0);
        let page = Rect::from_min_size(Pos2::new(area.left(), area.top() - state.offset), Vec2::new((area.width() - TRANSCRIPT_GUTTER).max(1.0), area.height()));
        let used = draw(rux, page, area);
        rux.chrome.unclip();
        rux.ui.set_clip_rect(was);
        bar.paint(rux, state.offset);
        let grew = (used - state.content).abs() > 0.5;
        state.content = used;
        if state.follow && grew {
            state.offset = (used - area.height()).max(0.0);
            rux.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_are_listed_once_in_order() {
        let run = |name: &str| ToolRun { name: name.into(), state: ToolState::Done, took_ms: None };
        assert_eq!(distinct_names(&[run("plans"), run("run"), run("plans")]), "plans, run");
    }

    #[test]
    fn the_prompt_words_leave_room_for_the_disc() {
        assert_eq!(text_width(400.0), 400.0 - 20.0 - 10.0 - 44.0 - 8.0);
    }
}
