//! The gear and the Settings screen. Each test says what the machine's settings are.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, Color32, Key, Theme, ThemePreference};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::Entry;

use crate::core::prefs::{Prefs, FILE, TEMPORARY};
use crate::core::{AppCore, View};
use crate::platform::{Settings, SystemColors};
use crate::testing::{until, Agent, Fixture, Widget, Window, MENU_ENTRY};
use crate::ui::kit::{Density, Palette};

const SIZES: [(f32, f32); 3] = [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)];

const EIGHT: [View; 8] =
    [View::Space, View::Growth, View::Explain, View::Plan, View::Quarantine, View::System, View::Programs, View::Agent];

const NAMES: [Msg; 8] =
    [Msg::NavSpace, Msg::NavGrowth, Msg::NavExplain, Msg::NavPlan, Msg::NavQuarantine, Msg::NavSystem, Msg::NavPrograms, Msg::NavAgent];

/// A fixture on a machine that moves, with a graphics card and no high contrast.
fn fixture(name: &str, lang: Lang) -> Fixture {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    machine(&f, true, false);
    f
}

fn machine(f: &Fixture, animations: bool, software: bool) {
    f.core.platform.replace(Some(Settings { animations, contrast: None, software }));
}

fn view(f: &Fixture) -> View {
    f.core.shared.lock().unwrap().view
}

fn gear(window: &Window, lang: Lang) -> Widget {
    control(window, Role::Button, lang.t(Msg::SettingsTitle))
}

fn has_gear(window: &Window, lang: Lang) -> bool {
    window.widgets.iter().any(|w| w.role == Role::Button && w.text == lang.t(Msg::SettingsTitle))
}

fn focus_is_on_the_gear(window: &Window, lang: Lang) -> bool {
    window.focused().is_some_and(|id| window.rect_of(id) == gear(window, lang).rect)
}

fn heading(window: &Window) -> String {
    let found = window.headings();
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].clone()
}

fn inside(window: &Window, rect: egui::Rect) -> bool {
    egui::Rect::from_min_size(egui::Pos2::ZERO, window.size).expand(0.5).contains_rect(rect)
}

/// The one of a role with this name.
fn control(window: &Window, role: Role, name: &str) -> Widget {
    let found = window.widgets.iter().find(|w| w.role == role && w.text == name);
    found.unwrap_or_else(|| panic!("no {role:?} {name:?}: {:#?}", window.widgets)).clone()
}

fn kept(f: &Fixture) -> Prefs {
    Prefs::read(&f.data)
}

fn preference(app: &AppCore) -> ThemePreference {
    app.context().options(|o| o.theme_preference)
}

fn held() -> Entry {
    Entry {
        id: "demo".into(),
        plan_hash: "demo".into(),
        original: r"C:\Users\demo\cache".into(),
        stored: r"C:\Users\demo\stored".into(),
        file_id: "1".into(),
        is_dir: true,
        rule_id: "vscode-caches".into(),
        class: wdc_core::rules::Class::RegenerableCache,
        bytes_on_disk: 1,
        expected_freed_bytes: 1,
        moved_at: 0,
        explained: true,
    }
}

#[test]
fn the_gear_opens_and_closes_settings_and_says_so() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = fixture(&format!("settings-gear-{width}-{}", lang.tag()), lang);
            f.core.set_view(View::Growth);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let said = format!("{width} {lang:?}");
            let button = gear(&window, lang);
            assert!(inside(&window, button.rect) && button.rect.right() >= width - 24.0, "{said}: {button:?}");
            assert_eq!((button.selected, button.checked), (Some(false), Some(false)), "{said}");
            window.click_at(button.rect.center());
            window.draw();
            assert!(view(&f) == View::Settings, "{said}");
            assert_eq!(heading(&window), lang.t(Msg::SettingsTitle), "{said}");
            let button = gear(&window, lang);
            assert_eq!((button.selected, button.checked), (Some(true), Some(true)), "{said}");
            // Not the second of a double click.
            window.wait(1.0);
            window.click_at(button.rect.center());
            window.draw();
            assert!(view(&f) == View::Growth, "{said}");
        }
    }
}

