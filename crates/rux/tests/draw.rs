//! Every component actually drawn, in a debug build, with no window.
//!
//! **This exists because a release build hid a crash for a whole ticket.** `epaint::Mesh::colored_vertex`
//! carries a `debug_assert` that the mesh has no texture, and both places in `rux::icon` that draw a
//! *turned* mark called it and then wrote the texture coordinate over the vertex afterwards. That
//! produces the right picture with assertions off, and kills the process with them on:
//!
//! ```text
//! thread '<unnamed>' panicked at epaint-0.36.2/src/mesh.rs:170:
//! Mesh has an assigned texture
//! ```
//!
//! Every test in this repository ran the geometry rather than the drawing, and every program that ran
//! was built `--release`, so nothing had ever executed that line with assertions on. The Android
//! application's first frame did — a select's chevron, a stepper's chevron and a spinner's head are all
//! turned marks — and the process died before anything reached the screen.
//!
//! So: this draws each component for real. `cargo test` is a debug build, which is the whole point.

use egui::{Rect, Vec2};
use rux::components::{
    Avatar, Button, ButtonSize, Chip, DiceToggle, Divider, IconButton, IconButtonSize, ListItem,
    Modal, ModalOutcome, Panel, Progress, Segmented, Select, SelectState, Skeleton, Spinner,
    Stepper, SubGroup, Switch, TextArea, TextInput, Tile, TopNav,
};
use rux::components::NavItem;
use rux::icon::{Icon, Mark};
use rux::screen::{Insets, Screen};
use rux::{RuxState, Theme};

/// Draw `body` for real, on a given screen and theme, with no window.
fn drawn(screen: Screen, theme: &str, body: impl FnOnce(&mut rux::Rux<'_>)) {
    let ctx = egui::Context::default();
    rux::text::install(&ctx);
    let state = RuxState::new(theme_named(&ctx, theme));
    state.set_screen(screen);

    let mut input = egui::RawInput::default();
    input.screen_rect = Some(Rect::from_min_size(egui::pos2(0.0, 0.0), screen.size));

    let mut once = Some(body);
    // Three passes: the first builds the font atlas, the second draws with it, and the third lets a
    // popup's own layer be laid out where the frame before it said it would be.
    for _ in 0..3 {
        let mut output = ctx.run_ui(input.clone(), |ui| {
            let area = ui.max_rect();
            rux::layer(ui, &state, egui::Id::new("draw"), area, |rux| {
                let _ = rux.measure(rux::Style::CONTROL, "Ag");
                if let Some(body) = once.take() {
                    body(rux);
                }
            });
        });
        // Nothing here paints to a screen, so the atlas epaint built has nobody to hand its texture to.
        output.textures_delta.clear();
    }
    state.end_frame();
}

/// A shipped theme by name, or `dark-glass`: the dark theme glazed (`task-2281`), with a picture behind
/// it so every piece of glass is really bent and cut into its strips.
fn theme_named(ctx: &egui::Context, name: &str) -> &'static Theme {
    if name != "dark-glass" {
        return Theme::named(name).expect("a theme");
    }
    let bands = (0..4)
        .map(|band| {
            let top = band as f32 / 4.0;
            rux::render::Band {
                texture: egui::TextureId::User(band),
                drawn: (top, top + 0.25),
                held: ((top - 0.01).max(0.0), (top + 0.26).min(1.0)),
            }
        })
        .collect();
    let backdrop = rux::render::Backdrop {
        bands,
        rect: Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(1440.0, 900.0)),
        uv: Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        opacity: 1.0,
    };
    rux::render::set_backdrop(ctx, rux::render::Plane::Page, Some(backdrop));
    let dark = Theme::named("dark-neumorphic").expect("the dark theme");
    Box::leak(Box::new(dark.glazed("dark-glass", dark.surface.s1)))
}

fn desktop() -> Screen {
    Screen::desktop(Vec2::new(1440.0, 900.0))
}

fn phone() -> Screen {
    Screen::phone(Vec2::new(393.0, 852.0), Insets::vertical(59.0, 34.0))
}

