//! The bar along the top of a window that has no operating system title bar.
//!
//! An application that turns the window's decorations off draws this in their place. The bar holds a
//! slot for the application's mark, the window's title, and the three window buttons at the right hand
//! end: minimize, maximize or restore, and close. Pressing and dragging the empty part of the bar moves
//! the window, and a double click on it toggles maximize, which is what a native title bar does.
//!
//! `TitleBar` decides nothing about the window. `show` draws the bar and answers a [`TitleBarOutcome`]
//! that says what was pressed. [`TitleBarOutcome::apply`] turns that answer into the `egui` viewport
//! commands, for an application that wants the usual behavior and nothing else.
//!
//! Each of the three buttons has an accessibility name: "Minimize", "Maximize" or "Restore", and
//! "Close". A press on the empty part of the bar has the name "Move window".

use egui::{Pos2, Rect, Sense, Stroke, Vec2, ViewportCommand, WidgetInfo, WidgetType};

use super::pointing;
use crate::icon::{Icon, Mark};
use crate::text::Style;
use crate::Rux;

/// How tall the bar is.
const HEIGHT: f32 = 36.0;
/// How wide each of the three window buttons is. The width Windows gives its own.
const BUTTON_WIDTH: f32 = 46.0;
/// How wide the slot for the application's mark is, and how far in from the left edge it starts.
const SLOT: f32 = 20.0;
const EDGE: f32 = 12.0;
/// The title's words.
const TITLE: Style = Style::sans(12.5).medium();

/// One of the three window buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleBarAction {
    /// Hide the window to the taskbar or the dock.
    Minimize,
    /// Fill the screen when the window is not maximized, and go back to the usual size when it is.
    ToggleMaximize,
    /// Close the window.
    Close,
}

/// What a title bar reports for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TitleBarOutcome {
    /// The window button that was pressed, or the double click on the bar, which is `ToggleMaximize`.
    pub action: Option<TitleBarAction>,
    /// A press moved far enough on the empty part of the bar to start dragging the window.
    pub drag_started: bool,
    /// Where the slot for the application's mark is, so an application can paint its own logo there
    /// when [`TitleBar::icon`] is not enough.
    pub slot: Rect,
}

impl TitleBarOutcome {
    /// Carry out what the bar reported with the `egui` viewport commands.
    ///
    /// A drag starts the operating system's own window drag. Minimize hides the window. Maximize and
    /// restore flip whatever the viewport reports now. Close asks the window to close, which an
    /// application can still cancel in its own close handler.
    ///
    /// @param ctx - the `egui` context whose viewport receives the commands
    pub fn apply(&self, ctx: &egui::Context) {
        if self.drag_started {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        match self.action {
            Some(TitleBarAction::Minimize) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Some(TitleBarAction::ToggleMaximize) => {
                let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            }
            Some(TitleBarAction::Close) => ctx.send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
    }
}

/// The accessibility name of a window button, which depends on whether the window is maximized.
///
/// @param action - which of the three buttons
/// @param maximized - whether the window is maximized now
pub fn button_name(action: TitleBarAction, maximized: bool) -> &'static str {
    match (action, maximized) {
        (TitleBarAction::Minimize, _) => "Minimize",
        (TitleBarAction::ToggleMaximize, false) => "Maximize",
        (TitleBarAction::ToggleMaximize, true) => "Restore",
        (TitleBarAction::Close, _) => "Close",
    }
}

/// The three window buttons as rectangles along the right hand end of a bar, left to right.
///
/// @param bar - the whole bar
/// @param width - how wide each button is
fn button_rects(bar: Rect, width: f32) -> [(TitleBarAction, Rect); 3] {
    let strip = |index: f32| {
        Rect::from_min_size(
            Pos2::new(bar.right() - width * (3.0 - index), bar.top()),
            Vec2::new(width, bar.height()),
        )
    };
    [
        (TitleBarAction::Minimize, strip(0.0)),
        (TitleBarAction::ToggleMaximize, strip(1.0)),
        (TitleBarAction::Close, strip(2.0)),
    ]
}

/// A title bar.
pub struct TitleBar<'a> {
    title: &'a str,
    icon: Option<Icon>,
    maximized: bool,
}