#[test]
fn the_gear_is_not_drawn_while_the_person_decides() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = fixture(&format!("settings-decides-{width}-{}", lang.tag()), lang);
            let mut agent = Agent::connect(&f);
            agent.apply(&f.long_plan(1), false);
            f.open_id();
            let mut window = Window::new(&f, width, height);
            window.draw();
            assert!(!has_gear(&window, lang), "{width} {lang:?} request: {:#?}", window.widgets);
            f.core.disconnect_agent();
            assert!(agent.result().is_err());

            let f = fixture(&format!("settings-confirms-{width}-{}", lang.tag()), lang);
            f.hello(true);
            wdc_core::quarantine::record(&f.data, &[held()]).unwrap();
            f.core.set_view(View::Quarantine);
            f.core.shared.lock().unwrap().quarantine.hello = Some(true);
            f.core.refresh_quarantine();
            until("the held list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() == 1);
            f.core.start_delete(true);
            until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
            let mut window = Window::new(&f, width, height);
            window.draw();
            assert!(!has_gear(&window, lang), "{width} {lang:?} confirmation: {:#?}", window.widgets);
            let id = f.core.shared.lock().unwrap().quarantine.confirm.as_ref().expect("open").id;
            f.core.cancel_delete(id);
            window.draw();
            assert!(has_gear(&window, lang), "{width} {lang:?}: back once it is cancelled");
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Way {
    Back,
    Gear,
    Escape,
}

#[test]
fn every_way_back_leads_to_the_screen_left_with_the_focus_on_the_gear() {
    let lang = Lang::En;
    for (width, height) in SIZES {
        let f = fixture(&format!("settings-back-{width}"), lang);
        let mut window = Window::new(&f, width, height);
        for from in EIGHT {
            for way in [Way::Back, Way::Gear, Way::Escape] {
                f.core.set_view(from);
                window.draw();
                let at = gear(&window, lang).rect.center();
                window.click_at(at);
                window.draw();
                assert!(view(&f) == View::Settings, "{width} {from:?} {way:?}");
                match way {
                    Way::Back => window.click(lang.t(Msg::SettingsBack)),
                    Way::Gear => {
                        window.wait(1.0);
                        window.click_at(at);
                    }
                    Way::Escape => window.key(Key::Escape),
                }
                window.draw();
                assert!(view(&f) == from, "{width} {from:?} {way:?}");
                assert!(focus_is_on_the_gear(&window, lang), "{width} {from:?} {way:?}");
                // Away from the gear, so that the next press is one of its own.
                window.wait(1.0);
            }
        }
    }
}

#[test]
fn the_way_back_to_the_quarantine_lists_it_again() {
    let f = fixture("settings-back-quarantine", Lang::En);
    f.core.set_view(View::Quarantine);
    f.core.open_settings();
    wdc_core::quarantine::record(&f.data, &[held()]).unwrap();
    f.core.close_settings();
    until("the held list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() == 1);
}

fn destinations(window: &Window) -> Vec<Widget> {
    let mut found: Vec<Widget> = window.widgets.iter().filter(|w| w.role == Role::Tab).cloned().collect();
    found.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
    found
}

#[test]
fn on_settings_no_destination_is_selected_and_the_keyboard_goes_from_the_screen_left() {
    let lang = Lang::En;
    for (width, height) in SIZES {
        for (n, from) in EIGHT.into_iter().enumerate() {
            let f = fixture(&format!("settings-nav-{width}-{n}"), lang);
            f.core.set_view(from);
            f.core.open_settings();
            let mut window = Window::new(&f, width, height);
            window.draw();
            let tabs = destinations(&window);
            assert_eq!(tabs.len(), 8);
            assert!(tabs.iter().all(|t| t.selected == Some(false)), "{width} {from:?}: {tabs:?}");
            assert_eq!(tabs[n].text, lang.t(NAMES[n]));
            // Tab stops on the screen left and on no other.
            let mut stops = Vec::new();
            for _ in 0..25 {
                window.key(Key::Tab);
                let rect = window.focused().map_or(egui::Rect::NOTHING, |id| window.rect_of(id));
                if let Some(at) = tabs.iter().position(|t| t.rect == rect) {
                    stops.push(at);
                }
            }
            assert!(!stops.is_empty() && stops.iter().all(|s| *s == n), "{width} {from:?}: {stops:?}");
            window.tab_to(tabs[n].rect.center());
            window.key(Key::ArrowRight);
            assert!(view(&f) == EIGHT[(n + 1) % 8], "{width} {from:?}: Right");
            f.core.set_view(from);
            f.core.open_settings();
            window.draw();
            window.tab_to(tabs[n].rect.center());
            window.key(Key::ArrowLeft);
            assert!(view(&f) == EIGHT[(n + 7) % 8], "{width} {from:?}: Left");
            // By the pointer too.
            f.core.set_view(from);
            f.core.open_settings();
            window.draw();
            window.click_at(tabs[n].rect.center());
            window.draw();
            assert!(view(&f) == from, "{width} {from:?}: click");
        }
    }
}

#[test]
fn a_request_takes_the_screen_from_settings_and_decide_later_returns_there() {
    let lang = Lang::En;
    for (width, height) in SIZES {
        let f = fixture(&format!("settings-request-{width}"), lang);
        f.core.set_view(View::Growth);
        f.core.open_settings();
        let mut agent = Agent::connect(&f);
        let mut window = Window::new(&f, width, height);
        window.draw();
        agent.apply(&f.long_plan(1), false);
        f.open_id();
        window.frame(Vec::new());
        assert!(view(&f) == View::Plan && !has_gear(&window, lang), "{width}");
        assert!(destinations(&window).is_empty() && window.find(lang.t(Msg::SettingsBack)).is_none(), "{width}");
        window.draw();
        window.click(lang.t(Msg::AppDecideLater));
        window.draw();
        assert!(view(&f) == View::Settings, "{width}");
        window.wait(1.0);
        window.click(lang.t(Msg::SettingsBack));
        window.draw();
        assert!(view(&f) == View::Growth, "{width}");
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
}

#[test]
fn an_agents_call_switches_the_screen_from_settings_too() {
    let f = fixture("settings-follow", Lang::En);
    f.core.open_settings();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let mut agent = Agent::connect(&f);
    agent.call("quarantine", serde_json::json!({}));
    assert!(agent.result().is_ok());
    window.draw();
    assert!(view(&f) == View::Quarantine);
    assert_eq!(heading(&window), Lang::En.t(Msg::AppHeldEmpty));
}

#[test]
fn back_to_a_plan_with_a_waiting_request_shows_the_request_and_moves_no_focus() {
    let lang = Lang::En;
    for (width, height) in SIZES {
        let f = fixture(&format!("settings-plan-request-{width}"), lang);
        f.core.set_view(View::Plan);
        f.core.open_settings();
        let mut agent = Agent::connect(&f);
        agent.apply(&f.long_plan(1), false);
        f.open_id();
        let mut window = Window::new(&f, width, height);
        window.draw();
        window.click(lang.t(Msg::AppDecideLater));
        window.draw();
        assert!(view(&f) == View::Settings, "{width}");
        window.wait(1.0);
        window.click(lang.t(Msg::SettingsBack));
        window.draw();
        assert!(view(&f) == View::Plan && !has_gear(&window, lang), "{width}");
        window.wait(1.0);
        window.click(lang.t(Msg::AppDecideLater));
        window.draw();
        assert!(view(&f) == View::Settings, "{width}: Decide later returns to Settings");
        // No wish for the focus waited for the gear to come back.
        assert!(!focus_is_on_the_gear(&window, lang), "{width}");
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
}

#[test]
fn a_double_click_on_decide_later_does_not_press_the_gear_that_comes_under_it() {
    let lang = Lang::En;
    for (width, height) in SIZES {
        let f = fixture(&format!("settings-double-{width}"), lang);
        f.core.set_view(View::Growth);
        let mut agent = Agent::connect(&f);
        agent.apply(&f.long_plan(1), false);
        f.open_id();
        let mut window = Window::new(&f, width, height);
        window.draw();
        let later = window.widget(lang.t(Msg::AppDecideLater)).rect;
        let at = egui::pos2(later.right() - 6.0, later.center().y);
        window.click_at(at);
        window.click_at(at);
        window.draw();
        assert!(gear(&window, lang).rect.contains(at), "{width}: the gear is there");
        assert!(view(&f) == View::Growth, "{width}: the second click opened Settings");
        window.wait(1.0);
        window.click_at(at);
        assert!(view(&f) == View::Settings, "{width}: one of its own does");
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
}

#[test]
fn a_double_click_on_the_gear_opens_settings_once_and_closes_it_once() {
    let lang = Lang::En;
    for (width, height) in SIZES {
        let f = fixture(&format!("settings-gear-double-{width}"), lang);
        f.core.set_view(View::Growth);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let at = gear(&window, lang).rect.center();
        for (clicks, expected) in [(2, View::Settings), (2, View::Growth), (3, View::Settings), (4, View::Growth)] {
            window.wait(1.0);
            for _ in 0..clicks {
                window.click_at(at);
            }
            window.draw();
            assert!(view(&f) == expected, "{width}: {clicks} fast clicks");
        }
    }
}

#[test]
fn a_request_that_arrives_between_the_frame_and_the_gear_keeps_the_screen() {
    for from in [View::Growth, View::Settings] {
        let f = fixture(&format!("settings-race-{}", from == View::Settings), Lang::En);
        f.core.set_view(View::Growth);
        if from == View::Settings {
            f.core.open_settings();
        }
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        // The gear is drawn; the request arrives before it acts.
        let mut agent = Agent::connect(&f);
        agent.apply(&f.long_plan(1), false);
        f.open_id();
        if from == View::Settings {
            f.core.close_settings();
        } else {
            f.core.open_settings();
        }
        assert!(view(&f) == View::Plan, "{from:?}: the request lost the screen");
        // Its way back is untouched.
        f.core.decide_later();
        assert!(view(&f) == from, "{from:?}: Decide later");
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
}

#[test]
fn a_choice_by_keyboard_leaves_the_focus_on_it() {
    // The narrow one changes where the controls stand as the language does.
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0), (250.0, 600.0)] {
        for by in [By::Enter, By::Space] {
            for unwritable in [false, true] {
                let f = fixture(&format!("settings-focus-{width}-{by:?}-{unwritable}"), Lang::En);
                if unwritable {
                    // The line that says so appears above the options with the first choice.
                    std::fs::create_dir(f.data.join(TEMPORARY)).unwrap();
                }
                f.core.open_settings();
                let mut window = Window::new(&f, width, height);
                window.draw();
                for (role, name) in [
                    (Role::RadioButton, "Português (Brasil)"),
                    (Role::RadioButton, "English"),
                    (Role::RadioButton, "Português (Brasil)"),
                    (Role::RadioButton, "Escuro"),
                    (Role::Switch, "Animar as dicas"),
                    (Role::Switch, "Animar as dicas"),
                ] {
                    // The first press reaches it by Tab; a second on the same has no Tab.
                    press(&mut window, by, role, name);
                    window.draw();
                    let on = window.focused().map(|id| window.rect_of(id));
                    // The words of the one pressed may be of the language it chose.
                    assert_eq!(on, Some(control(&window, role, name).rect), "{width} {by:?} {unwritable} {name}");
                }
            }
        }
    }
}

#[test]
fn choosing_the_same_value_again_retries_a_write_that_failed() {
    let data = wdc_testkit::fresh_dir("settings-retry");
    let app = open(&data, None);
    std::fs::create_dir(data.join(TEMPORARY)).unwrap();
    app.set_animate_tips(false);
    assert!(app.prefs_not_saved() && !data.join(FILE).exists());
    std::fs::remove_dir(data.join(TEMPORARY)).unwrap();
    app.set_animate_tips(false);
    assert!(!app.prefs_not_saved());
    assert_eq!(Prefs::read(&data), Prefs { animate_tips: false, ..Prefs::default() });
    wdc_testkit::remove_tree(&data);
}

#[test]
fn escape_closes_an_open_menu_before_it_leaves_settings() {
    let f = fixture("settings-escape-menu", Lang::En);
    f.core.open_settings();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.open_menu();
    window.draw();
    assert!(window.find(MENU_ENTRY).is_some(), "the menu is open");
    window.key(Key::Escape);
    assert!(window.find(MENU_ENTRY).is_none() && view(&f) == View::Settings);
    window.key(Key::Escape);
    assert!(view(&f) == View::Space);
}

#[derive(Clone, Copy, Debug)]
enum By {
    Pointer,
    Enter,
    Space,
}

/// Brings the control into view by Tab, presses it, and draws one frame after it.
fn press(window: &mut Window, by: By, role: Role, name: &str) {
    // Where it is may change as the focus brings it into view.
    let there = |window: &Window| window.focused().is_some_and(|id| window.rect_of(id) == control(window, role, name).rect);
    window.draw();
    for _ in 0..40 {
        if there(window) {
            break;
        }
        window.key(Key::Tab);
        // Where the page scrolled to it, the widget's place is read in the frame after.
        window.frame(Vec::new());
    }
    assert!(there(window), "the focus never reached {name:?}");
    match by {
        By::Pointer => window.click_at(control(window, role, name).rect.center()),
        By::Enter | By::Space => {
            let key = if matches!(by, By::Enter) { Key::Enter } else { Key::Space };
            for pressed in [true, false] {
                window.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }]);
            }
        }
    }
    window.frame(Vec::new());
}

#[test]
fn each_option_applies_on_the_next_frame_and_is_in_the_file() {
    for (width, height) in SIZES {
        for by in [By::Pointer, By::Enter, By::Space] {
            let f = fixture(&format!("settings-options-{width}-{by:?}"), Lang::En);
            f.core.open_settings();
            let mut window = Window::new(&f, width, height);
            window.system_theme = Some(Theme::Light);
            window.draw();
            let said = format!("{width} {by:?}");
            assert!(!f.data.join(FILE).exists(), "{said}: nothing is written until something changes");

            press(&mut window, by, Role::RadioButton, "Português (Brasil)");
            assert_eq!(heading(&window), "Configurações", "{said}");
            assert_eq!(control(&window, Role::RadioButton, "Português (Brasil)").checked, Some(true), "{said}");
            assert_eq!(control(&window, Role::RadioButton, "English").checked, Some(false), "{said}");
            assert_eq!(kept(&f), Prefs { language: Some(Lang::PtBr), ..Prefs::default() }, "{said}");

            press(&mut window, by, Role::RadioButton, "Escuro");
            assert_eq!(f.core.context().theme(), Theme::Dark, "{said}");
            assert_eq!(control(&window, Role::RadioButton, "Escuro").checked, Some(true), "{said}");
            assert_eq!(kept(&f).theme, Some(Theme::Dark), "{said}");
            press(&mut window, by, Role::RadioButton, "Claro");
            assert_eq!((f.core.context().theme(), kept(&f).theme), (Theme::Light, Some(Theme::Light)), "{said}");
            // Back to System from a choice: null again, and the system's theme at once.
            window.system_theme = Some(Theme::Dark);
            press(&mut window, by, Role::RadioButton, "Sistema");
            assert_eq!(control(&window, Role::RadioButton, "Sistema").checked, Some(true), "{said}");
            assert_eq!((preference(&f.core), f.core.context().theme()), (ThemePreference::System, Theme::Dark), "{said}");
            let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f.data.join(FILE)).unwrap()).unwrap();
            assert_eq!(file["theme"], serde_json::Value::Null, "{said}");

            assert_eq!(control(&window, Role::Switch, "Animar as dicas").checked, Some(true), "{said}: on by default");
            press(&mut window, by, Role::Switch, "Animar as dicas");
            assert_eq!(control(&window, Role::Switch, "Animar as dicas").checked, Some(false), "{said}");
            assert!(!f.core.prefs().animate_tips && !kept(&f).animate_tips, "{said}");
            press(&mut window, by, Role::Switch, "Animar as dicas");
            assert!(f.core.prefs().animate_tips && kept(&f).animate_tips, "{said}");

            assert_eq!(kept(&f), Prefs { language: Some(Lang::PtBr), theme: None, animate_tips: true, ..Prefs::default() }, "{said}");
        }
    }
}