/// Everything, drawn into one column. The rectangles overlap and that does not matter: what is being
/// proved is that each one's drawing code runs.
fn every_component(rux: &mut rux::Rux<'_>) {
    let at = |y: f32, w: f32, h: f32| Rect::from_min_size(egui::pos2(20.0, y), Vec2::new(w, h));

    rux.ground(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(400.0, 900.0)));

    for (index, size) in
        [ButtonSize::Mini, ButtonSize::Small, ButtonSize::Medium, ButtonSize::Large]
            .into_iter()
            .enumerate()
    {
        let button = Button::new("Create").icon(Icon::Spark).trailing(Icon::ArrowRight).size(size);
        let want = button.measure(rux);
        button.show(rux, at(20.0 + index as f32 * 60.0, want.x, want.y));
    }

    for (index, size) in [
        IconButtonSize::Tiny,
        IconButtonSize::Small,
        IconButtonSize::Medium,
        IconButtonSize::Large,
        IconButtonSize::Huge,
    ]
    .into_iter()
    .enumerate()
    {
        let button = IconButton::new(Icon::Plus, "Add").size(size);
        let want = button.measure(rux);
        button.show(rux, at(280.0 + index as f32 * 56.0, want.x, want.y));
        // And the same mark turned over, which is the drawing that used to kill the process.
        IconButton::new(Icon::ChevDown, "Collapse")
            .size(size)
            .turn(std::f32::consts::PI)
            .show(rux, at(280.0 + index as f32 * 56.0, want.x, want.y).translate(Vec2::new(60.0, 0.0)));
    }

    // A bare turned mark, and one at every quarter turn, because the rotation is what was broken.
    for (index, turn) in [0.0_f32, 1.5707964, 3.1415927, 4.712389].into_iter().enumerate() {
        rux.mark(
            Mark::new(Icon::ChevDown, 13.0).stroke(2.0).turn(turn),
            egui::pos2(300.0 + index as f32 * 20.0, 30.0),
            rux.theme().ink.i500,
        );
    }

    let options = vec!["Krea 2".to_owned(), "Ideogram 4".to_owned(), "MiniMax H3".to_owned()];
    let mut open = SelectState { open: true, scroll: 0.0 };
    let want = Select::new(&options, Some(0)).measure(rux);
    // An open select: its trigger's chevron is turned by 180 degrees, and its menu is a whole nested
    // layer — which on a compact screen is a sheet.
    Select::new(&options, Some(0)).show(rux, at(580.0, 220.0, want.y), &mut open);

    let mut shut = SelectState::default();
    Select::new(&options, None).mono(true).show(rux, at(640.0, 220.0, want.y), &mut shut);

    let mut text = "Black Rainbow".to_owned();
    let want = TextInput::new(&mut text).measure(rux);
    TextInput::new(&mut text).icon(Icon::Search).show(rux, at(700.0, 240.0, want.y));
    let mut search = String::new();
    TextInput::search(&mut search).show(rux, at(760.0, 240.0, want.y));

    let mut prose = "a woman doing yoga at sunrise".to_owned();
    TextArea::new(&mut prose)
        .hint("Describe the image…")
        .count(true)
        .corner(Icon::Wand)
        .show(rux, at(820.0, 260.0, 180.0));

    // The stepper: two turned chevrons on a desktop, two more on a phone, in the wide form.
    let want = Stepper::new(4, 1, 8).measure(rux);
    Stepper::new(4, 1, 8).show(rux, at(1020.0, want.x, want.y));
    Stepper::new(1, 1, 8).show(rux, at(1080.0, want.x, want.y));
    Stepper::new(8, 1, 8).show(rux, at(1140.0, want.x, want.y));

    Switch::new(true).show(rux, at(1200.0, 60.0, 60.0));
    Switch::new(false).show(rux, at(1260.0, 60.0, 60.0));
    DiceToggle::new(true).show(rux, at(1320.0, 60.0, 60.0));
    DiceToggle::new(false).show(rux, at(1380.0, 60.0, 60.0));

    let items = [("Fast", None), ("Quality", Some(Icon::Spark))];
    let want = Segmented::new(&items, 0).measure(rux);
    Segmented::new(&items, 0).show(rux, at(1440.0, want.x, want.y));
    Segmented::new(&items, 1).compact(true).show(rux, at(1500.0, want.x, want.y));

    Chip::new("1280 x 704").mono(true).dismissible(true).icon(Icon::Image).show(
        rux,
        at(1560.0, 180.0, Chip::new("x").measure(rux).y),
    );

    ListItem::new("Black Rainbow Labs", true).tick(true).dot(true).show(
        rux,
        at(1620.0, 260.0, ListItem::new("Ag", false).measure(rux).y),
    );
    rux::components::menu_heading(rux, at(1680.0, 260.0, 20.0), "Projects");

    // A spinner's head is a turned arc: the other half of the same defect.
    Spinner::new().show(rux, at(1720.0, 60.0, 60.0));
    Spinner::new().diameter(20.0).bare().show(rux, at(1790.0, 20.0, 20.0));
    Progress::new(0.4).show(rux, at(1820.0, 200.0, 8.0));
    Progress::indeterminate().show(rux, at(1840.0, 200.0, 8.0));
    Skeleton::new().show(rux, at(1860.0, 200.0, 40.0));

    Avatar::new("JM").show(rux, at(1920.0, 36.0, 36.0));
    Divider::new().faded().show(rux, at(1980.0, 300.0, 1.0));
    Tile::new().empty_text("Nothing yet", "Press Create").show(rux, at(2000.0, 300.0, 170.0));
    Panel::new().show(rux, at(2200.0, 300.0, 120.0));

    let head = SubGroup::new("Qualities", Icon::Spark, rux.theme().accent.violet, true).first(true);
    let height = head.head_height(rux);
    head.show(rux, at(2340.0, 300.0, height));
    // And shut, which turns the chevron by a quarter.
    SubGroup::new("Camera", Icon::Film, rux.theme().accent.amber, false)
        .show(rux, at(2380.0, 300.0, height));

    let nav = [
        NavItem::new("create", Icon::Spark, "Create"),
        NavItem::new("gallery", Icon::Image, "Gallery"),
        NavItem::new("scenes", Icon::Film, "Scenes"),
    ];
    let want = TopNav::new(&nav, 0).measure(rux);
    TopNav::new(&nav, 0).show(rux, at(2440.0, want.x, want.y));
    // And squeezed, so the fit that drops the label is drawn too.
    TopNav::new(&nav, 0).show(rux, at(2500.0, 200.0, want.y));
}

#[test]
fn every_component_draws_on_a_desktop() {
    drawn(desktop(), "light-neumorphic", every_component);
    drawn(desktop(), "dark-neumorphic", every_component);
    drawn(desktop(), "dark-glass", every_component);
}

#[test]
fn every_component_draws_on_a_phone() {
    drawn(phone(), "dark-neumorphic", every_component);
    drawn(phone(), "light-neumorphic", every_component);
    drawn(phone(), "dark-glass", every_component);
}

#[test]
fn a_dialog_draws_as_a_dialog_and_as_a_sheet() {
    for screen in [desktop(), phone()] {
        drawn(screen, "dark-neumorphic", |rux| {
            let (_, _) = Modal::new("Prompts")
                .icon(Icon::Folder)
                .footer(true)
                .show(rux, |rux, outcome: ModalOutcome| {
                    let (left, right) = rux::components::split_body(rux, outcome.body, 260.0);
                    let _ = (left, right);
                });
            // The same dialog with no icon at all, which is the case that lost its title.
            let (_, _) = Modal::new("No icon").show(rux, |_rux, _outcome: ModalOutcome| {});
        });
    }
}

