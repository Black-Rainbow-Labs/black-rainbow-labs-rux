//! The parts Oblivion took from Unluminous (Oblivion `task-3255`): the agent chat's prompt, bubbles,
//! header, tool strip, notices and markdown in a transcript, the tab strip, the side list and the settings
//! card, in one story so they can be compared with Unluminous side by side.

use egui::{Rect, Vec2};
use rux::components::{
    AgentHeader, ChatNotice, Markdown, NavEntry, NoticeKind, PromptBox, SettingRow, SettingsCard, SideNav, Switch, Tab,
    Tabs, ToolRun, ToolRuns, ToolState, Transcript, UserBubble, AGENT_HEADER_HEIGHT, TABS_HEIGHT,
};
use rux::layout::{Flex, Pen};
use rux::{Icon, Rux};

use super::{group, note, Demo, Story, GROUP_GAP};

/// The answer the transcript shows, written the way an agent writes one.
const ANSWER: &str = "I created the plan **Dev Nightly**.\n\n- **Backs up:** `C:\\jason\\dev`\n- **Saves to:** `F:\\Backups` on the 8Tera drive\n- **Leaves out:**\n  - Build output: `target`, `.next`\n  - Installed packages: `node_modules`\n\n| Drive | Free |\n|---|---|\n| F: | 5.7 TB |\n\n```\noblivion-cli run.start --plan \"Dev Nightly\"\n```\n\nThe first backup is the slow one. I can start it now if you want.";

pub fn stories() -> Vec<Story> {
    vec![Story {
        section: "Components",
        name: "Unluminous Kit",
        rule: "Unluminous components/agent_chat, file_tabs.rs, settings_dialog.rs and settings_kit.rs",
        states: &["prompt", "transcript", "markdown", "tool runs", "notice", "tabs", "side nav", "settings card"],
        draw: kit,
        full_bleed: false,
    }]
}

fn kit(rux: &mut Rux<'_>, demo: &mut Demo, area: Rect) -> f32 {
    let mut pen = Pen::new(area);
    note(rux, &mut pen, "The agent chat, the tabs, the side list and the settings card from Unluminous. The transcript clips its cards to its own rectangle; Enter sends and Shift+Enter starts a new line.");
    group(rux, &mut pen, "Agent chat");
    chat(rux, demo, pen.strip(560.0));
    pen.gap(GROUP_GAP);
    group(rux, &mut pen, "Tabs");
    let tabs = [Tab::new("Errors and warnings").count("0"), Tab::new("Info").count("14,036"), Tab::new("All").mark(Icon::Layers)];
    if let Some(chosen) = Tabs::new(&tabs, demo.kit_tabs).show(rux, pen.strip(TABS_HEIGHT)).chosen {
        demo.kit_tabs = chosen;
    }
    pen.gap(GROUP_GAP);
    group(rux, &mut pen, "Side list and settings card");
    let [list, card] = Flex::row(pen.strip(320.0)).gap(24.0).fixed(210.0).fill(1.0).solve();
    let entries = [NavEntry::Caption("Backups"), NavEntry::item("Overview", Icon::Home), NavEntry::item("Plans", Icon::Docs).note("3"), NavEntry::item("Activity", Icon::Clock).note("1 running"), NavEntry::Caption("Help"), NavEntry::item("Assistant", Icon::Chat), NavEntry::Spacer, NavEntry::item("Settings", Icon::Settings)];
    if let Some(chosen) = SideNav::new(&entries, Some(demo.side_nav)).show(rux, list).chosen {
        demo.side_nav = chosen;
    }
    settings(rux, demo, card);
    pen.used()
}

/// A transcript with every part of an answer in it, and the prompt under it.
fn chat(rux: &mut Rux<'_>, demo: &mut Demo, area: Rect) {
    rux::components::chat_card(rux, area, 22.0);
    let inner = rux::layout::Pad::axes(14.0, 16.0).inside(area);
    let prompt_height = PromptBox::new(&mut demo.chat_prompt).hint("Ask for a backup").height(rux, inner.width());
    let [conversation, prompt] = Flex::column(inner).gap(10.0).fill(1.0).fixed(prompt_height).solve();
    let open = demo.tools_open;
    let mut toggled = false;
    Transcript::new(&mut demo.transcript).show(rux, conversation, |rux, page, _seen| {
        let mut pen = Pen::new(page);
        let width = page.width();
        let bubble = UserBubble::new("Back up C:\\jason\\dev every night. Leave out build output.");
        let size = bubble.measure(rux, width);
        bubble.show(rux, pen.strip(size.y));
        pen.gap(14.0);
        AgentHeader::new("claude").time("14 s").show(rux, pen.strip(AGENT_HEADER_HEIGHT));
        pen.gap(8.0);
        let runs = [ToolRun { name: "oblivion_volumes".into(), state: ToolState::Done, took_ms: Some(820) }, ToolRun { name: "oblivion_plans".into(), state: ToolState::Done, took_ms: Some(2_600) }];
        let strip = ToolRuns::new(&runs).open(open);
        let row = pen.strip(strip.height());
        toggled = strip.show(rux, row).toggled;
        pen.gap(10.0);
        let answer = Markdown::new(ANSWER);
        let height = answer.height(rux, width);
        answer.show(rux, pen.strip(height));
        pen.gap(14.0);
        let failed = ChatNotice::new(NoticeKind::Failed, "claude did not answer").detail("No conversation found with session ID: 38bf1f79");
        let row = pen.strip(failed.height(rux, width));
        failed.show(rux, row);
        pen.gap(14.0);
        let starting = ChatNotice::new(NoticeKind::Working, "Starting claude, loading its tools").detail("7 s. The first answer can take a few seconds while the agent starts.");
        let row = pen.strip(starting.height(rux, width));
        starting.show(rux, row);
        pen.used()
    });
    if toggled {
        demo.tools_open = !demo.tools_open;
    }
    PromptBox::new(&mut demo.chat_prompt).hint("Ask for a backup").label("Story prompt").show(rux, prompt);
}

/// A settings card with two switches, each with a description.
fn settings(rux: &mut Rux<'_>, demo: &mut Demo, rect: Rect) {
    let rows = [("Start with Windows", "The agent starts when you sign in and runs backups on schedule."), ("When a backup finishes", "")];
    let width = rect.width() - 40.0;
    let content: f32 = rows.iter().map(|(label, words)| SettingRow::new(label).description(words).height(rux, width)).sum();
    let card = Rect::from_min_size(rect.min, Vec2::new(rect.width(), SettingsCard::height_for(content)));
    let inner = SettingsCard::new("Window").note("2 settings").show(rux, card);
    let mut pen = Pen::new(inner);
    for (index, (label, words)) in rows.iter().enumerate() {
        let row = SettingRow::new(label).description(words);
        let height = row.height(rux, inner.width());
        let control = row.show(rux, pen.strip(height));
        let switch = Switch::new(demo.kit_switches[index]).label(label);
        let size = switch.measure(rux);
        let place = Rect::from_min_size(egui::pos2(control.left(), control.center().y - size.y / 2.0), size);
        if switch.show(rux, place).clicked() {
            demo.kit_switches[index] = !demo.kit_switches[index];
        }
    }
}