#[test]
fn system_is_chosen_until_another_is_and_only_it_follows_the_system() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = fixture(&format!("settings-theme-{}", lang.tag()), lang);
        f.core.open_settings();
        let mut window = Window::new(&f, 320.0, 200.0);
        let names = [Msg::SettingsThemeSystem, Msg::SettingsThemeLight, Msg::SettingsThemeDark].map(|m| lang.t(m));
        let marked = |window: &Window| names.map(|n| control(window, Role::RadioButton, n).checked == Some(true));
        window.system_theme = Some(Theme::Dark);
        window.draw();
        let boxes = names.map(|n| control(&window, Role::RadioButton, n).rect);
        assert!(boxes.windows(2).all(|p| p[0].right() <= p[1].left() + 0.5), "{lang:?}: in this order: {boxes:?}");
        assert!(boxes.iter().all(|r| r.left() >= 0.0 && r.right() <= 320.0), "{lang:?}: {boxes:?}");
        assert_eq!(marked(&window), [true, false, false], "{lang:?}: the default");
        assert_eq!(f.core.context().theme(), Theme::Dark, "{lang:?}");
        for (n, theme) in [(1, Some(Theme::Light)), (2, Some(Theme::Dark)), (0, None)] {
            // Tab brings it into view, whatever the pressed one before left there.
            press(&mut window, By::Enter, Role::RadioButton, names[n]);
            assert_eq!(marked(&window), [n == 0, n == 1, n == 2], "{lang:?}");
            assert_eq!(kept(&f).theme, theme, "{lang:?}");
            // The system changes while the app is open.
            for system in [Theme::Light, Theme::Dark, Theme::Light] {
                window.system_theme = Some(system);
                window.frame(Vec::new());
                assert_eq!(f.core.context().theme(), theme.unwrap_or(system), "{lang:?} {theme:?} under {system:?}");
                assert_eq!(marked(&window), [n == 0, n == 1, n == 2], "{lang:?}: the mark is the choice");
            }
        }
    }
}