/// A select drawn at twice the stylesheet's size measures twice as wide and draws, open, with a
/// quieter menu shadow — what the Unluminous chat pane asks of it when the pane is zoomed.
#[test]
fn a_zoomed_select_is_measured_larger_and_draws_open() {
    drawn(desktop(), "dark-neumorphic", |rux| {
        let options = vec!["claude".to_owned(), "codex".to_owned()];
        let plain = Select::new(&options, Some(0)).measure(rux);
        let zoomed = Select::new(&options, Some(0)).zoom(2.0).measure(rux);
        assert!(zoomed.x > plain.x * 1.8, "{zoomed:?} against {plain:?}");
        assert!(zoomed.y > plain.y * 1.8, "{zoomed:?} against {plain:?}");
        let quiet = rux.theme().elevation.raised_sm;
        let mut open = SelectState { open: true, scroll: 0.0 };
        Select::new(&options, Some(0)).zoom(2.0).menu_elevation(quiet).show(
            rux,
            Rect::from_min_size(egui::pos2(20.0, 20.0), zoomed),
            &mut open,
        );
    });
}

/// The instrument controls `task-2211` added for Unluminous's chat pane, each drawn for real, at the
/// reference size and zoomed, in both themes, on both screens.
fn every_instrument(rux: &mut rux::Rux<'_>) {
    use rux::components::{
        instrument, Align, Chart, ChartKind, Checkbox, Column, Fader, Item, Key, Meter, Series,
        Stage, Table, Timeline,
    };
    let at = |y: f32, w: f32, h: f32| Rect::from_min_size(egui::pos2(20.0, y), Vec2::new(w, h));
    let inside = instrument::plate(rux, at(0.0, 360.0, 900.0), 14.0, 14.0);
    let _ = inside;
    instrument::screen(rux, at(10.0, 300.0, 60.0), 9.0, true);
    let blue = rux.theme().accent.blue;
    let size = Key::new("Make the change").led(blue, true).measure(rux);
    Key::new("Make the change")
        .led(blue, true)
        .show(rux, at(80.0, size.x, size.y));
    Key::new("main")
        .down(true)
        .compact()
        .show(rux, at(120.0, 80.0, 24.0));
    let tick = Checkbox::new(true, "Commit the task's own work");
    let height = tick.height_at(rux, 300.0);
    tick.show(rux, at(150.0, 300.0, height));
    Checkbox::new(false, "Run the window suite").show(rux, at(180.0, 300.0, 20.0));
    let fader = Fader::new(egui::Id::new("fader"), 5.0, 0.0, 12.0).step(0.5);
    fader.show(rux, at(210.0, 300.0, Fader::height(rux)));
    Meter::new(0.85)
        .top(rux.theme().accent.amber)
        .id(egui::Id::new("meter"))
        .show(rux, at(250.0, 300.0, Meter::height(rux)));
    let labels = vec!["core".to_owned(), "app".to_owned(), "cli".to_owned()];
    let format = |v: f64| format!("{v:.0}");
    for (index, kind) in [
        ChartKind::Bar,
        ChartKind::Line,
        ChartKind::Area,
        ChartKind::Donut,
    ]
    .into_iter()
    .enumerate()
    {
        let chart = Chart::new(egui::Id::new(("chart", index)), kind, &labels, &format)
            .series(Series {
                name: "last week",
                values: &[41.0, 81.0, 9.0],
                colour: blue,
            })
            .series(Series {
                name: "this week",
                values: &[38.0, 131.0, 9.0],
                colour: rux.theme().accent.mint,
            })
            .stacked(index == 2);
        let height = chart.height_at(rux, 320.0);
        chart.show(rux, at(280.0 + index as f32 * 10.0, 320.0, height));
    }
    let columns = [
        Column {
            label: "Binary",
            align: Align::Left,
        },
        Column {
            label: "Tests",
            align: Align::Right,
        },
    ];
    let rows = vec![
        vec!["canvas_realm".to_owned(), "97".to_owned()],
        vec!["chat".to_owned(), "142".to_owned()],
    ];
    let table = Table::new(egui::Id::new("table"), &columns, &rows).sorted(Some((1, true)));
    let height = table.height_at(rux, 320.0);
    table.show(rux, at(600.0, 320.0, height));
    let items = [
        Item {
            time: "09:00",
            title: "Freeze main",
            text: "",
            stage: Stage::Done,
        },
        Item {
            time: "11:30",
            title: "Run the window suite",
            text: "483 pictures",
            stage: Stage::Active,
        },
        Item {
            time: "",
            title: "Publish",
            text: "",
            stage: Stage::Todo,
        },
    ];
    let line = Timeline::new(egui::Id::new("timeline"), &items);
    let height = line.height_at(rux, 320.0);
    line.show(rux, at(720.0, 320.0, height));
}

#[test]
fn every_instrument_draws_in_both_themes_on_both_screens_and_zoomed() {
    for theme in ["dark-neumorphic", "light-neumorphic"] {
        for screen in [desktop(), phone()] {
            drawn(screen, theme, every_instrument);
        }
    }
    // Zoomed, which is how Unluminous's chat pane draws them at a size other than the reference.
    let ctx = egui::Context::default();
    rux::text::install(&ctx);
    let state = RuxState::new(Theme::named("dark-neumorphic").expect("a theme"));
    state.set_zoom(1.75);
    state.set_still(true);
    let mut input = egui::RawInput::default();
    input.screen_rect = Some(Rect::from_min_size(
        egui::pos2(0.0, 0.0),
        Vec2::new(900.0, 1400.0),
    ));
    for _ in 0..2 {
        let mut output = ctx.run_ui(input.clone(), |ui| {
            let area = ui.max_rect();
            rux::layer(ui, &state, egui::Id::new("zoomed"), area, |rux| {
                assert_eq!(rux.z(10.0), 17.5);
                every_instrument(rux);
            });
        });
        output.textures_delta.clear();
    }
}

