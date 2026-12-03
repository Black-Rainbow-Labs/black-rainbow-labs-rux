//! Transient notification cards, stacked at a corner of the window.
//!
//! A toast tells a person that something happened without taking the keyboard or the pointer from what
//! they were doing. Each card has a mark and a color for its kind (information, success, warning or
//! error), a title, an optional body, and a close button. Cards go away by themselves after a time that
//! depends on the kind.
//!
//! The queue is the application's. [`Toasts`] holds the notices and the rules about which are kept, and
//! it never reads a clock: every method that needs the time is handed `now` in seconds. An application
//! passes `ctx.input(|input| input.time)`, which is what [`Toasts::now`] reads, and a test passes any
//! number it likes. [`ToastStack::show`] draws the queue and answers which notices were dismissed and
//! which expired. It draws the whole stack on one overlay layer, like a menu, so the cards sit above every
//! page, and the pointer is blocked only inside the rectangle that holds the stack.

use egui::{Color32, Pos2, Rect, Sense, Vec2, WidgetInfo, WidgetType};

use super::ChipButton;
use crate::icon::{Icon, Mark};
use crate::text::Style;
use crate::Rux;

/// How wide a card is, how far in from the corner the stack starts, and the room round a card's words.
const WIDTH: f32 = 340.0;
const MARGIN: f32 = 16.0;
const GAP: f32 = 10.0;
const PAD: f32 = 14.0;
/// The disc holding a card's mark, and the round close button.
const MARK_DISC: f32 = 26.0;
const CLOSE: f32 = 24.0;
/// The most lines of a card's body that are drawn. The rest is cut with an ellipsis.
const BODY_ROWS: usize = 4;
/// A card's title, and its body.
const TITLE: Style = Style::sans(13.0).semibold();
const BODY: Style = Style::sans(12.0).leading(1.4);

/// What kind of notice a toast is, which decides its mark, its color and how long it stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    /// Something a person may want to know. Seconds: 5.
    Info,
    /// Something that worked. Seconds: 4.
    Success,
    /// Something that needs attention but did not fail. Seconds: 8.
    Warning,
    /// Something that failed. Seconds: 12.
    Error,
}

impl ToastKind {
    /// How many seconds a toast of this kind stays before it expires. A caller can replace this for
    /// one toast with [`Toast::lasting`] or [`Toast::sticky`].
    pub fn default_life(self) -> f64 {
        match self {
            ToastKind::Info => 5.0,
            ToastKind::Success => 4.0,
            ToastKind::Warning => 8.0,
            ToastKind::Error => 12.0,
        }
    }

    /// The accessibility word that begins a toast's name, so a screen reader says what kind it is.
    pub fn word(self) -> &'static str {
        match self {
            ToastKind::Info => "Information",
            ToastKind::Success => "Success",
            ToastKind::Warning => "Warning",
            ToastKind::Error => "Error",
        }
    }
}

/// One notice in the queue.
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    /// Which notice this is, given by [`Toasts::push`]. A dismissal and an expiry report it.
    pub id: u64,
    pub kind: ToastKind,
    pub title: String,
    pub body: String,
    /// The time it was pushed, in seconds on the clock the caller uses.
    pub born: f64,
    /// How many seconds it stays, or `None` when only a person takes it away.
    pub life: Option<f64>,
}

impl Toast {
    /// A toast that stays this many seconds instead of its kind's usual time.
    pub fn lasting(mut self, seconds: f64) -> Self {
        self.life = Some(seconds);
        self
    }

    /// A toast that stays until it is dismissed.
    pub fn sticky(mut self) -> Self {
        self.life = None;
        self
    }

    /// Whether this toast has stayed its whole life at time `now`.
    pub fn is_expired(&self, now: f64) -> bool {
        self.life.is_some_and(|life| now - self.born >= life)
    }

    /// The toast's name for a screen reader: its kind, its title and its body.
    pub fn name(&self) -> String {
        match self.body.is_empty() {
            true => format!("{}: {}", self.kind.word(), self.title),
            false => format!("{}: {}. {}", self.kind.word(), self.title, self.body),
        }
    }
}

/// The notices an application is holding, oldest first.
///
/// Nothing here draws, and nothing reads a clock, so every rule about what is kept is a test with no
/// window.
#[derive(Debug, Clone, PartialEq)]
pub struct Toasts {
    items: Vec<Toast>,
    next_id: u64,
    limit: usize,
}

impl Default for Toasts {
    fn default() -> Self {
        Self::new()
    }
}

