//! "Plan": the drafted plan's two acts, what was left out, the states without a plan, and the
//! motion of its ring.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, Color32, Key};
use wdc_core::explain::WhyNot;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Draft, NotIncluded, Plan};
use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};

use super::says;
use crate::core::act::Act;
use crate::core::{Loaded, View};
use crate::platform::{Settings, SystemColors};
use crate::ui::kit::palette::tests::contrast;
use crate::ui::kit::disk::radii;
use crate::ui::kit::{Density, Palette};
use crate::testing::{hostile, shows_and_never_obeys, until, Agent, Fixture, Window};

const SIZES: [(f32, f32); 2] = [(1120.0, 720.0), (640.0, 400.0)];

/// A fixture whose Plan screen shows a draft of `items` caches and `left` items left out.
fn drafted(name: &str, items: usize, left: usize, lang: Lang) -> Fixture {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    let plan = Plan::new(f.long_plan(items).items, 0);
    let out = |n: usize| NotIncluded { path: format!(r"C:\Users\demo\left-out-{n:02}"), rule_id: None, why_not: vec![WhyNot::NoRule] };
    let draft = Draft { plan, not_included: (0..left).map(out).collect() };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
    f.core.set_view(View::Plan);
    f
}

/// The texts drawn whole, on any page of the list from its top to its end.
pub(crate) fn read_through(window: &mut Window) -> Vec<String> {
    let mut read: Vec<String> = Vec::new();
    window.key(egui::Key::Home);
    for _ in 0..200 {
        let mut new = false;
        for p in window.painted.iter().filter(|p| p.ink.is_positive() && p.clip.expand(1.0).contains_rect(p.ink)) {
            if !read.contains(&p.text) {
                read.push(p.text.clone());
                new = true;
            }
        }
        window.key(egui::Key::PageDown);
        if !new {
            break;
        }
    }
    read
}

/// No text is cut at a side or ends in an ellipsis: what does not fit is above or below, where
/// the list scrolls.
pub(crate) fn nothing_is_cut_at_a_side(window: &Window, said: &str) {
    for p in window.painted.iter().filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink)) {
        assert!(p.ink.left() >= p.clip.left() - 1.0 && p.ink.right() <= p.clip.right() + 1.0, "{said}: {p:?}");
        assert!(p.ink.left() >= -1.0 && p.ink.right() <= window.size.x + 1.0, "{said}: {p:?}");
        // The strip shortens the agent's last call; this screen shortens nothing.
        assert!(!p.elided, "{said}: {p:?}");
    }
}

#[test]
fn both_acts_and_their_figures_are_in_the_window() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = drafted(&format!("plan-acts-{width}-{}", lang.tag()), 3, 0, lang);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let size = wdc_core::fmt::bytes(lang, 3_000_000);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
            // Each act says one line, at every size.
            let (moves, deletes) = (lang.t(Msg::AppPlanShortMove).to_string(), lang.fmt(Msg::AppPlanShortDelete, &[("size", &size)]));
            let texts = [lang.fmt(Msg::AppPlanCanFree, &[("size", &size)]), lang.t(Msg::AppPlanNothingYet).to_string(), moves, deletes];
            for text in texts {
                let found = window.painted.iter().find(|p| p.text == text);
                let found = found.unwrap_or_else(|| panic!("{width} {lang:?} {text}: {:#?}", window.painted));
                assert!(screen.contains_rect(found.ink) && found.clip.expand(1.0).contains_rect(found.ink), "{width} {found:?}");
            }
            let (moves, deletes) = (window.widget(lang.t(Msg::AppApplyPlan)), window.widget(lang.t(Msg::AppApplyPurgeNow)));
            for button in [&moves, &deletes] {
                assert!(screen.contains_rect(button.rect) && !button.disabled, "{width} {lang:?} {button:?}");
            }
            assert!(moves.rect.right() < deletes.rect.left(), "apart: {moves:?} {deletes:?}");
            assert!((moves.rect.top() - deletes.rect.top()).abs() < 0.5, "cards of one size: {moves:?} {deletes:?}");
            nothing_is_cut_at_a_side(&window, &format!("{width} {lang:?}"));
            // How many items it holds is in "Details".
            window.open_details(lang);
            let count = lang.fmt(Msg::AppPlanCount, &[("n", "3")]);
            assert!(read_through(&mut window).contains(&count), "{width} {lang:?}: {:#?}", window.painted);
        }
    }
}

#[test]
fn a_draft_with_no_item_says_how_many_it_left_out() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            for left in [0, 1, 2] {
                let f = drafted(&format!("plan-empty-{width}-{left}-{}", lang.tag()), 0, left, lang);
                let mut window = Window::new(&f, width, height);
                window.draw();
                let said = format!("{width} {lang:?} {left}: {:#?}", window.painted);
                assert!(window.find(lang.t(Msg::CliPlanEmpty)).is_some(), "{said}");
                let (one, two) = (lang.t(Msg::AppPlanStayOne).to_string(), lang.fmt(Msg::AppPlanStay, &[("n", "2")]));
                assert_eq!(window.all(&one).len(), usize::from(left == 1), "{said}");
                assert_eq!(window.all(&two).len(), usize::from(left == 2), "{said}");
                assert!(window.find(&lang.fmt(Msg::AppPlanStay, &[("n", "0")])).is_none(), "{said}");
                nothing_is_cut_at_a_side(&window, &said);
            }
        }
    }
}

#[test]
fn each_button_opens_the_request_of_its_own_act() {
    for (name, button, purge_now) in [("move", Msg::AppApplyPlan, false), ("delete", Msg::AppApplyPurgeNow, true)] {
        let f = drafted(&format!("plan-click-{name}"), 1, 0, Lang::En);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        window.click(Lang::En.t(button));
        let id = f.open_id();
        assert_eq!(f.card().unwrap().purge_now, purge_now);
        f.core.reject(id);
        until("the request to close", || f.card().is_none());
    }
}

