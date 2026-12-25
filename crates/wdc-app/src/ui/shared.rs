//! The colours and the lookup that several screens use.

use std::sync::OnceLock;

use eframe::egui::{self, Color32};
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

/// The class of the item's built-in rule, the one the engine goes by: none for a rule this
/// version does not have. What a plan's file says of a class is not read.
pub(super) fn class_of(item: &PlanItem) -> Option<Class> {
    rule_of(&item.rule_id).map(|r| r.class)
}

/// Whether what this frame drew in `visible` was in front of the person: the window has the
/// focus, no menu is open and no tooltip lies over it.
pub(super) fn uncovered(ctx: &egui::Context, visible: egui::Rect) -> bool {
    let layers = ctx.memory(|m| m.areas().visible_layer_ids());
    let mut tooltips = layers.iter().filter(|l| l.order == egui::Order::Tooltip);
    let under_tooltip = tooltips.any(|l| ctx.memory(|m| m.area_rect(l.id)).is_some_and(|r| r.intersects(visible)));
    ctx.input(|i| i.focused) && !egui::Popup::is_any_open(ctx) && !under_tooltip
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
    /// When and where the latest click of the pointer ended.
    last: Option<(f64, egui::Pos2)>,
    /// The click after which `screen` became what it is.
    changed: Option<(f64, egui::Pos2)>,
    /// The latest press was the second of a double click on what changed under it, or of one
    /// with a press that was such a second.
    second: bool,
    /// When and where the latest such press began: a chain of fast presses is one click.
    ignored: Option<(f64, egui::Pos2)>,
}

fn clicks() -> egui::Id {
    egui::Id::unique("second-click")
}

/// Looks at this frame's presses, before anything is drawn. `screen` is the decision on screen,
/// if one is.
pub(super) fn watch_clicks(ctx: &egui::Context, screen: Option<(bool, u64)>) {
    let (delay, near) = ctx.options(|o| (o.input_options.max_double_click_delay, o.input_options.max_click_dist));
    let (now, events) = ctx.input(|i| (i.time, i.events.clone()));
    let mut c: Clicks = ctx.data(|d| d.get_temp(clicks())).unwrap_or_default();
    if c.screen != screen {
        c.screen = screen;
        c.changed = c.last.filter(|(at, _)| now - at < delay);
    }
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

/// Whether this click of the pointer is the second of a double click whose first changed what is
/// under it: it belongs to the screen of the first, and answers nothing here. A click by the
/// keyboard is never one.
pub(super) fn second_click(ui: &egui::Ui, button: &egui::Response) -> bool {
    button.clicked_by(egui::PointerButton::Primary) && ui.data(|d| d.get_temp::<Clicks>(clicks())).is_some_and(|c| c.second)
}