impl Toasts {
    /// The most cards a stack holds before the oldest go. Four fit at the corner of a small window.
    pub const DEFAULT_LIMIT: usize = 4;

    /// An empty queue that holds [`Toasts::DEFAULT_LIMIT`] cards.
    pub fn new() -> Self {
        Self { items: Vec::new(), next_id: 1, limit: Self::DEFAULT_LIMIT }
    }

    /// An empty queue that holds at most `limit` cards. A limit of zero holds none.
    pub fn with_limit(limit: usize) -> Self {
        Self { limit, ..Self::new() }
    }

    /// The time `egui` has run for, in seconds, which is a clock every frame agrees on.
    ///
    /// @param ctx - the `egui` context
    pub fn now(ctx: &egui::Context) -> f64 {
        ctx.input(|input| input.time)
    }

    /// Add a notice, and answer its id. The oldest cards go when there are more than the limit.
    ///
    /// @param kind - what kind of notice it is
    /// @param title - the heading, one line
    /// @param body - the sentences under the heading, which may be empty
    /// @param now - the time in seconds, which its life is counted from
    pub fn push(&mut self, kind: ToastKind, title: &str, body: &str, now: f64) -> u64 {
        let toast = Toast {
            id: self.next_id,
            kind,
            title: title.to_owned(),
            body: body.to_owned(),
            born: now,
            life: Some(kind.default_life()),
        };
        self.push_toast(toast)
    }

    /// Add a notice built by hand, for one whose life is not its kind's usual one. Its id is replaced
    /// with the next free one.
    pub fn push_toast(&mut self, mut toast: Toast) -> u64 {
        toast.id = self.next_id;
        self.next_id += 1;
        let id = toast.id;
        self.items.push(toast);
        while self.items.len() > self.limit {
            self.items.remove(0);
        }
        id
    }

    /// Take away every notice whose time is up, and answer their ids.
    ///
    /// @param now - the time in seconds
    pub fn expire(&mut self, now: f64) -> Vec<u64> {
        let gone: Vec<u64> =
            self.items.iter().filter(|toast| toast.is_expired(now)).map(|toast| toast.id).collect();
        self.items.retain(|toast| !toast.is_expired(now));
        gone
    }

    /// Take away the notice with this id. Answers whether there was one.
    pub fn dismiss(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|toast| toast.id != id);
        self.items.len() != before
    }

    /// Take away every notice.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// The notices, oldest first.
    pub fn items(&self) -> &[Toast] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The soonest time any notice expires, or `None` when none of them ever does.
    pub fn next_expiry(&self) -> Option<f64> {
        self.items.iter().filter_map(|toast| toast.life.map(|life| toast.born + life)).reduce(f64::min)
    }
}

/// What a stack reports for one frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToastOutcome {
    /// The ids of the notices a person dismissed with the close button. They are already out of the queue.
    pub dismissed: Vec<u64>,
    /// The ids of the notices whose time was up. They are already out of the queue.
    pub expired: Vec<u64>,
}

/// The stack of cards at a corner of an area.
pub struct ToastStack<'a> {
    toasts: &'a mut Toasts,
}

impl<'a> ToastStack<'a> {
    /// Draw this queue.
    pub fn new(toasts: &'a mut Toasts) -> Self {
        Self { toasts }
    }