#[test]
fn the_choices_are_groups_of_radio_buttons_and_the_switch_at_least_24_points_high() {
    for (width, height) in SIZES {
        let f = fixture(&format!("settings-roles-{width}"), Lang::En);
        f.core.open_settings();
        let mut window = Window::new(&f, width, height);
        window.draw();
        for name in ["Language", "Theme"] {
            control(&window, Role::RadioGroup, name);
        }
        let names = ["English", "Português (Brasil)", "System", "Light", "Dark"];
        let mut all: Vec<Widget> = names.map(|n| control(&window, Role::RadioButton, n)).into();
        all.push(control(&window, Role::Switch, "Animate the tips"));
        assert!(all.iter().all(|w| w.rect.height() >= 24.0 && !w.disabled), "{width}: {all:?}");
    }
}

#[test]
fn a_write_that_fails_keeps_the_choice_and_says_so() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = fixture(&format!("settings-unsaved-{}", lang.tag()), lang);
        std::fs::create_dir(f.data.join(TEMPORARY)).unwrap();
        f.core.open_settings();
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        let line = lang.t(Msg::SettingsNotSaved);
        assert!(!window.shows(line));
        press(&mut window, By::Pointer, Role::Switch, lang.t(Msg::SettingsAnimateTips));
        window.draw();
        assert!(window.shows(line), "{lang:?}: {:#?}", window.widgets);
        assert!(!f.core.prefs().animate_tips);
        assert_eq!(control(&window, Role::Switch, lang.t(Msg::SettingsAnimateTips)).checked, Some(false));
        // Once it can be written, the next change writes all that is chosen and the line goes.
        std::fs::remove_dir(f.data.join(TEMPORARY)).unwrap();
        window.wait(1.0);
        press(&mut window, By::Pointer, Role::RadioButton, "Português (Brasil)");
        window.draw();
        assert!(!window.shows(Lang::PtBr.t(Msg::SettingsNotSaved)));
        assert_eq!(kept(&f), Prefs { language: Some(Lang::PtBr), theme: None, animate_tips: false, ..Prefs::default() });
    }
}

