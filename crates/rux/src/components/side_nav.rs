//! A side navigation list, from the sidebar of Unluminous's Settings dialog.
//!
//! Oblivion `task-3255`. Unluminous's `components/settings_dialog.rs` lists its pages as small quiet section
//! captions with rows under them: a mark, the page's name, and the chosen row carved into the sidebar as a
//! pill. A row under the pointer gets a faint wash. The same list is a window's main navigation, with a
//! [`NavEntry::Spacer`] to push the last rows, such as Settings, to the bottom.

use egui::{Pos2, Rect, Sense, Vec2};

use super::answer::chat_well;
use super::{hovering, interact, pointing};
use crate::icon::{Icon, Mark};
use crate::text::Style;
use crate::Rux;

/// A row's height, and the radius of the carved pill under the chosen one.
pub const NAV_ROW: f32 = 34.0;
/// A caption's height.
const NAV_CAPTION: f32 = 30.0;
/// Between two rows.
const NAV_GAP: f32 = 2.0;

/// One entry of a side navigation list.
#[derive(Debug, Clone, PartialEq)]
pub enum NavEntry<'a> {
    /// A small quiet heading over the rows after it.
    Caption(&'a str),
    /// A row a person can choose: a mark, the words, and a quiet note at the right such as `3` or `1 running`.
    Item { label: &'a str, mark: Icon, note: Option<String> },
    /// The rows after this go to the bottom of the list.
    Spacer,
}

impl<'a> NavEntry<'a> {
    pub fn item(label: &'a str, mark: Icon) -> Self {
        NavEntry::Item { label, mark, note: None }
    }

    /// The same row with a note at its right.
    pub fn note(self, note: impl Into<String>) -> Self {
        match self {
            NavEntry::Item { label, mark, .. } => NavEntry::Item { label, mark, note: Some(note.into()) },
            other => other,
        }
    }

    fn height(&self) -> f32 {
        match self {
            NavEntry::Caption(_) => NAV_CAPTION,
            NavEntry::Item { .. } => NAV_ROW,
            NavEntry::Spacer => 0.0,
        }
    }
}

/// What happened to the list this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SideNavOutcome {
    /// The index into the entries of a row that was pressed.
    pub chosen: Option<usize>,
}

/// A side navigation list.
pub struct SideNav<'a> {
    entries: &'a [NavEntry<'a>],
    active: Option<usize>,
}

impl<'a> SideNav<'a> {
    /// `active` is an index into `entries`.
    pub fn new(entries: &'a [NavEntry<'a>], active: Option<usize>) -> Self {
        Self { entries, active }
    }

    /// The height of every entry, with no room taken by a spacer.
    pub fn measure(&self, _rux: &Rux<'_>) -> Vec2 {
        let rows: f32 = self.entries.iter().map(NavEntry::height).sum();
        Vec2::new(190.0, rows + NAV_GAP * self.entries.len().saturating_sub(1) as f32)
    }

    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> SideNavOutcome {
        let mut outcome = SideNavOutcome::default();
        let split = self.entries.iter().position(|entry| *entry == NavEntry::Spacer).unwrap_or(self.entries.len());
        let mut y = rect.top();
        for index in 0..split {
            y = self.entry(rux, rect, index, y, &mut outcome) + NAV_GAP;
        }
        let tail: f32 = self.entries[split..].iter().map(|entry| entry.height() + NAV_GAP).sum();
        let mut y = (rect.bottom() - tail + NAV_GAP).max(y);
        for index in split..self.entries.len() {
            y = self.entry(rux, rect, index, y, &mut outcome) + NAV_GAP;
        }
        outcome
    }

    /// Draw one entry from `y`. Returns where it ends.
    fn entry(&self, rux: &mut Rux<'_>, rect: Rect, index: usize, y: f32, outcome: &mut SideNavOutcome) -> f32 {
        let entry = &self.entries[index];
        let row = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(rect.width(), entry.height()));
        match entry {
            NavEntry::Caption(words) => {
                let ink = rux.theme().ink.i300;
                let galley = rux.elided(Style::sans(11.0).medium(), words, ink, row.width() - 24.0);
                crate::text::draw_left_centre(rux.painter(), Pos2::new(row.left() + 12.0, row.bottom() - 10.0), galley, ink);
            }
            NavEntry::Item { label, mark, note } => {
                if self.item(rux, row, label, *mark, note.as_deref(), self.active == Some(index), index) {
                    outcome.chosen = Some(index);
                }
            }
            NavEntry::Spacer => {}
        }
        row.bottom()
    }

    /// One row. Returns whether it was pressed.
    #[allow(clippy::too_many_arguments)]
    fn item(&self, rux: &mut Rux<'_>, row: Rect, label: &str, mark: Icon, note: Option<&str>, chosen: bool, index: usize) -> bool {
        let theme = rux.theme();
        let response = interact(rux, row, &format!("rux-side-nav-{index}"), Sense::click());
        pointing(rux, &response, true);
        let hovered = hovering(rux, &response);
        if chosen {
            chat_well(rux, row, NAV_ROW / 2.0);
        } else if hovered {
            rux.wash(row, NAV_ROW / 2.0, theme.interaction.hover);
        }
        let ink = match (chosen, hovered) {
            (true, _) => theme.ink.i900,
            (false, true) => theme.ink.i700,
            (false, false) => theme.ink.i500,
        };
        let middle = row.center().y;
        rux.mark(Mark::new(mark, 15.0), Pos2::new(row.left() + 20.0, middle), if chosen { theme.accent.blue } else { ink });
        let note_width = note.map(|n| rux.measure(Style::sans(11.0), n).x + 12.0).unwrap_or(0.0);
        let words = rux.elided(Style::sans(13.0).medium(), label, ink, (row.width() - 36.0 - 12.0 - note_width).max(0.0));
        crate::text::draw_left_centre(rux.painter(), Pos2::new(row.left() + 36.0, middle), words, ink);
        if let Some(note) = note {
            let galley = rux.text(Style::sans(11.0), note, theme.ink.i400);
            let at = Pos2::new(row.right() - 12.0 - galley.size().x, middle);
            crate::text::draw_left_centre(rux.painter(), at, galley, theme.ink.i400);
        }
        let name = label.to_owned();
        response.widget_info(move || egui::WidgetInfo::selected(egui::WidgetType::Button, true, chosen, name.clone()));
        response.clicked()
    }
}