    /// Draw the cards into the bottom right corner of `area`, newest at the bottom, and answer which
    /// were dismissed and which expired.
    ///
    /// Expired notices are taken out of the queue before anything is drawn. When a notice will expire
    /// later, this asks `egui` for a frame at that moment, so a card goes on time with nothing else
    /// moving in the window.
    ///
    /// @param rux - where to draw
    /// @param area - the part of the window the stack sits in, usually the whole window
    /// @param now - the time in seconds, from [`Toasts::now`]
    pub fn show(self, rux: &mut Rux<'_>, area: Rect, now: f64) -> ToastOutcome {
        let mut outcome = ToastOutcome { expired: self.toasts.expire(now), ..Default::default() };
        if let Some(due) = self.toasts.next_expiry() {
            let wait = (due - now).max(0.0) + 0.02;
            rux.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
        let mut bottom = area.bottom() - rux.z(MARGIN);
        let mut cards: Vec<(Toast, Rect)> = Vec::new();
        for toast in self.toasts.items().iter().rev() {
            let card = card_rect(rux, area, bottom, toast);
            if card.top() < area.top() {
                break;
            }
            bottom = card.top() - rux.z(GAP);
            cards.push((toast.clone(), card));
        }
        if let Some(first) = cards.first() {
            let all = cards.iter().fold(first.1, |all, (_, card)| all.union(*card));
            // One layer for the whole stack, so the shadow of one card is never drawn over its neighbor.
            let id = egui::Id::new("rux-toast-stack");
            outcome.dismissed = rux.overlay(id, all, egui::Order::Foreground, |rux| {
                cards.iter().filter(|(toast, card)| draw_card(rux, toast, *card)).map(|(toast, _)| toast.id).collect()
            });
        }
        for id in &outcome.dismissed {
            self.toasts.dismiss(*id);
        }
        outcome
    }
}

/// The color a kind is drawn in, read from the theme.
fn kind_color(rux: &Rux<'_>, kind: ToastKind) -> Color32 {
    let theme = rux.theme();
    match kind {
        ToastKind::Info => theme.accent.blue,
        ToastKind::Success => theme.semantic.success,
        ToastKind::Warning => theme.semantic.warning,
        ToastKind::Error => theme.semantic.danger,
    }
}

/// The body laid out in `width`, cut to [`BODY_ROWS`] lines with an ellipsis.
fn body_galley(rux: &Rux<'_>, text: &str, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let style = rux.zs(BODY);
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), style.format(color));
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(1.0),
        max_rows: BODY_ROWS,
        break_anywhere: false,
        overflow_character: Some('\u{2026}'),
    };
    rux.painter().layout_job(job)
}

/// How far in from a card's left edge its words start, and how wide they may run.
fn words_span(rux: &Rux<'_>) -> (f32, f32) {
    let left = rux.z(PAD + MARK_DISC + 10.0);
    let right_room = rux.z(PAD + CLOSE + 8.0);
    (left, rux.z(WIDTH) - left - right_room)
}

/// Where a card goes, with its bottom edge at `bottom` and its right edge `MARGIN` in from `area`.
fn card_rect(rux: &Rux<'_>, area: Rect, bottom: f32, toast: &Toast) -> Rect {
    let width = rux.z(WIDTH).min(area.width() - rux.z(MARGIN) * 2.0).max(rux.z(120.0));
    let (_, room) = words_span(rux);
    let title = rux.measure(rux.zs(TITLE), &toast.title).y;
    let body = match toast.body.is_empty() {
        true => 0.0,
        false => body_galley(rux, &toast.body, Color32::WHITE, room).size().y + rux.z(2.0),
    };
    let height = (rux.z(PAD) * 2.0 + title + body).max(rux.z(PAD) * 2.0 + rux.z(MARK_DISC));
    Rect::from_min_size(
        Pos2::new(area.right() - rux.z(MARGIN) - width, bottom - height),
        Vec2::new(width, height),
    )
}

/// Draw one card, inside the stack's overlay layer. Answers whether its close button was pressed.
fn draw_card(rux: &mut Rux<'_>, toast: &Toast, card: Rect) -> bool {
    let id = egui::Id::new(("rux-toast", toast.id));
    let name = toast.name();
    let close_name = format!("Dismiss {}", toast.title);
    let theme = rux.theme();
    rux.chrome.surface(card, theme.radius.lg, theme.surface.s1, theme.elevation.modal);
    let hit = rux.ui.interact(card, id.with("card"), Sense::hover());
    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name.clone()));
    draw_mark(rux, toast.kind, card);
    draw_words(rux, toast, card);
    let side = rux.z(CLOSE);
    let close = Rect::from_center_size(
        Pos2::new(card.right() - rux.z(PAD) - side / 2.0, card.top() + rux.z(PAD) + rux.z(MARK_DISC) / 2.0),
        Vec2::splat(side),
    );
    ChipButton::new(Icon::X, CLOSE, &close_name).mark(9.0, Some(1.8)).show(rux, close).clicked()
}

/// The disc at the card's left with the kind's mark in it, in the kind's color.
fn draw_mark(rux: &mut Rux<'_>, kind: ToastKind, card: Rect) {
    let theme = rux.theme();
    let side = rux.z(MARK_DISC);
    let disc = Rect::from_min_size(
        Pos2::new(card.left() + rux.z(PAD), card.top() + rux.z(PAD)),
        Vec2::splat(side),
    );
    rux.chrome.surface(disc, side / 2.0, theme.surface.sunken, theme.elevation.pressed_sm);
    let color = kind_color(rux, kind);
    match kind {
        ToastKind::Success => rux.mark(Mark::new(Icon::Check, rux.z(13.0)).stroke(2.2), disc.center(), color),
        ToastKind::Error => rux.mark(Mark::new(Icon::X, rux.z(11.0)).stroke(2.2), disc.center(), color),
        ToastKind::Info | ToastKind::Warning => {
            let letter = if kind == ToastKind::Info { "i" } else { "!" };
            let style = rux.zs(Style::sans(14.0).bold());
            let galley = rux.text(style, letter, color);
            let at = disc.center() - galley.size() / 2.0;
            rux.painter().galley(at, galley, color);
        }
    }
}