#[test]
fn what_an_act_cannot_touch_is_said_and_nothing_to_move_offers_no_act() {
    let f = Fixture::new("plan-partial");
    let mut items = f.long_plan(3).items;
    items[0].rule_id = "demo-unknown-rule".into();
    let (moves, deletes, can) = says(Lang::En, &Act::for_plan(&Plan::new(items.clone(), 0), true));
    assert!(can);
    assert_eq!(moves, Lang::En.t(Msg::AppPlanShortMove));
    assert_eq!(deletes, Lang::En.fmt(Msg::AppPlanShortDelete, &[("size", "1.91 MB")]));
    // That one stays is said once, in a line of its own over both acts.
    let shown = |items: &[wdc_core::plan::PlanItem]| {
        let plan = Plan::new(items.to_vec(), 0);
        f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan, not_included: vec![] })));
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        window
    };
    let window = shown(&items);
    assert_eq!(window.all("1 item stays where it is.").len(), 1, "{:#?}", window.widgets);
    assert!(window.widget("1 item stays where it is.").rect.bottom() <= window.widget(Lang::En.t(Msg::AppApplyPlan)).rect.top());

    for i in &mut items {
        i.rule_id = "demo-unknown-rule".into();
    }
    let window = shown(&items);
    assert!(window.find(Lang::En.t(Msg::AppTitleNothing)).is_some(), "{:#?}", window.widgets);
    assert!(window.find(Lang::En.t(Msg::AppApplyPlan)).is_none() && window.find(Lang::En.t(Msg::AppApplyPurgeNow)).is_none());
}

#[test]
fn every_item_left_out_can_be_read() {
    for (width, height) in SIZES {
        for items in [0, 2] {
            let f = drafted(&format!("plan-left-{width}-{items}"), items, 60, Lang::En);
            let mut window = Window::new(&f, width, height);
            window.draw();
            window.open_details(Lang::En);
            window.open_group(Lang::En);
            let read = read_through(&mut window);
            for n in 0..60 {
                let path = format!(r"C:\Users\demo\left-out-{n:02}");
                assert!(read.contains(&path), "{width} {items}: {path} is not reached");
            }
            nothing_is_cut_at_a_side(&window, &format!("{width} {items}"));
        }
    }
}

#[test]
fn without_a_plan_the_screen_says_what_a_plan_is_or_why_there_is_none() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("plan-states-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        assert!(window.find(lang.t(Msg::AppPlanNone)).is_some(), "{:#?}", window.widgets);
        assert!(!window.widget(lang.t(Msg::AppDraftPlan)).disabled);

        f.core.shared.lock().unwrap().plan.drafting = 1;
        window.draw();
        assert!(window.find(lang.t(Msg::AppPlanDrafting)).is_some(), "{:#?}", window.widgets);
        assert!(window.widget(lang.t(Msg::AppDraftPlan)).disabled);
        // Words, and nothing that moves.
        assert_eq!(window.frame(Vec::new()), Duration::MAX);
        // No second draft starts beside the first.
        f.core.start_draft();
        assert_eq!(f.core.shared.lock().unwrap().plan.drafting, 1);

        {
            let mut s = f.core.shared.lock().unwrap();
            s.plan.drafting = 0;
            s.plan.draft = Some(Err("demonstration: the disk is full".into()));
        }
        window.draw();
        for text in [lang.t(Msg::AppPlanFailed), "demonstration: the disk is full", lang.t(Msg::AppPlanFailedDo)] {
            assert!(window.find(text).is_some(), "{text}: {:#?}", window.widgets);
        }
        // The window's own sentence comes first; the engine's text is the detail under it.
        let (sentence, detail) = (window.widget(lang.t(Msg::AppPlanFailedDo)).rect, window.widget("demonstration: the disk is full").rect);
        assert!(sentence.bottom() <= detail.top(), "{sentence:?} {detail:?}");
        assert!(!window.widget(lang.t(Msg::AppDraftPlan)).disabled);
    }
}

/// A scan of one folder that holds the drafted items.
pub(crate) fn scan_of_demo(f: &Fixture) {
    let dir = |name: &str, parent, bytes| DirNode { name: name.into(), parent, depth: 0, bytes, files: 1, own_bytes: 0, own_files: 0 };
    let dirs = vec![
        dir(r"C:\Users\demo", NO_PARENT, 90_000_000),
        dir("AppData", 0, 60_000_000),
        dir("code", 0, 30_000_000),
    ];
    let report = ScanReport {
        started_unix_ms: 0,
        duration_ms: 0,
        roots: vec![RootReport { path: r"C:\Users\demo".into(), node: Some(0), bytes_on_disk: 90_000_000, files: 3, is_link: false, error: None }],
        totals: Totals::default(),
        dirs,
        top_files: vec![],
        links: vec![],
        errors: vec![],
        excluded: vec![],
        cancelled: false,
        large_files: vec![],
    };
    let children = Arc::new(report.children_index());
    f.core.shared.lock().unwrap().space.loaded = Some(Loaded { report: Arc::new(report), children, real: Default::default() });
}

#[test]
fn the_ring_moves_once_where_motion_is_allowed_and_then_no_frame_is_drawn() {
    for (name, animations, software) in [("on", true, false), ("reduced", false, false), ("software", true, true)] {
        let f = drafted(&format!("plan-motion-{name}"), 2, 0, Lang::En);
        scan_of_demo(&f);
        f.core.platform.replace(Some(Settings { animations, contrast: None, software }));
        let mut window = Window::new(&f, 1120.0, 720.0);
        // The first frames of a window also lay it out; the screen is then opened anew.
        f.core.set_view(View::Space);
        window.draw();
        f.core.set_view(View::Plan);
        let frames = window.frames_until_still();
        assert_eq!(frames > 3, name == "on", "{name}: {frames}");
        assert!(window.widgets.iter().any(|w| w.text.contains("in the last scan")), "{:#?}", window.widgets);
        for _ in 0..3 {
            assert_eq!(window.frame(Vec::new()), Duration::MAX, "{name}");
        }
    }
}

