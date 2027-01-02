//! The colours and the lookup that several screens use.

use std::sync::OnceLock;

use eframe::egui::{self, Color32};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::PlanItem;
use wdc_core::rules::Class;

use super::kit::Palette;

/// What needs the person's attention.
pub(super) fn orange(ui: &egui::Ui) -> Color32 {
    Palette::of(ui).amber
}

/// The built-in rule with this id. Read once: a list of items asks for one per item, each frame.
pub(super) fn rule_of(id: &str) -> Option<&'static wdc_core::rules::Rule> {
    static RULES: OnceLock<Vec<wdc_core::rules::Rule>> = OnceLock::new();
    RULES.get_or_init(|| wdc_core::rules::RuleSet::built_in().rules).iter().find(|r| r.id == id)
}

/// What the list calls an item of this rule, and what happens to the person if it goes. None for
/// a rule this version does not have. An editor's name comes from its exact prefix, the longest
/// first, and only the rules of an editor take one.
pub(crate) fn item_words(lang: Lang, rule_id: &str) -> Option<(String, String)> {
    rule_of(rule_id)?;
    let (app, rest) = editor_of(rule_id).unwrap_or(("", rule_id));
    let (name, line) = match (app.is_empty(), rest) {
        (true, "pip-cache") => (Msg::ItemNamePip, Msg::ItemLinePip),
        (true, "uv-cache") => (Msg::ItemNameUv, Msg::ItemLineUv),
        (true, "playwright-browsers") => (Msg::ItemNamePlaywright, Msg::ItemLinePlaywright),
        (true, "temp-old") => (Msg::ItemNameTemp, Msg::ItemLineTemp),
        (true, "nvidia-ota-artifacts") => (Msg::ItemNameNvidiaOta, Msg::ItemLineNvidiaOta),
        (true, "nvidia-shader-caches") => (Msg::ItemNameShaders, Msg::ItemLineShaders),
        (true, "steam-htmlcache") => (Msg::ItemNameSteam, Msg::ItemLineSteam),
        (true, "edge-cache") => (Msg::ItemNameEdge, Msg::ItemLineEdge),
        (true, "claude-desktop-data") => (Msg::ItemNameClaude, Msg::ItemLineClaude),
        (false, "obsolete-extension") => (Msg::ItemNameObsolete, Msg::ItemLineObsolete),
        (false, "staging-folder") => (Msg::ItemNameStaging, Msg::ItemLineStaging),
        (false, "installed-extension") => (Msg::ItemNameInstalled, Msg::ItemLineInstalled),
        (false, "caches") => (Msg::ItemNameEditorCaches, Msg::ItemLineEditorCaches),
        (false, "workspace-storage") => (Msg::ItemNameWorkspace, Msg::ItemLineWorkspace),
        (true, "cpptools-ipch") => (Msg::ItemNameCpptools, Msg::ItemLineCpptools),
        (true, "windows-component-store") => (Msg::ItemNameComponentStore, Msg::ItemLineComponentStore),
        (true, "windows-old") => (Msg::ItemNameWindowsOld, Msg::ItemLineWindowsOld),
        (true, "package-cache") => (Msg::ItemNamePackageCache, Msg::ItemLinePackageCache),
        (true, "windows") => (Msg::ItemNameWindows, Msg::ItemLineWindows),
        _ => return None,
    };
    let fill = |msg| lang.fmt(msg, &[("app", app)]);
    Some((fill(name), fill(line)))
}

/// The editor a rule id is for, and the rest of the id.
pub(super) fn editor_of(rule_id: &str) -> Option<(&'static str, &str)> {
    [("vscode-insiders-", "VS Code Insiders"), ("vscode-", "VS Code"), ("cursor-", "Cursor")]
        .into_iter()
        .find_map(|(prefix, app)| rule_id.strip_prefix(prefix).map(|rest| (app, rest)))
}