/// The title, and the body under it.
fn draw_words(rux: &mut Rux<'_>, toast: &Toast, card: Rect) {
    let theme = rux.theme();
    let (left, room) = words_span(rux);
    let style = rux.zs(TITLE);
    let title = rux.elided(style, &toast.title, theme.ink.i900, room);
    let top = card.top() + rux.z(PAD);
    let title_height = title.size().y;
    let centered = top + ((rux.z(MARK_DISC) - title_height) / 2.0).max(0.0);
    rux.painter().galley(Pos2::new(card.left() + left, centered.round()), title, theme.ink.i900);
    if !toast.body.is_empty() {
        let body = body_galley(rux, &toast.body, theme.ink.i500, room);
        let below = (top + title_height).max(centered + title_height) + rux.z(2.0);
        rux.painter().galley(Pos2::new(card.left() + left, below.round()), body, theme.ink.i500);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toast_expires_after_the_life_of_its_kind() {
        let mut toasts = Toasts::new();
        let info = toasts.push(ToastKind::Info, "Saved", "", 100.0);
        let error = toasts.push(ToastKind::Error, "Backup failed", "The disk is full", 100.0);
        assert!(toasts.expire(104.9).is_empty());
        assert_eq!(toasts.expire(105.0), vec![info]);
        assert_eq!(toasts.len(), 1);
        assert_eq!(toasts.expire(112.0), vec![error]);
        assert!(toasts.is_empty());
    }

    #[test]
    fn a_sticky_toast_never_expires_and_a_lasting_one_uses_its_own_time() {
        let mut toasts = Toasts::new();
        let sticky = toasts.push_toast(Toast {
            id: 0,
            kind: ToastKind::Warning,
            title: "Disk almost full".into(),
            body: String::new(),
            born: 0.0,
            life: Some(1.0),
        }.sticky());
        let short = toasts.push_toast(Toast {
            id: 0,
            kind: ToastKind::Info,
            title: "Hello".into(),
            body: String::new(),
            born: 0.0,
            life: None,
        }.lasting(2.0));
        assert_eq!(toasts.expire(1000.0), vec![short]);
        assert_eq!(toasts.items()[0].id, sticky);
        assert_eq!(toasts.next_expiry(), None);
    }

    #[test]
    fn the_oldest_go_when_the_queue_is_over_its_limit() {
        let mut toasts = Toasts::with_limit(2);
        let first = toasts.push(ToastKind::Info, "One", "", 0.0);
        let second = toasts.push(ToastKind::Info, "Two", "", 0.0);
        let third = toasts.push(ToastKind::Info, "Three", "", 0.0);
        let ids: Vec<u64> = toasts.items().iter().map(|toast| toast.id).collect();
        assert_eq!(ids, vec![second, third]);
        assert!(!ids.contains(&first));
    }

    #[test]
    fn a_dismissal_takes_away_one_notice_and_says_whether_it_was_there() {
        let mut toasts = Toasts::new();
        let one = toasts.push(ToastKind::Success, "Done", "", 0.0);
        assert!(toasts.dismiss(one));
        assert!(!toasts.dismiss(one));
    }

    #[test]
    fn the_soonest_expiry_is_the_earliest_born_plus_life() {
        let mut toasts = Toasts::new();
        toasts.push(ToastKind::Error, "Late", "", 10.0);
        toasts.push(ToastKind::Success, "Soon", "", 11.0);
        assert_eq!(toasts.next_expiry(), Some(15.0));
    }

    #[test]
    fn the_accessibility_name_says_the_kind_the_title_and_the_body() {
        let mut toasts = Toasts::new();
        toasts.push(ToastKind::Error, "Backup failed", "The disk is full", 0.0);
        toasts.push(ToastKind::Info, "Saved", "", 0.0);
        assert_eq!(toasts.items()[0].name(), "Error: Backup failed. The disk is full");
        assert_eq!(toasts.items()[1].name(), "Information: Saved");
    }
}
