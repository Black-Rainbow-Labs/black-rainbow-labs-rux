//! A card of settings, from Unluminous's Settings pages.
//!
//! Oblivion `task-3255`. Unluminous's `components/settings_kit.rs` draws each group of settings as a raised
//! card with a bold title, rows of a label at the left and its control at the right, and quiet words under a
//! row that say what it does. [`SettingsCard`] is the card and its title, and answers the rectangle under the
//! title to lay rows in. [`SettingRow`] is one row: it draws the label and the description and answers the
//! rectangle its control goes in.

use egui::{Color32, Pos2, Rect, Vec2};

use super::answer::chat_card;
use crate::text::Style;
use crate::Rux;

/// `border-radius: 22px`.
const CARD_RADIUS: f32 = 22.0;
/// `padding: 16px 20px`.
const CARD_PAD: Vec2 = Vec2::new(20.0, 16.0);
/// The title's line and the gap under it.
const TITLE: f32 = 20.0;
const TITLE_GAP: f32 = 12.0;
/// A row's control line.
pub const SETTING_ROW: f32 = 40.0;
/// The label column of a row, unless a row is given another.
pub const LABEL_WIDTH: f32 = 180.0;
/// The words under a row.
const DESCRIPTION: Style = Style::sans(12.0).leading(1.45);

/// A raised card with a title.
pub struct SettingsCard<'a> {
    title: &'a str,
    note: &'a str,
}

impl<'a> SettingsCard<'a> {
    pub fn new(title: &'a str) -> Self {
        Self { title, note: "" }
    }

    /// Quiet words at the right of the title: `RUNNING`, `2 of 3`.
    pub fn note(mut self, note: &'a str) -> Self {
        self.note = note;
        self
    }

    /// The card's height for `content` points of rows under its title.
    pub fn height_for(content: f32) -> f32 {
        let title = TITLE + TITLE_GAP;
        CARD_PAD.y * 2.0 + title + content
    }

    /// Draw the card filling `rect`. Returns the rectangle under the title to lay rows in.
    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> Rect {
        let theme = rux.theme();
        chat_card(rux, rect, CARD_RADIUS);
        let inner = Rect::from_min_max(rect.min + CARD_PAD, rect.max - CARD_PAD);
        let title_row = Rect::from_min_size(inner.min, Vec2::new(inner.width(), TITLE));
        let note_width = match self.note.is_empty() {
            true => 0.0,
            false => rux.measure(Style::sans(11.0).medium().tracking(0.12).upper(), self.note).x + 12.0,
        };
        let title = rux.elided(Style::sans(14.0).semibold(), self.title, theme.ink.i900, (inner.width() - note_width).max(0.0));
        crate::text::draw_left_centre(rux.painter(), title_row.left_center(), title, theme.ink.i900);
        let response = super::interact(rux, title_row, "rux-settings-card", egui::Sense::hover());
        let name = self.title.to_owned();
        response.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Label, true, name.clone()));
        if !self.note.is_empty() {
            let note = rux.text(Style::sans(11.0).medium().tracking(0.12).upper(), self.note, theme.ink.i400);
            let at = Pos2::new(title_row.right() - note.size().x, title_row.center().y);
            crate::text::draw_left_centre(rux.painter(), at, note, theme.ink.i400);
        }
        Rect::from_min_max(Pos2::new(inner.left(), title_row.bottom() + TITLE_GAP), inner.max)
    }
}

/// One setting: its label at the left, the control at the right, and quiet words under it.
pub struct SettingRow<'a> {
    label: &'a str,
    description: &'a str,
    label_width: f32,
    colour: Option<Color32>,
}

impl<'a> SettingRow<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { label, description: "", label_width: LABEL_WIDTH, colour: None }
    }

    /// What the setting does, in a sentence or two under the row.
    pub fn description(mut self, description: &'a str) -> Self {
        self.description = description;
        self
    }

    /// The width of the label column.
    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = width;
        self
    }

    /// The ink of the label, when it is not the theme's `i500`.
    pub fn colour(mut self, colour: Color32) -> Self {
        self.colour = Some(colour);
        self
    }

    /// How tall the row is at `width`, with its description.
    pub fn height(&self, rux: &Rux<'_>, width: f32) -> f32 {
        match self.description.is_empty() {
            true => SETTING_ROW,
            false => SETTING_ROW + crate::text::wrapped(rux.painter(), DESCRIPTION, self.description, Color32::WHITE, width.max(40.0)).size().y + 6.0,
        }
    }

    /// Draw the label and the description from the top of `rect`. Returns where the control goes: the rest
    /// of the control line, right of the label.
    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> Rect {
        let theme = rux.theme();
        let line = Rect::from_min_size(rect.min, Vec2::new(rect.width(), SETTING_ROW));
        let ink = self.colour.unwrap_or(theme.ink.i500);
        let label = rux.elided(Style::sans(13.0), self.label, ink, (self.label_width - 12.0).max(0.0));
        crate::text::draw_left_centre(rux.painter(), line.left_center(), label, ink);
        if !self.description.is_empty() {
            let words = crate::text::wrapped(rux.painter(), DESCRIPTION, self.description, theme.ink.i400, rect.width().max(40.0));
            rux.ui.painter().galley(Pos2::new(rect.left(), line.bottom() + 2.0), words, theme.ink.i400);
        }
        Rect::from_min_max(Pos2::new((line.left() + self.label_width).min(line.right()), line.top()), line.max)
    }
}