/// The class of the item's built-in rule, the one the engine goes by: none for a rule this
/// version does not have. What a plan's file says of a class is not read.
pub(super) fn class_of(item: &PlanItem) -> Option<Class> {
    rule_of(&item.rule_id).map(|r| r.class)
}

/// Whether what this frame drew in `visible` was in front of the person: the window has the
/// focus, no menu is open, and neither a tooltip nor the assistant lies over it.
pub(crate) fn uncovered(ctx: &egui::Context, visible: egui::Rect) -> bool {
    let layers = ctx.memory(|m| m.areas().visible_layer_ids());
    let mut tooltips = layers.iter().filter(|l| l.order == egui::Order::Tooltip);
    let under_tooltip = tooltips.any(|l| ctx.memory(|m| m.area_rect(l.id)).is_some_and(|r| r.intersects(visible)));
    #[allow(unused_mut, unused_assignments)]
    let mut under_assistant = false;
    // GUARD-BEGIN(assistant-cover)
    under_assistant = super::assistant::covers(ctx, visible);
    // GUARD-END(assistant-cover)
    ctx.input(|i| i.focused) && !egui::Popup::is_any_open(ctx) && !under_tooltip && !under_assistant
}

/// Seconds as minutes and seconds, such as 4:59.
pub(super) fn clock_text(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// What tells a second click from a first one, kept between frames.
#[derive(Clone, Copy, Default)]
struct Clicks {
    /// The decision on screen: whether it is a confirmation, and its id.
    screen: Option<(bool, u64)>,
    /// Whether the assistant is open and docked, and where it was moved.
    assistant: super::assistant::Signature,
    /// When and where the latest click of the pointer ended.
    last: Option<(f64, egui::Pos2)>,
    /// The click after which `screen` became what it is.
    changed: Option<(f64, egui::Pos2)>,
    /// The latest press was the second of a double click on what changed under it, or of one
    /// with a press that was such a second.
    second: bool,
    /// When and where the latest such press began: a chain of fast presses is one click.
    ignored: Option<(f64, egui::Pos2)>,
    /// The click after which the assistant became what it is: the second of a double click
    /// that began with it is not given to the window at all (see [`SecondClicks`]).
    moved: Option<(f64, egui::Pos2)>,
    /// When and where the latest press kept from the window began, and whether its release is
    /// still to come.
    withheld: Option<(f64, egui::Pos2)>,
    withholding: bool,
}

fn clicks() -> egui::Id {
    egui::Id::unique("second-click")
}

/// Looks at this frame's presses, before anything is drawn. `screen` is the decision on screen,
/// if one is, and `assistant` where the assistant stands: a click that changed either has a
/// second that answers nothing.
pub(super) fn watch_clicks(ctx: &egui::Context, screen: Option<(bool, u64)>, assistant: super::assistant::Signature) {
    let (delay, near) = ctx.options(|o| (o.input_options.max_double_click_delay, o.input_options.max_click_dist));
    let (now, events) = ctx.input(|i| (i.time, i.events.clone()));
    let mut c: Clicks = ctx.data(|d| d.get_temp(clicks())).unwrap_or_default();
    if c.screen != screen {
        c.screen = screen;
        c.changed = c.last.filter(|(at, _)| now - at < delay);
    }
    c.assistant_is(assistant, now, delay);
    for event in &events {
        if let egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. } = *event {
            if pressed {
                let follows = |first: Option<(f64, egui::Pos2)>| first.is_some_and(|(at, from)| now - at < delay && from.distance(pos) <= near);
                c.second = follows(c.changed) || follows(c.ignored);
                c.ignored = c.second.then_some((now, pos));
            } else {
                c.last = Some((now, pos));
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(clicks(), c));
}

impl Clicks {
    fn assistant_is(&mut self, assistant: super::assistant::Signature, now: f64, delay: f64) {
        if self.assistant != assistant {
            self.assistant = assistant;
            self.changed = self.last.filter(|(at, _)| now - at < delay);
            self.moved = self.changed;
        }
    }
}

/// Looks, once the frame is drawn, at where the assistant stands now: what a click did to it is
/// known before the next press arrives.
pub(super) fn watch_assistant(ctx: &egui::Context, assistant: super::assistant::Signature) {
    let delay = ctx.options(|o| o.input_options.max_double_click_delay);
    let now = ctx.input(|i| i.time);
    let mut c: Clicks = ctx.data(|d| d.get_temp(clicks())).unwrap_or_default();
    c.assistant_is(assistant, now, delay);
    ctx.data_mut(|d| d.insert_temp(clicks(), c));
}

/// The second press of a double click whose first opened, closed, docked or moved the assistant,
/// or went from a balloon to another screen, never reaches the window: whatever is now under the
/// pointer, a row or a button, does nothing. Taken from the input before egui reads it.
pub(super) struct SecondClicks;

impl egui::Plugin for SecondClicks {
    fn debug_name(&self) -> &'static str {
        "second-clicks"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let Some(mut c) = ctx.data(|d| d.get_temp::<Clicks>(clicks())) else { return };
        let (delay, near) = ctx.options(|o| (o.input_options.max_double_click_delay, o.input_options.max_click_dist));
        let now = input.time.unwrap_or_else(|| ctx.input(|i| i.time));
        input.events.retain(|event| {
            let egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. } = *event else { return true };
            if !pressed {
                return !std::mem::take(&mut c.withholding);
            }
            let follows = |first: Option<(f64, egui::Pos2)>| first.is_some_and(|(at, from)| now - at < delay && from.distance(pos) <= near);
            c.withholding = false;
            // GUARD-BEGIN(panel-second)
            c.withholding = follows(c.moved) || follows(c.withheld);
            // GUARD-END(panel-second)
            c.withheld = c.withholding.then_some((now, pos));
            !c.withholding
        });
        ctx.data_mut(|d| d.insert_temp(clicks(), c));
    }
}

