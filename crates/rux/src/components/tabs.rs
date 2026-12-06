//! A strip of tabs, from Unluminous's tab strips.
//!
//! Oblivion `task-3255`. Unluminous's file tabs and its Agent-Chat tabs (`components/file_tabs.rs`,
//! `agent_chat/tabs.rs`) are flat: a tab has no surface of its own, its words are quiet until it is chosen,
//! and the chosen tab is the strong ink with a short accent bar under it, sitting on a hairline that runs the
//! width of the strip. A tab can carry a mark before its words and a count after them in a small well.
//!
//! [`Segmented`](super::Segmented) is the other way to choose one of a few: a raised pill in a carved track.
//! Tabs are for the sections of a page, and Segmented for a setting.

use egui::{Pos2, Rect, Sense, Vec2};

use super::answer::chat_well;
use super::{hovering, interact, pointing};
use crate::icon::{Icon, Mark};
use crate::text::Style;
use crate::Rux;

/// The strip's height.
pub const TABS_HEIGHT: f32 = 36.0;
/// `padding: 0 14px` inside a tab.
const TAB_PAD: f32 = 14.0;
/// Between a mark, the words and a count.
const TAB_GAP: f32 = 8.0;
/// The words of a tab.
const TAB_STYLE: Style = Style::sans(13.0).medium();
/// A count's words.
const COUNT_STYLE: Style = Style::sans(11.0).medium();

/// One tab.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab<'a> {
    pub label: &'a str,
    pub mark: Option<Icon>,
    /// Written after the label in a small well: `14,036`.
    pub count: Option<String>,
}

impl<'a> Tab<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { label, mark: None, count: None }
    }

    pub fn mark(mut self, mark: Icon) -> Self {
        self.mark = Some(mark);
        self
    }

    pub fn count(mut self, count: impl Into<String>) -> Self {
        self.count = Some(count.into());
        self
    }

    /// How wide the tab is.
    fn width(&self, rux: &Rux<'_>) -> f32 {
        let mut width = TAB_PAD * 2.0 + rux.measure(TAB_STYLE, self.label).x;
        if self.mark.is_some() {
            width += 14.0 + TAB_GAP;
        }
        if let Some(count) = &self.count {
            width += TAB_GAP + count_width(rux, count);
        }
        width
    }
}

/// The width of a count's well.
fn count_width(rux: &Rux<'_>, count: &str) -> f32 {
    rux.measure(COUNT_STYLE, count).x + 14.0
}

/// What happened to the strip this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TabsOutcome {
    /// A tab other than the chosen one was pressed.
    pub chosen: Option<usize>,
}

/// A strip of tabs, the chosen one marked with an accent bar.
pub struct Tabs<'a> {
    tabs: &'a [Tab<'a>],
    active: usize,
}

impl<'a> Tabs<'a> {
    pub fn new(tabs: &'a [Tab<'a>], active: usize) -> Self {
        Self { tabs, active }
    }

    /// Every tab side by side, and the strip's height.
    pub fn measure(&self, rux: &Rux<'_>) -> Vec2 {
        Vec2::new(self.tabs.iter().map(|tab| tab.width(rux)).sum::<f32>() + 4.0 * self.tabs.len().saturating_sub(1) as f32, TABS_HEIGHT)
    }

    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> TabsOutcome {
        let theme = rux.theme();
        let hairline = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 1.0), rect.max);
        rux.ui.painter().rect_filled(hairline, 0.0, theme.interaction.hairline);
        let mut outcome = TabsOutcome::default();
        let mut x = rect.left();
        for (index, tab) in self.tabs.iter().enumerate() {
            let width = tab.width(rux).min((rect.right() - x).max(0.0));
            let cell = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, rect.height() - 1.0));
            if self.show_tab(rux, cell, tab, index == self.active, index) && index != self.active {
                outcome.chosen = Some(index);
            }
            x += width + 4.0;
        }
        outcome
    }

    /// One tab. Returns whether it was pressed.
    fn show_tab(&self, rux: &mut Rux<'_>, cell: Rect, tab: &Tab<'_>, active: bool, index: usize) -> bool {
        let theme = rux.theme();
        let response = interact(rux, cell, &format!("rux-tab-{index}"), Sense::click());
        pointing(rux, &response, true);
        let ink = match (active, hovering(rux, &response)) {
            (true, _) => theme.ink.i900,
            (false, true) => theme.ink.i700,
            (false, false) => theme.ink.i400,
        };
        let mut x = cell.left() + TAB_PAD;
        let middle = cell.center().y;
        if let Some(mark) = tab.mark {
            rux.mark(Mark::new(mark, 14.0), Pos2::new(x + 7.0, middle), ink);
            x += 14.0 + TAB_GAP;
        }
        let words = rux.text(TAB_STYLE, tab.label, ink);
        let words_width = words.size().x;
        crate::text::draw_left_centre(rux.painter(), Pos2::new(x, middle), words, ink);
        x += words_width;
        if let Some(count) = &tab.count {
            x += TAB_GAP;
            let well = Rect::from_min_size(Pos2::new(x, middle - 9.0), Vec2::new(count_width(rux, count), 18.0));
            chat_well(rux, well, 9.0);
            let number = rux.text(COUNT_STYLE, count, theme.ink.i400);
            crate::text::draw_centred(rux.painter(), well, number, theme.ink.i400);
        }
        if active {
            let bar = Rect::from_min_max(Pos2::new(cell.left() + 10.0, cell.bottom() - 1.0), Pos2::new(cell.right() - 10.0, cell.bottom() + 1.0));
            rux.ui.painter().rect_filled(bar, 1.0, theme.accent.blue);
        }
        let label = tab.label.to_owned();
        response.widget_info(move || egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label.clone()));
        response.clicked()
    }
}