impl<'a> TitleBar<'a> {
    /// A bar with this title. The window is not maximized unless [`TitleBar::maximized`] says so.
    pub fn new(title: &'a str) -> Self {
        Self { title, icon: None, maximized: false }
    }

    /// The mark drawn in the slot at the left. An application that wants its own logo leaves this out
    /// and paints into [`TitleBarOutcome::slot`].
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether the window is maximized now, which decides whether the middle button draws one square
    /// and is named "Maximize", or draws two and is named "Restore".
    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    /// What the bar wants: its height, and the width of its slot, its words and its three buttons.
    pub fn measure(&self, rux: &Rux<'_>) -> Vec2 {
        let words = rux.measure(rux.zs(TITLE), self.title).x;
        Vec2::new(
            rux.z(EDGE * 2.0 + SLOT + 8.0 + BUTTON_WIDTH * 3.0) + words,
            rux.screen().target_height(rux.z(HEIGHT)),
        )
    }

    /// Draw the bar into `rect`, and answer what was pressed.
    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> TitleBarOutcome {
        let theme = rux.theme();
        rux.chrome.rect(rect, 0.0, theme.surface.s1);
        rux.chrome.line(
            Pos2::new(rect.left(), rect.bottom() - 0.5),
            Pos2::new(rect.right(), rect.bottom() - 0.5),
            1.0,
            theme.interaction.hairline,
        );
        let mut outcome = TitleBarOutcome { action: None, drag_started: false, slot: Rect::NOTHING };
        let buttons = button_rects(rect, rux.z(BUTTON_WIDTH));
        outcome.slot = self.draw_slot(rux, rect);
        let words_left = outcome.slot.right() + rux.z(8.0);
        self.draw_title(rux, rect, words_left, buttons[0].1.left() - rux.z(8.0));
        self.drag_area(rux, rect, buttons[0].1.left(), &mut outcome);
        for (action, place) in buttons {
            if self.window_button(rux, action, place) {
                outcome.action = Some(action);
            }
        }
        outcome
    }

    /// The slot at the left, with the application's mark in it when one was given. Answers the slot.
    fn draw_slot(&self, rux: &mut Rux<'_>, rect: Rect) -> Rect {
        let side = rux.z(SLOT);
        let slot = Rect::from_min_size(
            Pos2::new(rect.left() + rux.z(EDGE), rect.center().y - side / 2.0),
            Vec2::splat(side),
        );
        if let Some(icon) = self.icon {
            let ink = rux.theme().ink.i700;
            rux.mark_in(Mark::new(icon, rux.z(16.0)), slot, ink);
        }
        slot
    }

    /// The title's words, cut with an ellipsis when they run past `right`.
    fn draw_title(&self, rux: &mut Rux<'_>, rect: Rect, left: f32, right: f32) {
        let ink = rux.theme().ink.i700;
        let style = rux.zs(TITLE);
        let galley = rux.elided(style, self.title, ink, right - left);
        crate::text::draw_left_capitals(
            rux.painter(),
            Pos2::new(left, rect.center().y),
            galley,
            style,
            ink,
        );
    }