/// The Agent-Chat design's parts (`task-2235`): every button in every state, the status wells, the
/// charts and the cards.
fn every_chat_part(rux: &mut rux::Rux<'_>) {
    use rux::components::{
        AreaChart, CodeBlock, CommandCard, Dial, DiffCard, ErrorCard, Line, PermissionCard,
        PillButton, PillVariant, Ring, RoundButton, RoundSize, Sign, Slice, SlicePaint, Status,
        StatusWell, Track,
    };
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h));
    rux.ground(at(0.0, 0.0, 1400.0, 900.0));
    let states = [(false, false, false, true), (true, false, false, true), (false, true, false, true), (false, false, true, true), (false, false, false, false)];
    for (index, (hovered, held, ring, enabled)) in states.into_iter().enumerate() {
        let x = 20.0 + index as f32 * 150.0;
        for (row, variant) in [PillVariant::Primary, PillVariant::Secondary, PillVariant::Ghost].into_iter().enumerate() {
            let pill = PillButton::new("Apply change").variant(variant).enabled(enabled).showing(hovered, held, ring);
            let size = pill.measure(rux);
            pill.show(rux, at(x, 20.0 + row as f32 * 50.0, size.x, size.y));
        }
        RoundButton::mark(Icon::Clock, 20.0, "History").enabled(enabled).showing(hovered, held, ring).show(rux, at(x, 170.0, 38.0, 38.0));
        RoundButton::mark(Icon::Settings, 13.0, "Settings").size(RoundSize::Small).on(held).enabled(enabled).show(rux, at(x, 220.0, 30.0, 30.0));
        RoundButton::send("Send").enabled(enabled).showing(hovered, held, ring).show(rux, at(x, 260.0, 44.0, 44.0));
        RoundButton::stop("Stop").show(rux, at(x + 60.0, 260.0, 44.0, 44.0));
    }
    for (index, status) in [Status::Waiting, Status::Running, Status::Done, Status::NeedsOk, Status::Failed].into_iter().enumerate() {
        StatusWell::new(status).show(rux, at(20.0 + index as f32 * 50.0, 320.0, 34.0, 34.0));
    }
    let chat = rux.theme().chat;
    Dial::new(128.0, 50.0).centre("178", " s").caption("+39%", chat.slower).show(rux, at(20.0, 370.0, 150.0, 150.0));
    Ring::new(vec![Slice::new(131.0, SlicePaint::Action), Slice::new(38.0, SlicePaint::Colour(chat.slices[0])), Slice::new(1.0, SlicePaint::Colour(chat.slices[1]))])
        .centre("74%", "")
        .show(rux, at(200.0, 370.0, 150.0, 150.0));
    Track::new(131.0, 140.0).marker(81.0).show(rux, at(380.0, 380.0, 300.0, 22.0));
    Track::new(0.0, 140.0).without_knob().show(rux, at(380.0, 420.0, 300.0, 22.0));
    let days = [119.0, 121.0, 118.0, 124.0, 151.0, 170.0, 178.0];
    let chart = AreaChart::new(&days).marker(4, "rux added").ends("26 Sep", "9 Oct");
    let size = chart.measure(rux);
    chart.show(rux, at(380.0, 460.0, 360.0, size.y));
    let lines = [Line::plain("cargo build --release").trailing("2m 58s").number("1").sign(Sign::Added)];
    let card = CommandCard::new("cargo build", "0:47", Status::Running).progress(Some(0.36));
    let height = card.height(rux);
    card.show(rux, at(780.0, 20.0, 380.0, height));
    let card = CommandCard::new("Ran 1 command", "3m", Status::Done).words().lines(&lines, true);
    let height = card.height(rux);
    card.show(rux, at(780.0, 120.0, 380.0, height));
    let card = CodeBlock::new("icon.rs", "Rust", &lines);
    let height = card.height(rux);
    card.show(rux, at(780.0, 260.0, 380.0, height));
    let card = DiffCard::new("icon.rs", "1 line changed", &lines);
    let height = card.height(rux);
    card.show(rux, at(780.0, 400.0, 380.0, height));
    let card = PermissionCard::new("claude wants to run a command", "It changes Cargo.lock", &lines);
    let height = card.height(rux);
    card.show(rux, at(780.0, 560.0, 380.0, height));
    let models = vec!["claude".to_owned(), "codex".to_owned(), "local qwen 27B".to_owned()];
    rux::components::PillSwitch::new(&models, Some(1), "Model").show(rux, at(20.0, 560.0, 380.0, 46.0));
    let card = ErrorCard::new("cargo exited with code 101", "cargo build", &lines);
    let height = card.height(rux);
    card.show(rux, at(780.0, 720.0, 380.0, height));
    let spark = [126.0, 131.0, 129.0, 134.0, 151.0, 170.0, 178.0];
    let readout = rux::components::Readout::new("Total", "178", " s").delta("+39%", chat.slower).spark(&spark);
    let height = readout.height(rux);
    readout.show(rux, at(20.0, 620.0, 140.0, height));
    let rows = [rux::components::LegendRow { name: "unluminous-app".into(), value: "131 s".into(), paint: SlicePaint::Action }];
    let legend = rux::components::Legend::new(&rows);
    let height = legend.height(rux);
    legend.show(rux, at(180.0, 620.0, 200.0, height));
    let chip = rux::components::FileChip::new("theme/icon.rs");
    let size = chip.measure(rux);
    chip.show(rux, at(180.0, 680.0, size.x, size.y));
    let pill = rux::components::ThinkingPill::new("claude is thinking", "0:04", chat.sky);
    let size = pill.measure(rux);
    pill.show(rux, at(400.0, 620.0, size.x, size.y));
    let note = rux::components::NotePill::new("Context compacted \u{b7} 41k tokens before");
    let size = note.measure(rux);
    note.show(rux, at(400.0, 680.0, size.x, size.y));
    let earlier = [100.0, 110.0, 120.0, 118.0, 125.0, 128.0, 128.0];
    let chart = AreaChart::new(&days).compare(&earlier);
    let size = chart.measure(rux);
    chart.show(rux, at(400.0, 730.0, 360.0, size.y));
}