#[test]
fn delete_for_good_is_outlined_and_reads_and_move_stays_filled() {
    let system = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::GREEN,
    };
    let looks = [
        ("dark", egui::Theme::Dark, None, Palette::dark()),
        ("light", egui::Theme::Light, None, Palette::light()),
        ("high contrast", egui::Theme::Dark, Some(system), Palette::high_contrast(&system)),
    ];
    for (name, theme, high, p) in looks {
        let f = drafted(&format!("plan-outlined-{}", name.len()), 2, 0, Lang::En);
        f.core.platform.replace(Some(Settings { animations: false, contrast: high, software: false }));
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.system_theme = Some(theme);
        window.draw();
        let (fill, edge) = window.boxed(Lang::En.t(Msg::AppApplyPurgeNow));
        assert_eq!((fill, edge), (Color32::TRANSPARENT, p.red), "{name}: outlined, not filled");
        let ink = window.ink(Lang::En.t(Msg::AppApplyDeleteShort));
        assert_eq!(ink, p.red, "{name}");
        let read = contrast(ink, p.red_card.fill);
        assert!(read >= 4.5, "{name}: {read:.2}:1");
        assert_eq!(window.boxed(Lang::En.t(Msg::AppApplyPlan)).0, p.primary, "{name}: move is filled");
    }
}

#[test]
fn without_a_plan_the_last_scan_is_the_ring_and_nothing_is_said_to_go() {
    let f = Fixture::new("plan-none-ring");
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let under = Lang::En.t(Msg::AppPlanRingScanned);
    assert!(!window.shows(under), "no scan, no ring: {:#?}", window.widgets);

    scan_of_demo(&f);
    window.draw();
    let name = format!("{} {under}.", wdc_core::fmt::bytes(Lang::En, 90_000_000));
    let ring = window.widget(&name);
    assert!(ring.rect.width() >= 420.0, "the short page gives the ring room: {ring:?}");
    assert!(!window.shows(Lang::En.t(Msg::AppPlanRingUnder)), "{:#?}", window.widgets);
    let amber = Palette::dark().amber_fill;
    let filled = |s: &egui::epaint::ClippedShape| matches!(&s.shape, egui::Shape::Mesh(m) if m.vertices.iter().all(|v| v.color == amber));
    assert!(!window.shapes.iter().any(filled), "no slice");
    assert_eq!(window.frame(Vec::new()), Duration::MAX);
}

#[test]
fn what_stays_and_what_moves_are_counted_in_one_and_in_two() {
    let f = Fixture::new("plan-counts");
    for (stay, said) in [(1, "1 item stays where it is."), (2, "2 items stay where they are.")] {
        let mut items = f.long_plan(stay + 1).items;
        items.iter_mut().skip(1).for_each(|i| i.rule_id = "demo-unknown-rule".into());
        let plan = Plan::new(items, 0);
        f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan, not_included: vec![] })));
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        assert!(window.find(said).is_some(), "{stay}: {:#?}", window.widgets);
    }
}

#[test]
fn the_ring_of_a_plan_and_the_users_rule_are_said_in_plain_portuguese() {
    assert_eq!(Lang::PtBr.t(Msg::AppPlanRingUnder), "podem ser liberados");
    assert_eq!(
        Lang::PtBr.fmt(Msg::AppExplainLocalRule, &[("file", "demo.toml")]),
        "Esta regra vem do seu arquivo demo.toml, por isso ela só informa: nada é movido nem apagado."
    );
}

/// Whether a ring in the focus colour is painted around `at`.
fn ringed(window: &Window, at: egui::Rect, focus: Color32) -> bool {
    window.shapes.iter().any(|s| {
        matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.stroke.color == focus
            && (r.rect.min - at.expand(4.0).min).length() < 1.0 && (r.rect.max - at.expand(4.0).max).length() < 1.0)
    })
}

#[test]
fn both_acts_are_reached_and_pressed_with_the_keyboard_alone() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = drafted(&format!("plan-keys-{width}-{}", lang.tag()), 2, 0, lang);
            let mut window = Window::new(&f, width, height);
            window.system_theme = Some(egui::Theme::Dark);
            window.draw();
            for (name, key, purge_now) in [(Msg::AppApplyPlan, Key::Enter, false), (Msg::AppApplyPurgeNow, Key::Space, true)] {
                let said = format!("{width} {lang:?} {purge_now}");
                let button = window.widget(lang.t(name));
                assert_eq!(button.role, Role::Button, "{said}: {button:?}");
                assert!(!ringed(&window, button.rect, Palette::dark().focus), "{said}: no ring without the focus");
                window.tab_to(button.rect.center());
                let button = window.widget(lang.t(name));
                assert!(ringed(&window, button.rect, Palette::dark().focus), "{said}: no focus ring");
                window.key(key);
                let id = f.open_id();
                assert_eq!(f.card().expect("open").purge_now, purge_now, "{said}");
                window.draw();
                assert!(window.find(lang.t(Msg::AppReject)).is_some(), "{said}: the confirmation is not on screen");
                let told = f.messages().len();
                f.core.reject(id);
                until("the request to close", || f.card().is_none());
                // Its message comes after and moves what is under it: not before the next look.
                until("the rejection's message", || f.messages().len() > told);
                window.draw();
            }
        }
    }
}