    /// The empty part of the bar, left of the buttons: a drag moves the window, a double click toggles
    /// maximize. It has no keyboard focus, because the Enter key on a focused widget counts as a click.
    fn drag_area(&self, rux: &mut Rux<'_>, rect: Rect, right: f32, outcome: &mut TitleBarOutcome) {
        let area = Rect::from_min_max(rect.min, Pos2::new(right, rect.max.y));
        let id = rux.ui.id().with("rux-title-bar-drag");
        let response = rux.ui.interact(area, id, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, "Move window"));
        if response.drag_started() {
            outcome.drag_started = true;
        }
        if response.double_clicked() {
            outcome.action = Some(TitleBarAction::ToggleMaximize);
        }
    }

    /// One window button. Answers whether it was pressed this frame.
    fn window_button(&self, rux: &mut Rux<'_>, action: TitleBarAction, place: Rect) -> bool {
        let name = button_name(action, self.maximized);
        let id = rux.ui.id().with(("rux-title-bar-button", name));
        let response = rux.ui.interact(place, id, Sense::click());
        pointing(rux, &response, true);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
        let theme = rux.theme();
        let danger = action == TitleBarAction::Close;
        let hovered = super::hovering(rux, &response);
        let ink = match (hovered, danger) {
            (true, true) => {
                rux.wash(place, 0.0, theme.semantic.danger);
                egui::Color32::WHITE
            }
            (true, false) => {
                rux.wash(place, 0.0, theme.interaction.hover);
                theme.ink.i900
            }
            _ => theme.ink.i500,
        };
        self.draw_glyph(rux, action, place.center(), ink);
        response.clicked()
    }

    /// The thin mark inside a window button: a line, one square, two squares, or a cross.
    fn draw_glyph(&self, rux: &mut Rux<'_>, action: TitleBarAction, centre: Pos2, ink: egui::Color32) {
        let stroke = Stroke::new(1.0, ink);
        let half = rux.z(4.5);
        let painter = rux.painter().clone();
        match (action, self.maximized) {
            (TitleBarAction::Minimize, _) => {
                painter.line_segment([centre + Vec2::new(-half, 0.0), centre + Vec2::new(half, 0.0)], stroke);
            }
            (TitleBarAction::ToggleMaximize, false) => {
                let square = Rect::from_center_size(centre, Vec2::splat(half * 2.0));
                painter.rect_stroke(square, rux.z(1.5), stroke, egui::StrokeKind::Middle);
            }
            (TitleBarAction::ToggleMaximize, true) => {
                let back = Rect::from_center_size(centre + Vec2::new(1.5, -1.5), Vec2::splat(half * 1.7));
                let front = Rect::from_center_size(centre + Vec2::new(-1.0, 1.0), Vec2::splat(half * 1.7));
                painter.rect_stroke(back, rux.z(1.5), stroke, egui::StrokeKind::Middle);
                painter.rect_filled(front.expand(1.0), 0.0, rux.theme().surface.s1);
                painter.rect_stroke(front, rux.z(1.5), stroke, egui::StrokeKind::Middle);
            }
            (TitleBarAction::Close, _) => {
                let reach = half * 0.95;
                painter.line_segment([centre + Vec2::splat(-reach), centre + Vec2::splat(reach)], stroke);
                painter.line_segment(
                    [centre + Vec2::new(reach, -reach), centre + Vec2::new(-reach, reach)],
                    stroke,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_buttons_sit_against_the_right_edge_in_order() {
        let bar = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(800.0, 36.0));
        let buttons = button_rects(bar, 46.0);
        assert_eq!(buttons.map(|(action, _)| action), [
            TitleBarAction::Minimize,
            TitleBarAction::ToggleMaximize,
            TitleBarAction::Close,
        ]);
        assert_eq!(buttons[2].1.right(), 800.0);
        assert_eq!(buttons[0].1.left(), 800.0 - 46.0 * 3.0);
        assert!(buttons.iter().all(|(_, rect)| rect.height() == 36.0));
    }

    #[test]
    fn the_middle_button_is_named_for_what_pressing_it_does() {
        assert_eq!(button_name(TitleBarAction::ToggleMaximize, false), "Maximize");
        assert_eq!(button_name(TitleBarAction::ToggleMaximize, true), "Restore");
        assert_eq!(button_name(TitleBarAction::Minimize, true), "Minimize");
        assert_eq!(button_name(TitleBarAction::Close, false), "Close");
    }
}