#[test]
fn every_chat_part_draws_in_both_themes_on_both_screens() {
    for theme in ["dark-neumorphic", "light-neumorphic", "dark-glass"] {
        for screen in [desktop(), phone()] {
            drawn(screen, theme, every_chat_part);
        }
    }
}

/// The Agent-Tasks design's parts (`task-2241`): the view switch with and without its words, the sprint ring,
/// the search well, a lane of each kind, a card with each of its round buttons, the chip button, the round tick
/// box, a chip select open and shut, the small pill switch and the round action button.
fn every_board_part(rux: &mut rux::Rux<'_>) {
    use rux::components::{
        search_well, Assignee, CardAction, ChipButton, Lane, LaneMark, PillButton, PillSwitch,
        RoundButton, SelectLead, SprintRing, TaskCard, ViewSwitch,
    };
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h));
    rux.ground(at(0.0, 0.0, 1400.0, 900.0));
    let views = [(Icon::Storyboard, "Board"), (Icon::Layers, "Backlog"), (Icon::Check, "Completed"), (Icon::Cube, "Epics")];
    let switch = ViewSwitch::new(&views, 0);
    let full = switch.measure(rux);
    switch.show(rux, at(20.0, 20.0, full.x, full.y));
    let marks = ViewSwitch::new(&views, 2).measure_marks(rux);
    ViewSwitch::new(&views, 2).show(rux, at(20.0, 80.0, marks.x, marks.y));
    SprintRing::new(0.95).show(rux, at(420.0, 20.0, 44.0, 44.0));
    SprintRing::new(0.0).show(rux, at(480.0, 20.0, 44.0, 44.0));
    search_well(rux, at(540.0, 20.0, 260.0, 42.0));
    let add = PillButton::new("Add Task").primary().large().mark(Icon::Plus);
    let size = add.measure(rux);
    add.show(rux, at(820.0, 20.0, size.x, size.y));
    RoundButton::action(Icon::Plus, 16.0, "Add Task").show(rux, at(980.0, 20.0, 44.0, 44.0));
    let lanes = [("New", LaneMark::New), ("QA failed", LaneMark::Failed), ("In progress", LaneMark::Running), ("Agent done", LaneMark::Done)];
    for (index, (name, mark)) in lanes.into_iter().enumerate() {
        let lane = at(20.0 + index as f32 * 290.0, 140.0, 270.0, 420.0);
        let layout = Lane::new(name, index, mark).show(rux, lane);
        let actions = [CardAction::Start, CardAction::Pause, CardAction::None, CardAction::Start];
        let card = TaskCard::new("Unluminous Design Updates Prep, with a title long enough to wrap", "task-2230")
            .todos(index as u32 * 2, 6)
            .assignee(match index {
                3 => Assignee::Person,
                _ => Assignee::Agent(rux.theme().chat.sky),
            })
            .action(actions[index], "Start task-2230")
            .hovered(index == 1)
            .chosen(index == 2);
        let height = card.height(rux, layout.cards.width());
        card.show(rux, at(layout.cards.min.x, layout.cards.min.y, layout.cards.width(), height));
    }
    ChipButton::new(Icon::X, 36.0, "Close").mark(12.0, Some(1.8)).show(rux, at(20.0, 600.0, 36.0, 36.0));
    ChipButton::new(Icon::ChevDown, 24.0, "Todos").folds(true).turn(std::f32::consts::PI).show(rux, at(70.0, 606.0, 24.0, 24.0));
    rux::components::round_check(rux, at(110.0, 607.0, 22.0, 22.0), true, "Export the marks");
    rux::components::round_check(rux, at(140.0, 607.0, 22.0, 22.0), false, "Carry it back");
    let names = vec!["Low".to_owned(), "Medium".to_owned(), "High".to_owned()];
    PillSwitch::new(&names, Some(1), "Priority").small().show(rux, at(200.0, 600.0, 234.0, 38.0));
    let statuses = vec!["New".to_owned(), "In progress".to_owned()];
    let mut shut = rux::components::SelectState::default();
    rux::components::Select::new(&statuses, Some(1))
        .label("Status")
        .chip(SelectLead::Lane(LaneMark::Running))
        .show(rux, at(460.0, 600.0, 234.0, 38.0), &mut shut);
    let mut open = rux::components::SelectState { open: true, scroll: 0.0 };
    rux::components::Select::new(&statuses, None)
        .label("Epic")
        .chip(SelectLead::Mark(Icon::Layers, rux.theme().ink.i400))
        .show(rux, at(720.0, 600.0, 234.0, 38.0), &mut open);
}

#[test]
fn every_board_part_draws_in_both_themes_on_both_screens() {
    for theme in ["dark-neumorphic", "light-neumorphic", "dark-glass"] {
        for screen in [desktop(), phone()] {
            drawn(screen, theme, every_board_part);
        }
    }
}