/// The words under the ring's figure fit in its core, at every size of the window that has a ring.
#[test]
fn the_words_under_the_plans_ring_fit_under_its_figure() {
    for (width, height, density) in [(1120.0, 720.0, Density::Regular), (1120.0, 599.0, Density::Compact), (640.0, 400.0, Density::Compact), (400.0, 260.0, Density::Tiny)] {
        assert_eq!(Density::of(width, height), density);
        for lang in [Lang::En, Lang::PtBr] {
            let f = drafted(&format!("plan-under-{width}-{}", lang.tag()), 2, 0, lang);
            scan_of_demo(&f);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let under = lang.t(Msg::AppPlanRingUnder);
            let ring = window.widgets.iter().find(|w| w.role == Role::Image);
            // The smaller windows have no room for a ring at all.
            assert_eq!(ring.is_some(), width >= 900.0, "{width}x{height} {lang:?}");
            let Some(ring) = ring else { continue };
            let said = window.painted.iter().find(|p| p.text == under).unwrap_or_else(|| panic!("{width} {lang:?}: {:#?}", window.painted));
            // No wider than the core, the disc the figure and its words are written on, and each
            // corner of its ink clear of the arc around it, so that nothing is cut or covered.
            let r = radii(ring.rect.width());
            let ink = said.ink;
            assert!(ink.width() <= 2.0 * r.core, "{width} {lang:?}: {} in {}", ink.width(), 2.0 * r.core);
            for corner in [ink.left_top(), ink.right_top(), ink.left_bottom(), ink.right_bottom()] {
                let out = corner.distance(ring.rect.center());
                assert!(out < r.held_inner, "{width} {lang:?}: {ink:?} reaches {out} of {}", r.held_inner);
            }
            assert!(!said.elided && said.clip.expand(1.0).contains_rect(said.ink), "{width} {lang:?}: {said:?}");
        }
    }
}

#[test]
fn the_ring_is_an_image_named_with_what_it_shows() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = drafted(&format!("plan-ring-name-{}", lang.tag()), 2, 0, lang);
        scan_of_demo(&f);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let moves = format!("{} {}.", wdc_core::fmt::bytes(lang, 2_000_000), lang.t(Msg::AppPlanRingUnder));
        let ring = window.widgets.iter().find(|w| w.role == Role::Image).expect("the ring");
        assert!(ring.text.starts_with(&format!("{moves} {}", lang.t(Msg::AppPlanRingCaption))), "{ring:?}");
        assert!(ring.text.len() > moves.len() + lang.t(Msg::AppPlanRingCaption).len(), "{ring:?}: the scope is not said");

        window.click(lang.t(Msg::AppApplyPurgeNow));
        let id = f.open_id();
        window.draw();
        // The title's figure, the size on disk.
        let leaves = format!("{} {}.", wdc_core::fmt::bytes(lang, 2_000_000), lang.t(Msg::AppRingLeaves));
        let ring = window.widgets.iter().find(|w| w.role == Role::Image).expect("the request's ring");
        assert!(ring.text.starts_with(&leaves), "{ring:?}");
        f.core.reject(id);
    }
}

/// The farthest a filled shape of this colour reaches from `centre`.
fn reach(window: &Window, ink: egui::Color32, centre: egui::Pos2) -> f32 {
    let meshes = window.shapes.iter().filter_map(|s| match &s.shape {
        egui::Shape::Mesh(m) if m.vertices.iter().all(|v| v.color == ink) => Some(m),
        _ => None,
    });
    meshes.flat_map(|m| m.vertices.iter().map(|v| v.pos.distance(centre))).fold(0.0, f32::max)
}

#[test]
fn the_ring_of_the_approved_request_stays_still_while_its_act_runs() {
    for (purge_now, lang) in [(false, Lang::En), (true, Lang::En), (false, Lang::PtBr), (true, Lang::PtBr)] {
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
            let f = Fixture::new(&format!("screen-running-ring-{purge_now}-{}-{width}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let plan = f.long_plan(2);
            scan_of_demo(&f);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, purge_now);
            let id = f.open_id();
            let mut window = Window::new(&f, width, height);
            window.draw();
            for _ in 0..200 {
                if f.card().expect("a request").seen.unseen() == 0 {
                    break;
                }
                window.key(egui::Key::PageDown);
            }
            f.core.fake.advance(Duration::from_millis(500));
            window.draw();
            let images = |w: &Window| w.widgets.iter().filter(|w| w.role == egui::accesskit::Role::Image).cloned().collect::<Vec<_>>();
            let asked = images(&window);
            assert_eq!(asked.len(), usize::from(width > 900.0), "{asked:#?}");
            let held = f.core.hold_changes();
            let ended = f.core.fake.ended.load(Ordering::SeqCst);
            f.core.approve(id);
            // The thread that answers asks for its frames after the card is gone.
            until("the answer", || f.core.fake.ended.load(Ordering::SeqCst) > ended);
            assert!(f.card().is_none());
            // A scan that ends now is not the one the request was drawn within.
            f.core.shared.lock().unwrap().space.loaded = None;
            window.frame(Vec::new());
            let delay = window.frame(Vec::new());
            assert!(delay > Duration::from_millis(800) && delay <= Duration::from_secs(1), "a frame asked for motion: {delay:?}");
            let heading = lang.t(if purge_now { Msg::AppRunningDelete } else { Msg::AppRunningMove });
            assert_eq!(window.headings(), [heading]);
            let drawn = images(&window);
            if asked.is_empty() {
                assert!(drawn.is_empty(), "no ring in the small window: {drawn:#?}");
            } else {
                let [ring] = &drawn[..] else { panic!("the ring is gone: {:#?}", window.widgets) };
                // What is being done, then the request's figure and words and its scan.
                assert!(ring.text.starts_with(&format!("{heading}. ")), "{}", ring.text);
                let kept = asked[0].text.split_once('.').expect("a sentence").0;
                assert!(ring.text.contains(kept), "{} / {}", ring.text, asked[0].text);
                let scope = lang.fmt(Msg::AppRingOfScan, &[("size", &wdc_core::fmt::bytes(lang, 90_000_000))]);
                assert!(ring.text.ends_with(&scope), "{}", ring.text);
                // The ring at the left, the words beside it.
                assert!(ring.rect.right() <= window.widget(heading).rect.left(), "{ring:?}");
                // In its asked state: the slice stands out of the ring.
                let palette = crate::ui::kit::Palette::dark();
                let ink = if purge_now { palette.red_fill } else { palette.amber_fill };
                let plate = ring.rect.width() / 2.0 / 1.1;
                let out = reach(&window, ink, ring.rect.center());
                assert!(out > plate * 0.97, "the slice is in its place: {out} of {plate}");
                for _ in 0..5 {
                    window.frame(Vec::new());
                    assert!((reach(&window, ink, ring.rect.center()) - out).abs() < 0.01, "it moves");
                }
            }
            drop(held);
            assert_eq!(agent.result().expect("approved")["status"], "approved");
        }
    }
}