#[test]
fn where_nothing_may_move_one_reason_is_said_and_the_switch_keeps_the_choice() {
    for (name, animations, software, reason) in [
        ("on", true, false, None),
        ("less", false, false, Some(Msg::SettingsLessMotion)),
        ("software", true, true, Some(Msg::SettingsNoGraphicsCard)),
        ("both", false, true, Some(Msg::SettingsLessMotion)),
    ] {
        for lang in [Lang::En, Lang::PtBr] {
            for (width, height) in SIZES {
                let f = fixture(&format!("settings-reason-{name}-{width}-{}", lang.tag()), lang);
                machine(&f, animations, software);
                f.core.open_settings();
                let mut window = Window::new(&f, width, height);
                window.draw();
                for msg in [Msg::SettingsLessMotion, Msg::SettingsNoGraphicsCard] {
                    assert_eq!(window.shows(lang.t(msg)), reason == Some(msg), "{name} {lang:?} {width}");
                }
                let switch = lang.t(Msg::SettingsAnimateTips);
                assert_eq!(control(&window, Role::Switch, switch).checked, Some(true));
                press(&mut window, By::Enter, Role::Switch, switch);
                assert_eq!(control(&window, Role::Switch, switch).checked, Some(false), "{name} {lang:?} {width}");
                assert!(!kept(&f).animate_tips);
            }
        }
    }
}