/// A pill handed less width than its words need ends them with `…` inside its own edge, rather than
/// letting them run out of its right side (Unluminous `task-2282`, where a suggested action's label ran
/// past its pill at some zoom levels). A pill handed its measured width keeps every letter.
#[test]
fn a_pill_too_narrow_for_its_words_keeps_them_inside_it() {
    use rux::components::PillButton;
    let ctx = egui::Context::default();
    rux::text::install(&ctx);
    let state = RuxState::new(Theme::named("dark-neumorphic").expect("a theme"));
    state.set_screen(desktop());
    let mut input = egui::RawInput::default();
    input.screen_rect = Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(1440.0, 900.0)));
    let label = "Write the TDD for building this";
    let mut pills = (Rect::NOTHING, Rect::NOTHING);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        let mut output = ctx.run_ui(input.clone(), |ui| {
            rux::layer(ui, &state, egui::Id::new("pills"), ui.max_rect(), |rux| {
                let size = PillButton::new(label).primary().measure(rux);
                let squeezed = Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(size.x / 2.0, size.y));
                let whole = Rect::from_min_size(egui::pos2(20.0, 100.0), size);
                PillButton::new(label).primary().show(rux, squeezed);
                PillButton::new(label).primary().show(rux, whole);
                pills = (squeezed, whole);
            });
        });
        output.textures_delta.clear();
        shapes = output.shapes;
    }
    state.end_frame();
    let texts: Vec<(Rect, String)> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some((text.visual_bounding_rect(), text.galley.text().to_owned())),
            _ => None,
        })
        .collect();
    let (squeezed, whole) = pills;
    let short = texts.iter().find(|(rect, _)| squeezed.contains(rect.center())).expect("the squeezed pill's words");
    assert!(short.0.right() <= squeezed.right(), "the words end inside the pill: {short:?} in {squeezed:?}");
    let long = texts.iter().find(|(rect, _)| whole.contains(rect.center())).expect("the whole pill's words");
    assert!(long.0.right() <= whole.right(), "the words end inside the pill: {long:?} in {whole:?}");
    // The galley keeps the whole text however much of it is drawn, so the cut is read from its width.
    assert!(short.0.width() < long.0.width() * 0.6, "the squeezed words are cut short: {short:?} beside {long:?}");
    let full = rux_full_width(&ctx, label);
    assert!((long.0.width() - full).abs() < 1.0, "a pill given its measured width keeps every letter: {long:?}, {full}");
}

/// How wide the label is laid out whole, in the pill's own style.
fn rux_full_width(ctx: &egui::Context, label: &str) -> f32 {
    let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
    rux::text::measure(&painter, rux::Style::sans(12.5).semibold(), label).x
}

/// The title bar, the toasts, the tree and the table's chosen row and fixed row height (`task-3197`).
fn every_oblivion_part(rux: &mut rux::Rux<'_>) {
    use rux::components::{
        Check, Column, Table, Toast, ToastKind, ToastStack, Toasts, TitleBar, Tree, TreeNode, TreeState,
    };
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h));
    rux.ground(at(0.0, 0.0, 1440.0, 900.0));

    let bar = TitleBar::new("Oblivion").icon(Icon::Database);
    let size = bar.measure(rux);
    bar.show(rux, at(0.0, 0.0, 700.0_f32.max(size.x), size.y));
    TitleBar::new("A title long enough that it has to be cut short by the three buttons").maximized(true)
        .show(rux, at(0.0, 50.0, 400.0, size.y));

    let mut toasts = Toasts::new();
    let now = Toasts::now(rux.ctx());
    toasts.push(ToastKind::Info, "Backup started", "Copying 4,212 files to the backup drive.", now);
    toasts.push(ToastKind::Success, "Backup finished", "", now);
    toasts.push(ToastKind::Warning, "Drive is nearly full", "Only 2 GB are left on the backup drive.", now);
    toasts.push_toast(Toast { id: 0, kind: ToastKind::Error, title: "Could not read a folder".into(), body: "Access is denied.\nTry again as an administrator.".into(), born: now, life: None });
    let outcome = ToastStack::new(&mut toasts).show(rux, at(0.0, 0.0, 1440.0, 900.0), now);
    assert!(outcome.expired.is_empty() && outcome.dismissed.is_empty());

    let mut roots = vec![TreeNode::new(1, "Documents").detail("4.2 GB").with_children(vec![
        TreeNode::new(2, "Taxes").detail("120 MB").checked(Check::Checked),
        TreeNode::new(3, "Photos").detail("3.9 GB").lazy(),
    ])];
    rux::components::refresh_checks(&mut roots);
    let mut state = TreeState::default();
    state.expanded.insert(1);
    state.selected = Some(2);
    let tree = Tree::new(&roots);
    let height = tree.height(rux, &state);
    let outcome = tree.show(rux, at(20.0, 120.0, 360.0, height), &mut state);
    assert_eq!(outcome.rows_drawn, 3);

    let columns = [Column { label: "Name", align: rux::components::Align::Left }, Column { label: "Size", align: rux::components::Align::Right }];
    let rows: Vec<Vec<String>> = (0..8).map(|i| vec![format!("file {i}"), format!("{} KB", i * 12)]).collect();
    let table = Table::new(egui::Id::new("fixed-table"), &columns, &rows).row_height(28.0).selected(Some(3));
    let height = table.height_at(rux, 360.0);
    let outcome = table.show(rux, at(420.0, 120.0, 360.0, height));
    assert_eq!(outcome.rows_drawn, 8);
}

#[test]
fn the_title_bar_toasts_tree_and_table_draw_in_both_themes_on_both_screens() {
    for theme in ["dark-neumorphic", "light-neumorphic", "dark-glass"] {
        for screen in [desktop(), phone()] {
            drawn(screen, theme, every_oblivion_part);
        }
    }
}

/// A table of a million rows draws about a screen of them, because it works out which rows overlap the
/// clip rectangle and visits only those. It also draws about a screen when the table is scrolled so far
/// that its first row is millions of points above the window.
#[test]
fn a_table_of_a_million_rows_draws_only_the_rows_that_can_be_seen() {
    use rux::components::{Align, Column, Table};
    let columns = [Column { label: "Name", align: Align::Left }, Column { label: "Size", align: Align::Right }];
    let made = std::cell::Cell::new(0_usize);
    let cells = |index: usize| {
        made.set(made.get() + 1);
        vec![format!("file {index}"), format!("{} KB", index % 977)]
    };
    for scrolled in [0.0_f32, -14_000_000.0] {
        made.set(0);
        let drawn_rows = std::cell::Cell::new(usize::MAX);
        drawn(desktop(), "dark-neumorphic", |rux| {
            let table = Table::lazy(egui::Id::new("million"), &columns, 1_000_000, 28.0, &cells);
            let height = table.height_at(rux, 600.0);
            assert!(height > 27_000_000.0, "the table is allocated its whole height: {height}");
            let rect = Rect::from_min_size(egui::pos2(20.0, scrolled), Vec2::new(600.0, height));
            drawn_rows.set(table.selected(Some(5)).show(rux, rect).rows_drawn);
        });
        // The ui's clip rectangle is the 1440 by 900 screen, which holds at most 33 rows of 28 points.
        assert!(drawn_rows.get() <= 40, "scrolled {scrolled}: drew {} rows", drawn_rows.get());
        if scrolled == 0.0 {
            assert!(drawn_rows.get() >= 25, "the screen is full of rows: {}", drawn_rows.get());
        }
        // `drawn` runs the body once, and the cells are made for the rows drawn and the width sample only.
        assert!(made.get() <= 40 + 64 * 2 + 8, "scrolled {scrolled}: made the cells of {} rows", made.get());
    }
}