#[test]
fn a_scan_whose_figures_cannot_be_told_leaves_the_plans_ring_alone_and_none_without_a_plan() {
    for planned in [true, false] {
        let f = if planned { drafted("plan-nested-scan", 2, 0, Lang::En) } else { Fixture::new("plan-none-nested-scan") };
        scan_of_demo(&f);
        // A folder inside the scanned one, asked before it: its large files are not in the outer's.
        {
            let mut s = f.core.shared.lock().unwrap();
            let loaded = s.space.loaded.as_mut().expect("a scan");
            let mut report = (*loaded.report).clone();
            let inner = RootReport { path: r"C:\Users\demo\AppData".into(), node: Some(1), ..report.roots[0].clone() };
            report.roots.insert(0, inner);
            loaded.report = Arc::new(report);
        }
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let ring = window.widgets.iter().find(|w| w.role == Role::Image);
        assert_eq!(ring.is_some(), planned, "{:#?}", window.widgets);
        if let Some(ring) = ring {
            assert!(ring.text.ends_with(Lang::En.t(Msg::AppRingPlanOnly)), "{ring:?}");
        }
        assert!(!window.widgets.iter().any(|w| w.text.contains("in the last scan")), "{:#?}", window.widgets);
    }
}

#[test]
fn the_title_and_the_ring_say_what_deleting_is_expected_to_free() {
    let f = Fixture::new("plan-title");
    let mut items = f.long_plan(3).items;
    for i in &mut items {
        i.expected_freed_bytes = 500_000;
    }
    // Not counted: no act touches it.
    items[2].rule_id = "demo-unknown-rule".into();
    let draft = |items: &[wdc_core::plan::PlanItem]| Draft { plan: Plan::new(items.to_vec(), 0), not_included: vec![] };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft(&items))));
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let size = wdc_core::fmt::bytes(Lang::En, 1_000_000);
    let title = Lang::En.fmt(Msg::AppPlanCanFree, &[("size", &size)]);
    assert!(window.find(&title).is_some(), "{title}: {:#?}", window.widgets);
    let ring = format!("{size} can be freed.");
    assert!(window.widgets.iter().any(|w| w.text.starts_with(&ring)), "{ring}: {:#?}", window.widgets);

    // Items that free nothing are still items to act on: the figure is said, and it is nothing.
    items.iter_mut().for_each(|i| i.expected_freed_bytes = 0);
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft(&items))));
    window.draw();
    let none = wdc_core::fmt::bytes(Lang::En, 0);
    let title = Lang::En.fmt(Msg::AppPlanCanFree, &[("size", &none)]);
    assert!(window.find(&title).is_some(), "{title}: {:#?}", window.widgets);
    let ring = format!("{none} can be freed.");
    assert!(window.widgets.iter().any(|w| w.text.starts_with(&ring)), "{ring}: {:#?}", window.widgets);

    for i in &mut items {
        i.rule_id = "demo-unknown-rule".into();
    }
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft(&items))));
    window.draw();
    assert!(window.find(Lang::En.t(Msg::AppPlanCanFreeNothing)).is_some(), "{:#?}", window.widgets);
}

#[test]
fn the_ring_holds_what_quarantine_holds_also_after_a_purge() {
    for scan_only in [false, true] {
        let f = Fixture::new(&format!("plan-held-{scan_only}"));
        f.hello(true);
        let cache = f.cache("CachedData");
        let held = {
            let plan = f.plan(&[&cache]);
            let context = f.core.fake.context.lock().unwrap();
            let opts = wdc_core::apply::ApplyOptions { purge_now: false, explained: true };
            let proof = wdc_core::presence::Proof::new(wdc_core::presence::Method::AppApproval);
            let rules = wdc_core::rules::RuleSet::built_in();
            let report = wdc_core::apply::apply(&plan, &rules, &context, &f.data, &opts, &proof, wdc_core::time::now_unix_ms() / 1000).expect("applies");
            report.items.into_iter().filter_map(|i| i.moved).map(|e| e.bytes_on_disk).sum::<u64>()
        };
        assert!(held > 0);
        scan_of_demo(&f);
        if !scan_only {
            let draft = Draft { plan: Plan::new(f.long_plan(1).items, 0), not_included: vec![] };
            f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
        }
        // The list is known before the ring is first worked out: only the purge changes it after.
        f.core.refresh_quarantine();
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let shown = |window: &Window| {
            let screen = &window.app.plan;
            let of = if scan_only { screen.scanned.as_ref().map(|a| a.held) } else { screen.around.as_ref().map(|a| a.held) };
            of.expect("a ring")
        };
        assert_eq!(shown(&window), held, "{scan_only}");
        f.core.set_view(View::Quarantine);
        until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
        f.core.refresh_quarantine();
        f.core.start_delete(true);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let (id, items) = {
            let s = f.core.shared.lock().unwrap();
            let c = s.quarantine.confirm.as_ref().unwrap();
            (c.id, c.seen.len())
        };
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
        let seen: Vec<_> = (0..items).flat_map(|i| [(i, 0, area), (i, 1, area)]).collect();
        f.core.confirm_rows_shown(id, Lang::En, &seen, area);
        f.core.confirm_drawn(id);
        f.core.fake.advance(Duration::from_millis(500));
        f.core.confirm_delete(id);
        until("the question", || !f.core.fake.messages().is_empty());
        f.core.fake.answer(0, true);
        until("the deletion", || wdc_core::quarantine::list(&f.data).is_empty() && !f.core.shared.lock().unwrap().quarantine.busy);
        f.core.set_view(View::Plan);
        window.draw();
        assert_eq!(shown(&window), 0, "{scan_only}: the ring still holds what was purged");
    }
}