/// egui gives a text that can be selected the sense of a click, and so a screen reader offers to
/// invoke every plain sentence. No control here is a text, so the action comes off each node of a
/// text, a title (a heading) too, in the update alone: selecting and copying go by the widget's
/// own sense. Nothing is done where no update is made.
pub(super) struct PlainText;

impl egui::Plugin for PlainText {
    fn debug_name(&self) -> &'static str {
        "plain-text"
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        let Some(update) = output.platform_output.accesskit_update.as_mut() else { return };
        for (_, node) in &mut update.nodes {
            if matches!(node.role(), egui::accesskit::Role::Label | egui::accesskit::Role::Heading) {
                node.remove_action(egui::accesskit::Action::Click);
            }
        }
    }
}

/// Removes the repeats of an Escape that closed something and is still held (`held`), and says
/// whether there were any: they are nobody's.
pub(super) fn take_repeats(ctx: &egui::Context, held: &mut bool) -> bool {
    if !*held {
        return false;
    }
    ctx.input_mut(|i| {
        let mut repeated = false;
        i.events.retain(|e| match e {
            egui::Event::Key { key: egui::Key::Escape, pressed, repeat, .. } => {
                // A release or a new press ends it, also inside one frame. A release that
                // never arrived is covered: the next press is a new one, not a repeat.
                *held &= *pressed && *repeat;
                repeated |= *held;
                !*held
            }
            _ => true,
        });
        repeated
    })
}