#[test]
fn in_high_contrast_the_one_in_use_is_filled_and_outlined_with_windows_colours() {
    let colours = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::GREEN,
    };
    let f = fixture("settings-contrast", Lang::En);
    f.core.platform.replace(Some(Settings { animations: true, contrast: Some(colours), software: false }));
    f.core.open_settings();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let p = Palette::high_contrast(&colours);
    assert_eq!(window.boxed("English"), (p.current.fill, p.current.edge));
    assert_eq!(window.ink("English"), p.on_current);
    assert_eq!(window.ink("Português (Brasil)"), p.text);
    let track = |window: &Window| {
        let at = control(window, Role::Switch, "Animate the tips").rect;
        let found = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if (r.rect.min - at.min).length() < 1.0 && (r.rect.max - at.max).length() < 1.0 => Some(r.fill),
            _ => None,
        });
        found.expect("the track")
    };
    assert_eq!(track(&window), p.primary);
    press(&mut window, By::Pointer, Role::Switch, "Animate the tips");
    window.draw();
    assert_eq!(track(&window), p.track);
}

/// The navigation's dock, with the assistant's tile in its own plate, and the section's block:
/// the widest boxes of their corners, and all at the height of the dock's.
fn boxes(window: &Window, width: f32, height: f32) -> (egui::Rect, egui::Rect) {
    let d = Density::of(width, height);
    let widest = |radius: u8| {
        window
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.corner_radius == egui::CornerRadius::same(radius) && r.stroke.width == 1.0 => Some(r.rect),
                _ => None,
            })
            // Of two as wide, the upper: the App section's block, not the assistant's under it.
            .max_by(|a, b| a.width().total_cmp(&b.width()).then(b.top().total_cmp(&a.top())))
            .unwrap_or_else(|| panic!("no box of radius {radius}"))
    };
    let radius = egui::CornerRadius::same(d.pick(18, 12, 10));
    let mut dock = widest(d.pick(18, 12, 10));
    for s in &window.shapes {
        match &s.shape {
            egui::Shape::Rect(r) if r.corner_radius == radius && r.stroke.width == 1.0 && r.rect.top() == dock.top() => dock = dock.union(r.rect),
            _ => {}
        }
    }
    (dock, widest(d.pick(12, 10, 8)))
}

/// The thin lines drawn across the block, top to bottom.
fn lines(window: &Window, block: egui::Rect) -> Vec<f32> {
    let mut found: Vec<f32> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, .. } if points[0].y == points[1].y && points[0].x >= block.left() - 1.0 => Some(points[0].y),
            _ => None,
        })
        .filter(|y| *y > block.top() - 30.0 && *y < block.bottom() + 30.0)
        .collect();
    found.sort_by(f32::total_cmp);
    found
}