#[test]
fn draft_another_stands_level_with_the_title_at_the_contents_right_edge_where_both_fit() {
    for (width, lang, beside) in [(1120.0, Lang::En, true), (1600.0, Lang::PtBr, true), (940.0, Lang::PtBr, false)] {
        let f = drafted(&format!("plan-another-{width}-{}", lang.tag()), 3, 0, lang);
        // With a ring beside it, the column is narrow enough at the last width.
        scan_of_demo(&f);
        if !beside {
            // A figure long enough that the title leaves no room for the button.
            let mut s = f.core.shared.lock().unwrap();
            let mut plan = f.long_plan(3);
            plan.items[0].expected_freed_bytes = u64::MAX;
            s.plan.draft = Some(Ok(Arc::new(Draft { plan, not_included: vec![] })));
        }
        let mut window = Window::new(&f, width, 720.0);
        window.draw();
        let title = window.widgets.iter().find(|w| w.role == Role::Heading).expect("a title").rect;
        let button = window.widget(lang.t(Msg::AppDraftAnother)).rect;
        let row = window.rows().first().expect("a row").rect;
        let said = format!("{width} {lang:?}: {title:?} {button:?} {row:?}");
        if beside {
            assert!((button.center().y - title.center().y).abs() <= 1.0, "{said}");
            assert!((button.right() - row.right()).abs() <= 1.0 && button.left() >= title.right() + 11.0, "{said}");
        } else {
            assert!(button.top() >= title.bottom(), "{said}");
        }
    }
}

/// The page says what it is before it offers another one. The heading is no Tab stop, so the
/// order of the tree is the order it is read in.
#[test]
fn the_heading_is_read_before_draft_another_at_every_density() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        let f = drafted(&format!("plan-read-{width}"), 3, 0, Lang::En);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let heading = window.headings().remove(0);
        let at = |name: &str| window.read.iter().position(|n| n == name).unwrap_or_else(|| panic!("{width}: {name} in {:#?}", window.read));
        assert!(at(&heading) < at(Lang::En.t(Msg::AppDraftAnother)), "{width}: {:#?}", window.read);
    }
}

#[test]
fn the_act_of_a_drafted_plan_is_made_once_for_each_draft() {
    let f = drafted("plan-act-once", 3, 0, Lang::En);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let made = || crate::core::act::MADE.with(|made| made.get());
    let before = made();
    for _ in 0..5 {
        window.frame(Vec::new());
    }
    assert_eq!(made(), before, "acts made while the plan was drawn");
    // The words follow the language, from the act already made.
    *f.core.lang.lock().unwrap() = Lang::PtBr;
    window.draw();
    assert_eq!(made(), before, "acts made for another language");
    let moves = Lang::PtBr.t(Msg::AppPlanShortMove);
    assert!(window.painted.iter().any(|p| p.text == moves), "{moves}: {:#?}", window.painted);
    let plan = Plan::new(f.long_plan(2).items, 0);
    let made_before = made();
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan, not_included: vec![] })));
    for _ in 0..5 {
        window.frame(Vec::new());
    }
    assert_eq!(made(), made_before + 1, "one act for a new draft");
}

/// `counts` items of each rule and reason, left out of a draft that the Plan screen shows.
fn left_out_of(name: &str, counts: &[(usize, Option<&str>, WhyNot)], lang: Lang) -> Fixture {
    let f = drafted(name, 2, 0, lang);
    let not_included = counts
        .iter()
        .enumerate()
        .flat_map(|(g, (n, rule, why))| (0..*n).map(move |i| NotIncluded { path: out_path(g, i), rule_id: rule.map(Into::into), why_not: vec![why.clone()] }))
        .collect();
    let draft = Draft { plan: Plan::new(f.long_plan(2).items, 0), not_included };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
    f
}

fn out_path(group: usize, i: usize) -> String {
    format!(r"C:\Users\demo\out-{group}-{i:03}")
}

/// 428 items of three rules, the smallest given first.
fn three_rules() -> [(usize, Option<&'static str>, WhyNot); 3] {
    [
        (78, Some("playwright-browsers"), WhyNot::NothingToFree),
        (200, Some("temp-old"), WhyNot::NothingToFree),
        (150, Some("vscode-obsolete-extension"), WhyNot::NotFullyReadable),
    ]
}

/// The buttons of the three rows, in the order they stand, and which of `three_rules` each is.
fn three_rows(lang: Lang) -> [(String, usize, usize); 3] {
    let said: [&str; 3] = match lang {
        Lang::En => [
            "Show or hide the paths. 200 items. Old temporary items. Deleting it would free nothing",
            "Show or hide the paths. 150 items. Old VS Code extensions. Its size is incomplete: some of it could not be read",
            "Show or hide the paths. 78 items. Playwright downloads. Deleting it would free nothing",
        ],
        Lang::PtBr => [
            "Mostrar ou ocultar os caminhos. 200 itens. Itens temporários antigos. Apagar não liberaria nada",
            "Mostrar ou ocultar os caminhos. 150 itens. Extensões antigas do VS Code. O tamanho está incompleto: parte dele não pôde ser lida",
            "Mostrar ou ocultar os caminhos. 78 itens. Downloads do Playwright. Apagar não liberaria nada",
        ],
    };
    let [a, b, c] = said.map(str::to_string);
    [(a, 1, 200), (b, 2, 150), (c, 0, 78)]
}

fn paths_named(window: &Window) -> usize {
    window.widgets.iter().filter(|w| w.text.starts_with(r"C:\Users\demo\out-")).count()
}

#[test]
fn what_was_left_out_is_one_closed_row_for_each_rule_and_reason() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = left_out_of(&format!("left-rows-{width}-{}", lang.tag()), &three_rules(), lang);
            let mut window = Window::new(&f, width, height);
            window.draw();
            window.open_details(lang);
            let mut rows: Vec<_> = window.widgets.iter().filter(|w| w.text.starts_with(lang.t(Msg::AppLeftOutShow))).cloned().collect();
            rows.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
            let names: Vec<&str> = rows.iter().map(|w| w.text.as_str()).collect();
            let expected = three_rows(lang);
            assert_eq!(names, expected.iter().map(|(said, ..)| said.as_str()).collect::<Vec<_>>(), "{width}");
            assert!(rows.iter().all(|w| w.role == Role::Button && w.expanded == Some(false)), "{rows:?}");
            assert_eq!(expected.iter().map(|(.., n)| n).sum::<usize>(), 428);
            assert_eq!(paths_named(&window), 0, "closed by default");
            read_through(&mut window);
            nothing_is_cut_at_a_side(&window, &format!("{width} {lang:?}"));
        }
    }
}