/// A tree of a hundred thousand open rows draws only the rows inside the clip rectangle.
#[test]
fn a_tree_of_a_hundred_thousand_rows_draws_only_the_rows_that_can_be_seen() {
    use rux::components::{Tree, TreeNode, TreeState};
    let roots: Vec<TreeNode> = (0..100_u64)
        .map(|folder| {
            let children = (0..1000_u64).map(|file| TreeNode::new(1 + folder * 2000 + 1 + file, "file.bin").detail("12 KB")).collect();
            TreeNode::new(1 + folder * 2000, "folder").with_children(children)
        })
        .collect();
    let mut state = TreeState::default();
    for folder in 0..100_u64 {
        state.expanded.insert(1 + folder * 2000);
    }
    assert_eq!(rux::components::visible_rows(&roots, &state), 100_100);
    let counted = std::cell::Cell::new(usize::MAX);
    drawn(desktop(), "light-neumorphic", |rux| {
        let tree = Tree::new(&roots);
        let height = tree.height(rux, &state);
        assert!(height > 2_800_000.0);
        let rect = Rect::from_min_size(egui::pos2(20.0, 0.0), Vec2::new(600.0, height));
        counted.set(tree.show(rux, rect, &mut state).rows_drawn);
    });
    assert!((25..=40).contains(&counted.get()), "drew {} rows", counted.get());
}

/// Press and release the primary button at `at` over three frames, running `body` each frame, and answer
/// what `body` returned on the frame the button came up.
fn clicked_at<T>(at: egui::Pos2, mut body: impl FnMut(&mut rux::Rux<'_>) -> T) -> T {
    let ctx = egui::Context::default();
    rux::text::install(&ctx);
    let state = RuxState::new(Theme::named("dark-neumorphic").expect("a theme"));
    state.set_screen(desktop());
    let button = |pressed: bool| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let frames = [vec![], vec![egui::Event::PointerMoved(at)], vec![egui::Event::PointerMoved(at), button(true)], vec![button(false)]];
    let mut last = None;
    for (index, events) in frames.into_iter().enumerate() {
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(egui::pos2(0.0, 0.0), desktop().size));
        input.time = Some(index as f64 * 0.05);
        input.events = events;
        let mut output = ctx.run_ui(input, |ui| {
            let area = ui.max_rect();
            rux::layer(ui, &state, egui::Id::new("click"), area, |rux| last = Some(body(rux)));
        });
        output.textures_delta.clear();
    }
    last.expect("a frame ran")
}

#[test]
fn pressing_a_tree_checkbox_arrow_and_row_reports_each_of_them() {
    use rux::components::{Check, Tree, TreeEvent, TreeNode, TreeState};
    let roots = vec![TreeNode::new(7, "Documents").with_children(vec![TreeNode::new(8, "Taxes")])];
    let at = |x: f32| egui::pos2(x, 14.0);
    // Depth zero: the row starts at 20, the arrow is 28 to 46, the checkbox 48 to 64, the label after it.
    for (x, expected) in [
        (37.0, TreeEvent::Toggled { id: 7, open: true }),
        (56.0, TreeEvent::CheckChanged { id: 7, check: Check::Checked }),
        (200.0, TreeEvent::Selected { id: 7 }),
    ] {
        let mut state = TreeState::default();
        let outcome = clicked_at(at(x), |rux| {
            let tree = Tree::new(&roots);
            let rect = Rect::from_min_size(egui::pos2(20.0, 0.0), Vec2::new(400.0, tree.height(rux, &state)));
            tree.show(rux, rect, &mut state)
        });
        assert_eq!(outcome.events, vec![expected], "a press at x {x}");
    }
}

#[test]
fn pressing_a_row_of_a_table_reports_its_index() {
    use rux::components::{Align, Column, Table};
    let columns = [Column { label: "Name", align: Align::Left }];
    let rows: Vec<Vec<String>> = (0..5).map(|i| vec![format!("row {i}")]).collect();
    // The header is 28 points, so row 2 spans 84 to 112.
    let outcome = clicked_at(egui::pos2(100.0, 98.0), |rux| {
        let table = Table::new(egui::Id::new("press"), &columns, &rows).row_height(28.0).selected(None);
        let rect = Rect::from_min_size(egui::pos2(20.0, 0.0), Vec2::new(300.0, table.height_at(rux, 300.0)));
        table.show(rux, rect)
    });
    assert_eq!(outcome.clicked, Some(2));
}