/// Whether this click of the pointer is the second of a double click whose first changed what is
/// under it: it belongs to the screen of the first, and answers nothing here. A click by the
/// keyboard is never one.
pub(super) fn second_click(ui: &egui::Ui, button: &egui::Response) -> bool {
    button.clicked_by(egui::PointerButton::Primary) && ui.data(|d| d.get_temp::<Clicks>(clicks())).is_some_and(|c| c.second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_rule_has_a_name_and_a_line_and_no_two_share_a_name() {
        let rules = wdc_core::rules::RuleSet::built_in().rules;
        assert!(rules.len() > 20);
        for lang in [Lang::En, Lang::PtBr] {
            let mut names = std::collections::HashMap::new();
            for r in &rules {
                let (name, line) = item_words(lang, &r.id).unwrap_or_else(|| panic!("{} has no words", r.id));
                assert!(!name.is_empty() && !line.is_empty() && !format!("{name}{line}").contains('{'), "{}: {name} / {line}", r.id);
                if let Some(other) = names.insert(name.clone(), r.id.clone()) {
                    panic!("{name} names {other} and {}", r.id);
                }
            }
        }
    }

    #[test]
    fn words_are_only_for_rules_this_version_has() {
        for id in ["foo-caches", "vscode-foo-caches", "cursor-pip-cache", "vscode-pip-cache", "caches"] {
            assert_eq!(item_words(Lang::En, id), None, "{id}");
        }
        // Its own, and no editor's.
        assert_eq!(item_words(Lang::En, "nvidia-shader-caches").unwrap().0, "NVIDIA shader cache");
        // The longest prefix first.
        assert_eq!(item_words(Lang::En, "vscode-insiders-caches").unwrap().0, "VS Code Insiders cache");
        assert_eq!(item_words(Lang::PtBr, "cursor-workspace-storage").unwrap().0, "Dados de projetos do Cursor");
    }

    /// The names and lines of the catalogue that no rule gives an item, each with why it stays.
    const GENERIC: [(Msg, &str); 4] = [
        (Msg::ItemNameUnknown, "the name of an item of no rule this version has"),
        (Msg::ItemLineUnknown, "the line of such an item while it is still where it is"),
        (Msg::ItemLineUnknownLeft, "the line of such an item once it has left"),
        (Msg::ItemLineTempMove, "the line of the old temporary item when the act only moves it"),
    ];

    #[test]
    fn every_name_and_line_of_the_catalogue_is_used_by_a_rule_or_is_generic() {
        let rules = wdc_core::rules::RuleSet::built_in().rules;
        let mut unused = Vec::new();
        let mut seen = 0;
        for &msg in Msg::ALL {
            let key = format!("{msg:?}");
            let used = |r: &wdc_core::rules::Rule| {
                let app = editor_of(&r.id).map_or("", |(app, _)| app);
                [Lang::En, Lang::PtBr].into_iter().all(|lang| {
                    let said = if key.starts_with("ItemNames") {
                        super::super::list::several(lang, &r.id)
                    } else if key.starts_with("ItemName") {
                        item_words(lang, &r.id).map(|(name, _)| name)
                    } else {
                        item_words(lang, &r.id).map(|(_, line)| line)
                    };
                    said == Some(lang.fmt(msg, &[("app", app)]))
                })
            };
            if key.starts_with("ItemName") || key.starts_with("ItemLine") {
                seen += 1;
                if !rules.iter().any(used) && !GENERIC.iter().any(|(generic, _)| *generic == msg) {
                    unused.push(key);
                }
            }
        }
        assert!(seen > GENERIC.len(), "no name or line was found in the catalogue");
        assert!(unused.is_empty(), "no built-in rule uses {unused:?}, and they are not listed as generic");
    }

    #[test]
    fn the_tests_list_of_rules_that_move_is_the_built_in_one() {
        let moving = wdc_core::rules::RuleSet::built_in().rules.into_iter().filter(|r| r.action == wdc_core::rules::Action::Quarantine);
        let mut built_in: Vec<String> = moving.map(|r| r.id).collect();
        let mut listed: Vec<String> = crate::testing::MOVING.map(String::from).to_vec();
        built_in.sort();
        listed.sort();
        assert_eq!(listed, built_in, "`MOVING` in testing.rs is not the built-in rules that move");
    }
}