#[test]
fn every_path_of_a_row_is_reached_by_click_and_by_keyboard() {
    for (width, height) in SIZES {
        let f = left_out_of(&format!("left-reach-{width}"), &three_rules(), Lang::En);
        let mut window = Window::new(&f, width, height);
        window.draw();
        window.open_details(Lang::En);
        for (said, group, n) in three_rows(Lang::En) {
            for key in [None, Some(Key::Enter), Some(Key::Space)] {
                let turn = |window: &mut Window| {
                    window.key(Key::Home);
                    match key {
                        None => {
                            window.key(Key::End);
                            // The row may stand above the end, where the one before it is open.
                            for _ in 0..40 {
                                if window.find(&said).is_some_and(|w| w.rect.top() >= 60.0 && w.rect.bottom() <= height - 20.0) {
                                    break;
                                }
                                window.key(Key::PageUp);
                            }
                            window.click(&said);
                        }
                        Some(key) => {
                            window.tab_to_named(&said);
                            window.key(key);
                        }
                    }
                    window.draw();
                };
                turn(&mut window);
                assert_eq!(window.widget(&said).expanded, Some(true), "{width} {key:?} {said}");
                // Each has its name, in sight or not.
                assert_eq!(paths_named(&window), n, "{width} {key:?}");
                let read = read_through(&mut window);
                for i in 0..n {
                    assert!(read.contains(&out_path(group, i)), "{width} {key:?}: {} is not reached", out_path(group, i));
                }
                turn(&mut window);
                assert_eq!(window.widget(&said).expanded, Some(false), "{width} {key:?} {said}");
                assert_eq!(paths_named(&window), 0);
            }
        }
    }
}

#[test]
fn one_item_of_its_kind_shows_its_path_and_reason_at_once() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = left_out_of(&format!("left-one-{}", lang.tag()), &[(1, Some("temp-old"), WhyNot::NothingToFree)], lang);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        window.open_details(lang);
        assert!(window.find(&out_path(0, 0)).is_some(), "{:#?}", window.widgets);
        assert!(window.find(&WhyNot::NothingToFree.text(lang)).is_some(), "{:#?}", window.widgets);
        assert!(!window.shows(lang.t(Msg::AppLeftOutShow)), "{:#?}", window.widgets);
    }
}

#[test]
fn with_no_rule_the_reason_leads_the_row() {
    let cases = [
        (Lang::En, "Show or hide the paths. 3 items. No rule knows this path"),
        (Lang::PtBr, "Mostrar ou ocultar os caminhos. 3 itens. Nenhuma regra conhece este caminho"),
    ];
    for (lang, said) in cases {
        // A rule this version does not have has no words either.
        let counts = [(2, None, WhyNot::NoRule), (1, Some("demo-local-rule"), WhyNot::NoRule)];
        let f = left_out_of(&format!("left-no-rule-{}", lang.tag()), &counts, lang);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        window.open_details(lang);
        window.key(Key::End);
        assert!(window.find(said).is_some(), "{:#?}", window.widgets);
        let lead = said.rsplit(". ").next().unwrap();
        assert!(window.painted.iter().any(|p| p.text == lead), "{lead}: {:#?}", window.painted);
    }
}

#[test]
fn the_left_out_groups_are_made_once_and_only_paths_in_sight_are_laid_out() {
    let f = left_out_of("left-once", &three_rules(), Lang::En);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.open_details(Lang::En);
    window.open_group(Lang::En);
    let made = || crate::ui::left_out::BUILDS.with(|b| b.get());
    let laid = || crate::ui::left_out::LAID.with(|l| l.get());
    let (built, before) = (made(), laid());
    assert!(built > 0);
    window.frame(Vec::new());
    assert_eq!(made(), built, "groups made on a later frame");
    // Of the 200 that are open.
    assert!(laid() - before < 80, "{} paths laid out in one frame", laid() - before);
    assert_eq!(paths_named(&window), 200);
    // Another language makes them again, once, and what was open stays open.
    *f.core.lang.lock().unwrap() = Lang::PtBr;
    window.draw();
    window.frame(Vec::new());
    assert_eq!(made(), built + 1);
    assert_eq!(window.widget(&three_rows(Lang::PtBr)[0].0).expanded, Some(true));
}