/// The parts Oblivion took from Unluminous (Oblivion `task-3255`): the agent chat, the tabs, the side list
/// and the settings card, with a transcript scrolled so some of its cards are cut by its clip.
fn every_unluminous_part(rux: &mut rux::Rux<'_>) {
    use rux::components::{
        AgentHeader, ChatNotice, Markdown, NavEntry, NoticeKind, PromptBox, SettingRow, SettingsCard, SideNav, Tab, Tabs,
        ToolRun, ToolRuns, ToolState, Transcript, TranscriptState, UserBubble,
    };
    let at = |y: f32, w: f32, h: f32| Rect::from_min_size(egui::pos2(20.0, y), Vec2::new(w, h));
    rux.ground(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(420.0, 1400.0)));
    let mut prompt = "first line\nsecond line\nthird".to_owned();
    let height = PromptBox::new(&mut prompt).height(rux, 360.0);
    PromptBox::new(&mut prompt).hint("Ask").show(rux, at(20.0, 360.0, height));
    PromptBox::new(&mut String::new()).hint("Ask").busy(true).show(rux, at(120.0, 360.0, 60.0));
    let mut state = TranscriptState { offset: 80.0, content: 900.0, follow: false };
    Transcript::new(&mut state).show(rux, at(200.0, 360.0, 300.0), |rux, page, _| {
        let mut y = page.top();
        UserBubble::new("Back up my code every night").show(rux, Rect::from_min_size(egui::pos2(page.left(), y), Vec2::new(page.width(), 40.0)));
        y += 50.0;
        AgentHeader::new("claude").time("working").working(true).show(rux, Rect::from_min_size(egui::pos2(page.left(), y), Vec2::new(page.width(), 34.0)));
        y += 40.0;
        let runs = [ToolRun { name: "plans".into(), state: ToolState::Running, took_ms: None }, ToolRun { name: "run".into(), state: ToolState::Failed, took_ms: Some(1200) }];
        let strip = ToolRuns::new(&runs).open(true);
        let height = strip.height();
        strip.show(rux, Rect::from_min_size(egui::pos2(page.left(), y), Vec2::new(page.width(), height)));
        y += height + 10.0;
        let source = "# Plan\n\n**Dev** and `code`\n\n- a\n  - b\n1. c\n\n```\nfn main() {}\n```\n\n> quote\n\n---\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n[link](https://example.com)";
        let markdown = Markdown::new(source);
        let height = markdown.height(rux, page.width());
        markdown.show(rux, Rect::from_min_size(egui::pos2(page.left(), y), Vec2::new(page.width(), height)));
        y += height + 10.0;
        for kind in [NoticeKind::Working, NoticeKind::Failed, NoticeKind::Info] {
            let notice = ChatNotice::new(kind, "Starting claude").detail("7 s");
            let height = notice.height(rux, page.width());
            notice.show(rux, Rect::from_min_size(egui::pos2(page.left(), y), Vec2::new(page.width(), height)));
            y += height + 8.0;
        }
        y - page.top()
    });
    let tabs = [Tab::new("Errors and warnings").count("0"), Tab::new("Info").count("14,036").mark(Icon::Layers)];
    Tabs::new(&tabs, 1).show(rux, at(520.0, 360.0, 36.0));
    let entries = [NavEntry::Caption("Backups"), NavEntry::item("Overview", Icon::Home), NavEntry::item("Plans", Icon::Docs).note("3"), NavEntry::Spacer, NavEntry::item("Settings", Icon::Settings)];
    SideNav::new(&entries, Some(1)).show(rux, at(580.0, 200.0, 260.0));
    let inner = SettingsCard::new("Window").note("running").show(rux, at(860.0, 360.0, SettingsCard::height_for(120.0)));
    SettingRow::new("Start with Windows").description("The agent starts when you sign in.").show(rux, inner);
}

#[test]
fn every_unluminous_part_draws_in_every_theme_on_both_screens() {
    for theme in ["light-neumorphic", "dark-neumorphic", "unluminous-dark", "unluminous-light"] {
        drawn(desktop(), theme, every_unluminous_part);
        drawn(phone(), theme, every_unluminous_part);
    }
}

/// A transcript clips the surfaces drawn in it to its own rectangle (Oblivion `task-3255`). `Ui::set_clip_rect`
/// does not reach rux's chrome, so before this a bubble scrolled past the top of a conversation was drawn over
/// whatever was above it.
#[test]
fn a_transcript_clips_the_surfaces_drawn_in_it() {
    use rux::components::{Transcript, TranscriptState, UserBubble};
    let ctx = egui::Context::default();
    rux::text::install(&ctx);
    let state = RuxState::new(Theme::named("unluminous-dark").unwrap());
    let chrome = rux::Chrome::recording();
    let area = Rect::from_min_size(egui::pos2(20.0, 100.0), Vec2::new(300.0, 200.0));
    let mut input = egui::RawInput::default();
    input.screen_rect = Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(400.0, 400.0)));
    let mut items = Vec::new();
    for _ in 0..2 {
        let mut output = ctx.run_ui(input.clone(), |ui| {
            let mut rux = rux::Rux { ui, state: &state, chrome: &chrome };
            let mut scrolled = TranscriptState { offset: 120.0, content: 600.0, follow: false };
            Transcript::new(&mut scrolled).show(&mut rux, area, |rux, page, _| {
                for index in 0..6 {
                    let row = Rect::from_min_size(egui::pos2(page.left(), page.top() + index as f32 * 100.0), Vec2::new(page.width(), 60.0));
                    UserBubble::new("A message that has scrolled up past the top").show(rux, row);
                }
                600.0
            });
        });
        output.textures_delta.clear();
        items = chrome.take();
    }
    let clip = items.iter().position(|item| matches!(item, rux::Decor::Clip { rect, outside: false, .. } if *rect == area)).expect("the transcript clips to its rectangle");
    // The unclip that matches it, counting the clips the surfaces inside record for their own shadows.
    let mut depth = 0;
    let unclip = items.iter().enumerate().skip(clip).find_map(|(index, item)| {
        match item {
            rux::Decor::Clip { .. } => depth += 1,
            rux::Decor::Unclip => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        None
    });
    let unclip = unclip.expect("and lets go of the clip");
    let inside = items[clip..unclip].iter().filter(|item| matches!(item, rux::Decor::Rect { .. })).count();
    let before = items[..clip].iter().filter(|item| matches!(item, rux::Decor::Rect { .. })).count();
    assert!(inside >= 6, "every bubble's surface is inside the clip: {inside} of them");
    assert_eq!(before, 0, "nothing the transcript drew is outside its clip");
}