#[test]
fn the_block_and_the_title_keep_the_docks_edges() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = fixture(&format!("settings-edges-{width}-{}", lang.tag()), lang);
            f.core.open_settings();
            let mut window = Window::new(&f, width, height);
            window.draw();
            let said = format!("{width} {lang:?}");
            let (dock, block) = boxes(&window, width, height);
            assert!((block.left() - dock.left()).abs() <= 1.0 && (block.right() - dock.right()).abs() <= 1.0, "{said}: {block:?} {dock:?}");
            let title = control(&window, Role::Heading, lang.t(Msg::SettingsTitle)).rect;
            let back = control(&window, Role::Button, lang.t(Msg::SettingsBack)).rect;
            assert!((title.left() - dock.left()).abs() <= 1.0 && (back.right() - dock.right()).abs() <= 1.0, "{said}: {title:?} {back:?}");
            assert!(title.right() <= back.left() && title.center().y > back.top() && title.center().y < back.bottom(), "{said}");
        }
    }
}

#[test]
fn the_block_has_its_margin_and_lines_between_the_options_alone() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 600.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = fixture(&format!("settings-lines-{width}-{}", lang.tag()), lang);
            f.core.open_settings();
            let mut window = Window::new(&f, width, height);
            window.draw();
            let said = format!("{width} {lang:?}");
            let (margin, apart) = match Density::of(width, height) {
                Density::Regular => (16.0, 10.0),
                Density::Compact => (10.0, 6.0),
                Density::Tiny => (8.0, 4.0),
            };
            let (_, block) = boxes(&window, width, height);
            let app = control(&window, Role::Label, lang.t(Msg::SettingsApp)).rect;
            assert!((block.top() - app.bottom() - apart).abs() <= 1.0, "{said}: {app:?} {block:?}");
            let language = control(&window, Role::RadioGroup, lang.t(Msg::SettingsLanguage)).rect;
            let theme = control(&window, Role::RadioGroup, lang.t(Msg::SettingsTheme)).rect;
            let tips = control(&window, Role::Switch, lang.t(Msg::SettingsAnimateTips)).rect;
            // The switch ends its line at the block's inner margin, and the last line its foot.
            assert!((block.right() - 1.0 - tips.right() - margin).abs() <= 1.0, "{said}: {tips:?} {block:?}");
            assert!((block.bottom() - 1.0 - tips.bottom() - margin).abs() <= 1.0, "{said}: {tips:?} {block:?}");
            let lines = lines(&window, block);
            assert_eq!(lines.len(), 2, "{said}: {lines:?}");
            assert!(lines[0] > language.bottom() && lines[0] < theme.top(), "{said}: {lines:?}");
            assert!(lines[1] > theme.bottom() && lines[1] < tips.top(), "{said}: {lines:?}");
        }
    }
}

#[test]
fn a_control_goes_under_its_label_where_the_two_do_not_fit_side_by_side() {
    let f = fixture("settings-narrow", Lang::PtBr);
    f.core.open_settings();
    for (width, under) in [(640.0, false), (250.0, true)] {
        let mut window = Window::new(&f, width, 600.0);
        window.draw();
        let label = control(&window, Role::Label, "Idioma").rect;
        let group = control(&window, Role::RadioGroup, "Idioma").rect;
        assert_eq!(group.top() >= label.bottom(), under, "{width}: {label:?} {group:?}");
        assert!(inside(&window, group), "{width}: {group:?}");
    }
}

#[test]
fn every_control_is_reached_by_keyboard_and_shown_whole_in_the_smallest_window() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = fixture(&format!("settings-tiny-keys-{}", lang.tag()), lang);
        // The longest page: the reason and the line of a write that failed.
        machine(&f, false, false);
        std::fs::create_dir(f.data.join(TEMPORARY)).unwrap();
        f.core.set_animate_tips(false);
        f.core.open_settings();
        let mut window = Window::new(&f, 320.0, 200.0);
        window.draw();
        for p in window.painted.iter().filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink)) {
            assert!(p.ink.left() >= 0.0 && p.ink.right() <= 320.0, "{lang:?}: {p:?}");
        }
        let back = control(&window, Role::Button, lang.t(Msg::SettingsBack)).rect;
        let dock_top = destinations(&window)[0].rect.top();
        let wanted = [
            (Role::Button, lang.t(Msg::SettingsBack)),
            (Role::RadioButton, "English"),
            (Role::RadioButton, "Português (Brasil)"),
            (Role::RadioButton, lang.t(Msg::SettingsThemeSystem)),
            (Role::RadioButton, lang.t(Msg::SettingsThemeLight)),
            (Role::RadioButton, lang.t(Msg::SettingsThemeDark)),
            (Role::Switch, lang.t(Msg::SettingsAnimateTips)),
        ];
        let mut reached = Vec::new();
        for _ in 0..40 {
            window.key(Key::Tab);
            let Some(id) = window.focused() else { continue };
            let rect = window.rect_of(id);
            let named = |(role, name): &(Role, &str)| window.widgets.iter().any(|w| w.role == *role && w.text == *name && w.rect == rect);
            let Some(n) = wanted.iter().position(named) else { continue };
            reached.push(n);
            assert!(inside(&window, rect) && rect.bottom() <= dock_top, "{lang:?} {:?}: {rect:?}", wanted[n]);
            if n > 0 {
                assert!(rect.top() >= back.bottom(), "{lang:?} {:?} is under the head: {rect:?}", wanted[n]);
            }
        }
        for (n, control) in wanted.iter().enumerate() {
            assert!(reached.contains(&n), "{lang:?}: {control:?} never had the focus");
        }
    }
}