/// The focus ring stands outside a group's row: its first path leaves it room.
#[test]
fn the_ring_of_an_open_group_does_not_meet_its_first_path() {
    let mut wrong = Vec::new();
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        let f = left_out_of(&format!("left-ring-{width}"), &three_rules(), Lang::En);
        let mut window = Window::new(&f, width, height);
        window.draw();
        window.open_details(Lang::En);
        let (said, group, _) = three_rows(Lang::En)[0].clone();
        let id = window.tab_to_named(&said);
        window.key(Key::Enter);
        window.draw();
        let head = window.rect_of(id);
        let focus = Palette::dark().focus;
        let ring = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.stroke.color == focus => Some(r.rect),
            _ => None,
        });
        let ring = ring.unwrap_or_else(|| panic!("{width}: no ring round {head:?}"));
        let first = window.widget(&out_path(group, 0)).rect;
        assert!(first.top() >= head.bottom() - 0.5, "{width}: the first path is under the row: {first:?} {head:?}");
        if ring.intersects(first) {
            wrong.push(format!("{width}: ring {ring:?} meets the first path {first:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn one_rule_with_two_reasons_makes_two_rows_each_with_its_own_reason_and_count() {
    let counts = [(3, Some("temp-old"), WhyNot::NothingToFree), (2, Some("temp-old"), WhyNot::NotFullyReadable)];
    let f = left_out_of("left-two-reasons", &counts, Lang::En);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.open_details(Lang::En);
    let mut rows: Vec<_> = window.widgets.iter().filter(|w| w.text.starts_with(Lang::En.t(Msg::AppLeftOutShow))).cloned().collect();
    rows.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    let names: Vec<&str> = rows.iter().map(|w| w.text.as_str()).collect();
    let expected = [
        "Show or hide the paths. 3 items. Old temporary items. Deleting it would free nothing",
        "Show or hide the paths. 2 items. Old temporary items. Its size is incomplete: some of it could not be read",
    ];
    assert_eq!(names, expected);
}

/// A path and the path a reason names are the disk's own words: shown, never obeyed, whether
/// their item is alone or in a group.
#[test]
fn hostile_paths_of_what_was_left_out_are_never_shown_raw() {
    for (n, tags) in [(1, ["one", "one-to"]), (3, ["many", "many-to"])] {
        let f = drafted(&format!("left-hostile-{n}"), 2, 0, Lang::En);
        let [tag, to] = tags;
        let why = WhyNot::ResolvesOutsideAllowedRoots { final_path: format!(r"D:\{}", hostile(to)) };
        let item = NotIncluded { path: format!(r"C:\Users\demo\{}", hostile(tag)), rule_id: Some("temp-old".into()), why_not: vec![why] };
        let draft = Draft { plan: Plan::new(f.long_plan(2).items, 0), not_included: vec![item; n] };
        f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        window.open_details(Lang::En);
        if n > 1 {
            window.open_group(Lang::En);
        }
        window.key(Key::End);
        shows_and_never_obeys(&window, &tags);
        let raw: Vec<&String> = window.runs.iter().chain(&window.read).filter(|t| t.contains('\u{202e}')).collect();
        assert!(raw.is_empty(), "{n}: {raw:?}");
    }
}

/// The groups keep nothing of a draft that another one replaced, "Details" opened again or not.
#[test]
fn the_draft_before_is_let_go_once_another_one_is_drawn() {
    let f = left_out_of("left-let-go", &three_rules(), Lang::En);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.open_details(Lang::En);
    let old = match &f.core.shared.lock().unwrap().plan.draft {
        Some(Ok(draft)) => Arc::downgrade(draft),
        _ => panic!("no draft"),
    };
    assert!(old.upgrade().is_some());
    let draft = Draft { plan: Plan::new(f.long_plan(2).items, 0), not_included: vec![] };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
    window.draw();
    assert_eq!(old.strong_count(), 0, "the draft before is still held");
}

/// A screen reader resting on a path keeps its place while the list scrolls, and the text is
/// still one to select, not to press.
#[test]
fn a_path_has_one_id_in_sight_and_out_of_it() {
    let f = left_out_of("left-one-id", &three_rules(), Lang::En);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.open_details(Lang::En);
    window.open_group(Lang::En);
    let (first, last) = (out_path(1, 0), out_path(1, 199));
    let of = |window: &Window, path: &str| {
        let at = window.widgets.iter().position(|w| w.text == path).unwrap_or_else(|| panic!("no {path}"));
        (window.ids[at], window.widgets[at].clone())
    };
    let in_sight = |window: &Window, path: &str| window.painted.iter().any(|p| p.text == path && p.clip.contains_rect(p.ink));
    window.key(Key::End);
    assert!(in_sight(&window, &last) && !in_sight(&window, &first), "the premise");
    let (id_last, _) = of(&window, &last);
    let (id_first, away) = of(&window, &first);
    // Up to the first of them.
    for _ in 0..80 {
        if in_sight(&window, &first) {
            break;
        }
        window.key(Key::PageUp);
    }
    assert!(in_sight(&window, &first) && !in_sight(&window, &last), "the premise");
    let (id_seen, seen) = of(&window, &first);
    assert_eq!(id_seen, id_first, "another id in sight");
    assert_eq!(of(&window, &last).0, id_last, "another id out of sight");
    for widget in [&away, &seen] {
        assert!(widget.role == Role::Label && !widget.presses, "{widget:?}");
    }
    for _ in 0..40 {
        window.key(Key::Tab);
        assert!(window.focused().is_none_or(|id| id != id_first && id != id_last), "a path took the focus");
    }
    // Still text to select: dragged across, it is copied.
    for _ in 0..80 {
        if in_sight(&window, &first) {
            break;
        }
        window.key(Key::PageUp);
    }
    let ink = window.painted.iter().find(|p| p.text == first).expect("in sight").ink;
    window.frame(vec![egui::Event::PointerMoved(ink.left_center())]);
    window.pointer(ink.left_center(), true);
    window.frame(vec![egui::Event::PointerMoved(ink.right_center() + egui::vec2(4.0, 0.0))]);
    window.pointer(ink.right_center() + egui::vec2(4.0, 0.0), false);
    window.frame(vec![egui::Event::Copy]);
    assert_eq!(window.copied, [first]);
}

/// Another draft has its own groups, none of them open: nothing of the one before is listed.
#[test]
fn another_draft_starts_its_groups_anew() {
    let f = left_out_of("left-anew", &three_rules(), Lang::En);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.open_details(Lang::En);
    window.open_group(Lang::En);
    let counts = [(2, Some("temp-old"), WhyNot::NotFullyReadable)];
    let not_included =
        counts.iter().flat_map(|(n, rule, why)| (0..*n).map(move |i| NotIncluded { path: out_path(7, i), rule_id: rule.map(Into::into), why_not: vec![why.clone()] })).collect();
    let draft = Draft { plan: Plan::new(f.long_plan(2).items, 0), not_included };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
    window.draw();
    window.open_details(Lang::En);
    let rows: Vec<_> = window.widgets.iter().filter(|w| w.text.starts_with(Lang::En.t(Msg::AppLeftOutShow))).collect();
    let names: Vec<(&str, Option<bool>)> = rows.iter().map(|w| (w.text.as_str(), w.expanded)).collect();
    let said = "Show or hide the paths. 2 items. Old temporary items. Its size is incomplete: some of it could not be read";
    assert_eq!(names, [(said, Some(false))]);
    assert_eq!(paths_named(&window), 0);
}