#[test]
fn settings_rises_into_place_as_a_screen_and_then_draws_nothing() {
    for (name, animations, software, moves) in [("on", true, false, true), ("reduced", false, false, false), ("software", true, true, false)] {
        let f = fixture(&format!("settings-still-{name}"), Lang::En);
        machine(&f, animations, software);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        f.core.open_settings();
        window.frame(Vec::new());
        let title = |window: &Window| control(window, Role::Heading, "Settings").rect.top();
        let first = title(&window);
        window.draw();
        assert_eq!(first > title(&window) + 1.0, moves, "{name}: {first} {}", title(&window));
        for _ in 0..3 {
            assert_eq!(window.frame(Vec::new()), Duration::MAX, "{name}");
        }
    }
}

/// The app as it opens on this folder, in what `--lang` asks for.
fn open(data: &std::path::Path, asked: Option<Lang>) -> Arc<AppCore> {
    crate::opened(egui::Context::default(), data.to_path_buf(), asked)
}

#[test]
fn the_language_is_the_one_asked_for_else_the_one_kept_else_windows() {
    let data = wdc_testkit::fresh_dir("settings-order");
    let windows = Lang::detect();
    let other = if windows == Lang::En { Lang::PtBr } else { Lang::En };
    assert_eq!(open(&data, None).lang(), windows);
    assert_eq!(open(&data, Some(other)).lang(), other);
    assert!(!data.join(FILE).exists(), "nothing is written at start, and --lang is not saved");
    Prefs { language: Some(other), ..Prefs::default() }.write(&data).unwrap();
    assert_eq!(open(&data, None).lang(), other, "the file over Windows");
    assert_eq!(open(&data, Some(windows)).lang(), windows, "--lang over the file");
    assert_eq!(Prefs::read(&data).language, Some(other), "--lang is not saved");
    wdc_testkit::remove_tree(&data);
}

#[test]
fn lang_is_read_from_the_arguments() {
    let args = |a: &[&str]| crate::lang_asked(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(args(&[]), None);
    assert_eq!(args(&["--lang", "pt-BR"]), Some(Lang::PtBr));
    assert_eq!(args(&["--lang", "en", "--lang", "fr"]), Some(Lang::En));
    assert_eq!(args(&["--lang"]), None);
}

#[test]
fn a_change_alters_only_its_own_field_of_what_the_file_held() {
    let data = wdc_testkit::fresh_dir("settings-own-field");
    Prefs { language: Some(Lang::PtBr), ..Prefs::default() }.write(&data).unwrap();
    let app = open(&data, Some(Lang::En));
    app.choose_theme(Some(Theme::Dark));
    assert_eq!(Prefs::read(&data), Prefs { language: Some(Lang::PtBr), theme: Some(Theme::Dark), animate_tips: true, ..Prefs::default() });
    app.set_animate_tips(false);
    assert_eq!(Prefs::read(&data), Prefs { language: Some(Lang::PtBr), theme: Some(Theme::Dark), animate_tips: false, ..Prefs::default() });
    wdc_testkit::remove_tree(&data);
}

#[test]
fn the_second_app_on_a_folder_opens_as_the_first_left_it() {
    let data = wdc_testkit::fresh_dir("settings-two");
    let first = open(&data, None);
    assert_eq!((preference(&first), first.prefs()), (ThemePreference::System, Prefs::default()));
    let other = if first.lang() == Lang::En { Lang::PtBr } else { Lang::En };
    first.choose_language(other);
    first.choose_theme(Some(Theme::Light));
    first.set_animate_tips(false);
    let second = open(&data, None);
    // The theme is set before any frame is drawn.
    assert_eq!((second.lang(), preference(&second), second.prefs().animate_tips), (other, ThemePreference::Light, false));
    second.choose_theme(None);
    let third = open(&data, None);
    assert_eq!((preference(&third), third.prefs().theme), (ThemePreference::System, None));
    wdc_testkit::remove_tree(&data);
}

#[test]
fn a_broken_file_is_no_error_and_stays_until_something_is_changed() {
    let data = wdc_testkit::fresh_dir("settings-broken");
    std::fs::write(data.join(FILE), "not json").unwrap();
    let app = open(&data, None);
    assert_eq!((app.prefs(), app.prefs_not_saved()), (Prefs::default(), false));
    assert_eq!(std::fs::read_to_string(data.join(FILE)).unwrap(), "not json");
    app.set_animate_tips(false);
    assert_eq!(Prefs::read(&data), Prefs { animate_tips: false, ..Prefs::default() });
    wdc_testkit::remove_tree(&data);
}
