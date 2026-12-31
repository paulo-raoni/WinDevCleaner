//! The request in a small window: what the first view says, what stays reachable, what is cut.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Key};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::Plan;
use wdc_core::presence::PresenceError;

use wdc_testkit::guard_assert;

use crate::ui::item_words;
use crate::testing::{Agent, Fixture, Window};

const SIZES: [(f32, f32); 3] = [(640.0, 400.0), (480.0, 300.0), (320.0, 200.0)];
const STATES: [&str; 8] = ["move", "delete", "one", "unknown", "nothing", "hello", "error", "click"];

/// A request in one of the states the small window has to say.
fn request(name: &str, state: &str, lang: Lang) -> (Fixture, Agent) {
    let f = Fixture::new(&format!("small-{name}"));
    *f.core.lang.lock().unwrap() = lang;
    f.hello(state != "click");
    let items = match state {
        "one" => 1,
        "unknown" | "nothing" => 3,
        // As many rules as items: a row each, so that the list scrolls.
        _ => 17,
    };
    let plan = match items {
        17 => f.mixed_plan(items),
        _ => f.long_plan(items),
    };
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, state == "delete");
    f.open_id();
    {
        let mut s = f.core.shared.lock().unwrap();
        let card = s.approval.approval.as_mut().unwrap();
        let unknown = match state {
            "unknown" => 1,
            "nothing" => 3,
            _ => 0,
        };
        if unknown > 0 {
            let mut items = card.plan.items.clone();
            for i in items.iter_mut().take(unknown) {
                i.rule_id = "demo-unknown-rule".into();
            }
            card.ask(Arc::new(Plan::new(items, 0)), card.purge_now);
        }
        card.busy = state == "hello";
        card.error = (state == "error").then_some(PresenceError::Canceled);
    }
    (f, agent)
}

fn end(f: Fixture, mut agent: Agent) {
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

/// The names of the answers that approve and that reject.
fn answers(state: &str, lang: Lang) -> [&'static str; 2] {
    let yes = match state {
        "delete" => Msg::AppDeleteHello,
        "click" => Msg::AppApproveClick,
        _ => Msg::AppApproveHello,
    };
    [lang.t(yes), lang.t(Msg::AppReject)]
}

fn painted<'a>(window: &'a Window, text: &str) -> Option<&'a crate::testing::Painted> {
    window.painted.iter().find(|p| p.text == text)
}

/// No line of any text is drawn partly: each is inside its clip or outside it.
fn no_line_is_half_drawn(window: &Window, said: &str) {
    fn texts<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::epaint::TextShape>) {
        match shape {
            egui::Shape::Text(t) => out.push(t),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    for clipped in &window.shapes {
        let mut found = Vec::new();
        texts(&clipped.shape, &mut found);
        let clip = clipped.clip_rect;
        for t in found {
            for row in &t.galley.rows {
                let (top, bottom) = (t.pos.y + row.rect().top(), t.pos.y + row.rect().bottom());
                for edge in [clip.top(), clip.bottom()] {
                    let crosses = top < edge - 0.5 && bottom > edge + 0.5;
                    assert!(!crosses, "{said}: {:?} from {top} to {bottom} in {clip:?}", t.galley.job.text);
                }
            }
        }
    }
}

#[test]
fn a_small_window_says_each_thing_once_and_whole_in_every_state() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            for state in STATES {
                let said = format!("{width} {} {state}", lang.tag());
                let (f, agent) = request(&format!("states-{width}-{}-{state}", lang.tag()), state, lang);
                let mut window = Window::new(&f, width, height);
                window.draw();
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
                let list = window.app.request_visible();
                let tiny = height < 300.0;

                let [yes, no] = answers(state, lang).map(|name| window.widget(name).rect);
                assert!(screen.contains_rect(yes) && screen.contains_rect(no), "{said}: {yes:?} {no:?}");
                assert!((yes.width() - no.width()).abs() < 0.5 && (yes.height() - no.height()).abs() < 0.5, "{said}");
                assert!((yes.top() - no.top()).abs() < 0.5, "{said}");
                for button in [yes, no] {
                    // Drawn: what the list cuts away may lie where the bar is.
                    let label = window.painted.iter().find(|p| p.clip.intersects(p.ink) && button.contains(p.ink.center()) && p.text.chars().count() > 2);
                    let label = label.unwrap_or_else(|| panic!("{said}: no words in {button:?}"));
                    assert!(label.ink.height() < 20.0 && !label.elided && button.contains_rect(label.ink), "{said}: {label:?}");
                }

                // The line under the title, whole, above the list: in few words in the smallest
                // window. Where nothing can be done, how many stay.
                let first = match (state, tiny) {
                    ("delete", _) => lang.t(Msg::AppUndoNone).to_string(),
                    ("nothing", true) => lang.t(Msg::AppUndoNothing).to_string(),
                    ("nothing", false) => lang.fmt(Msg::AppPlanStay, &[("n", "3")]),
                    (_, true) => lang.t(Msg::AppRowRestorable).to_string(),
                    (_, false) => lang.t(Msg::AppLineMove).to_string(),
                };
                let row = painted(&window, &first).unwrap_or_else(|| panic!("{said}: {first}: {:#?}", window.painted));
                assert!(!row.elided && screen.contains_rect(row.ink) && row.clip.expand(1.0).contains_rect(row.ink), "{said}: {row:?}");
                assert!(row.ink.bottom() <= list.top() + 0.5, "{said}: {row:?} {list:?}");

                // The sign: one line.
                if state != "nothing" && f.card().unwrap().seen.unseen() > 0 {
                    let then = match state {
                        "delete" => [Msg::AppSignThenDelete, Msg::AppSignThenDeleteTiny],
                        // The smallest window without Windows Hello says that the click approves.
                        "click" => [Msg::AppSignThenMove, Msg::AppSignThenClick],
                        _ => [Msg::AppSignThenMove, Msg::AppSignThenMoveTiny],
                    }[usize::from(tiny)];
                    // With an item that stays, the sign says it counts the plan's items, and may
                    // end shorter to stay on one line.
                    let shorter = Msg::AppSignShortMove;
                    let sign = window.painted.iter().find(|p| p.text.ends_with(lang.t(then)) || (state == "unknown" && p.text.ends_with(lang.t(shorter))));
                    let sign = sign.unwrap_or_else(|| panic!("{said}: no sign: {:#?}", window.painted));
                    assert!(sign.ink.height() < 20.0 && !sign.elided && screen.contains_rect(sign.ink), "{said}: {sign:?}");
                }

                // No sentence twice among what does not scroll.
                let mut sentences: Vec<String> = window
                    .painted
                    .iter()
                    .filter(|p| p.clip.intersects(p.ink) && !list.contains(p.ink.center()))
                    .flat_map(|p| p.text.split(". "))
                    .map(|s| s.trim_end_matches('.').to_string())
                    .filter(|s| s.chars().count() > 12)
                    .collect();
                let all = sentences.len();
                sentences.sort();
                sentences.dedup();
                assert_eq!(all, sentences.len(), "{said}: {:#?}", window.painted);

                if state != "error" || height == 200.0 {
                    let least = match height as u32 {
                        400 => 80.0,
                        200 => 60.0,
                        _ => 0.0,
                    };
                    assert!(list.height() >= least, "{said}: {}", list.height());
                }
                if state == "click" {
                    let click = |p: &&crate::testing::Painted| match tiny {
                        true => p.text.ends_with(lang.t(Msg::AppSignThenClick)),
                        false => p.text == lang.t(Msg::AppNoHelloClick),
                    };
                    let line = window.painted.iter().find(click);
                    let line = line.unwrap_or_else(|| panic!("{said}: {:#?}", window.painted));
                    assert!(line.clip.expand(1.0).contains_rect(line.ink), "{said}: {line:?}");
                }
                no_line_is_half_drawn(&window, &said);
                end(f, agent);
            }
        }
    }
}

/// Every text that was whole on screen at some step down the list.
fn read(window: &mut Window, said: &str) -> Vec<String> {
    let mut read: Vec<String> = Vec::new();
    let mut still = 0;
    for _ in 0..600 {
        no_line_is_half_drawn(window, said);
        let whole = window.painted.iter().filter(|p| p.ink.is_positive() && p.clip.expand(1.0).contains_rect(p.ink));
        let new: Vec<String> = whole.map(|p| p.text.clone()).filter(|t| !read.contains(t)).collect();
        still = if new.is_empty() { still + 1 } else { 0 };
        read.extend(new);
        if still > 8 {
            break;
        }
        window.key(Key::ArrowDown);
    }
    read
}

#[test]
fn what_left_the_first_view_is_found_by_scrolling_a_small_window() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            for state in ["move", "click"] {
                let said = format!("{width} {} {state}", lang.tag());
                let f = Fixture::new(&format!("small-details-{width}-{}-{state}", lang.tag()));
                *f.core.lang.lock().unwrap() = lang;
                f.hello(state != "click");
                let plan = f.long_plan(2);
                let mut agent = Agent::connect(&f);
                agent.apply(&plan, false);
                f.open_id();
                let mut window = Window::new(&f, width, height);
                window.draw();
                window.open_details(lang);
                window.key(Key::Home);
                let read = read(&mut window, &said);
                let size = wdc_core::fmt::bytes(lang, 2_000_000);
                let act = f.card().unwrap().act.text(lang);
                let rules = wdc_core::rules::RuleSet::built_in().rules;
                let cost = rules.iter().find(|r| r.id == "vscode-caches").expect("the rule").cost(lang);
                let paragraph = |label: Msg, text: &str| format!("{}: {text}", lang.t(label));
                let last = if state == "click" {
                    lang.fmt(Msg::AppDetailsPlan, &[("hash", plan.short_hash())])
                } else {
                    lang.fmt(Msg::AppHelloWillShow, &[("act", &act)])
                };
                for wanted in [
                    paragraph(Msg::AppCardLeaves, &format!("{}.", lang.fmt(Msg::AppCountCaches, &[("n", "2")]))),
                    paragraph(Msg::AppCardSpace, &lang.fmt(Msg::AppFreedLater, &[("size", &size)])),
                    paragraph(Msg::AppCardHappens, cost),
                    paragraph(Msg::AppCardUndo, lang.t(Msg::AppUndoMoveDetail)),
                    format!("{} {}", lang.t(Msg::AppDetailsSevenDays), lang.t(Msg::AppDetailsEarly)),
                    last,
                ] {
                    let wanted = wanted.replace('`', "");
                    assert!(read.contains(&wanted), "{said}: {wanted:?} not in {read:#?}");
                }
                end(f, agent);
            }
        }
    }
}

/// A turn of the wheel over the list.
fn wheel(window: &mut Window, at: egui::Pos2) {
    window.frame(vec![
        egui::Event::PointerMoved(at),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -30.0),
            modifiers: Default::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        },
    ]);
    window.draw();
}

#[test]
fn the_smallest_window_is_seen_to_the_end_by_wheel_page_and_bar_and_not_by_a_jump() {
    for how in ["wheel", "page", "bar", "end"] {
        let f = Fixture::new(&format!("small-seen-{how}"));
        f.hello(true);
        let plan = f.mixed_plan(6);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, true);
        f.open_id();
        let mut window = Window::new(&f, 320.0, 200.0);
        window.draw();
        let unseen = || f.card().expect("a request").seen.unseen();
        let list = window.app.request_visible();
        match how {
            "wheel" => (0..400).for_each(|_| wheel(&mut window, list.center())),
            "page" => (0..200).for_each(|_| window.key(Key::PageDown)),
            "end" => window.key(Key::End),
            _ => {
                // The bar's handle, at the top of its track, dragged down a little each frame.
                let x = list.right() + crate::ui::gutter() - 3.0;
                let from = egui::pos2(x, list.top() + 3.0);
                window.frame(vec![egui::Event::PointerMoved(from)]);
                window.pointer(from, true);
                for step in 0..=1200 {
                    window.frame(vec![egui::Event::PointerMoved(from + egui::vec2(0.0, step as f32 * 0.1))]);
                }
                window.pointer(from + egui::vec2(0.0, 120.0), false);
                window.draw();
            }
        }
        f.core.fake.advance(Duration::from_millis(500));
        window.draw();
        let delete = window.widget(Lang::En.t(Msg::AppDeleteHello));
        if how == "end" {
            assert!(unseen() > 0 && delete.disabled, "{how}: {}", unseen());
        } else {
            assert_eq!(unseen(), 0, "{how}");
            assert!(!delete.disabled, "{how}");
        }
        end(f, agent);
    }
}

#[test]
fn no_line_of_the_list_is_half_drawn_wherever_it_is_scrolled_to() {
    for (width, height) in SIZES {
        let (f, agent) = request(&format!("lines-{width}"), "move", Lang::PtBr);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let at = window.app.request_visible().center();
        for turn in 0..25 {
            no_line_is_half_drawn(&window, &format!("{width} after {turn}"));
            wheel(&mut window, at);
        }
        end(f, agent);
    }
}

#[test]
fn that_it_cannot_be_undone_stays_on_screen_with_notices_and_an_error() {
    use crate::core::notice::{Asked, Who, Why};
    for (width, height) in SIZES {
        let (f, agent) = request(&format!("undo-kept-{width}"), "delete", Lang::PtBr);
        {
            let mut s = f.core.shared.lock().unwrap();
            for n in 0..3 {
                s.notice.push(Who::You, Asked::Plan(format!("d3m{n}")), Why::Expired);
            }
            s.approval.approval.as_mut().unwrap().error = Some(PresenceError::Canceled);
        }
        let mut window = Window::new(&f, width, height);
        window.draw();
        let undo = Lang::PtBr.t(Msg::AppUndoNone).to_string();
        let title = Lang::PtBr.fmt(Msg::AppHeadDelete, &[("size", &wdc_core::fmt::bytes(Lang::PtBr, 17_000_000))]);
        let head = painted(&window, &title).unwrap_or_else(|| panic!("{width}: {title}: {:#?}", window.painted));
        assert!(!head.elided && head.clip.expand(1.0).contains_rect(head.ink), "{width}: {head:?}");
        assert!(head.ink.bottom() <= window.app.request_visible().top() + 0.5, "{width}: {head:?}");
        let row = painted(&window, &undo).unwrap_or_else(|| panic!("{width}: {:#?}", window.painted));
        assert!(!row.elided && row.clip.expand(1.0).contains_rect(row.ink), "{width}: {row:?}");
        assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, window.size).contains_rect(row.ink), "{width}: {row:?}");
        assert!(row.ink.bottom() <= window.app.request_visible().top() + 0.5, "{width}: {row:?}");
        end(f, agent);
    }
}

/// The character ranges of each text that some frame drew whole, inside its clip and the list.
#[derive(Default)]
struct Drawn(std::collections::HashMap<String, std::collections::HashSet<usize>>);

impl Drawn {
    fn collect(&mut self, window: &Window) {
        fn texts<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::epaint::TextShape>) {
            match shape {
                egui::Shape::Text(t) => out.push(t),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let list = window.app.request_visible();
        for clipped in &window.shapes {
            let mut found = Vec::new();
            texts(&clipped.shape, &mut found);
            let shown = clipped.clip_rect.intersect(list);
            for t in found {
                let mut at = 0;
                for row in &t.galley.rows {
                    let (top, bottom) = (t.pos.y + row.rect().top(), t.pos.y + row.rect().bottom());
                    let chars = row.char_count_including_newline().0;
                    if top >= shown.top() - 0.5 && bottom <= shown.bottom() + 0.5 {
                        self.0.entry(t.galley.job.text.clone()).or_default().extend(at..at + chars);
                    }
                    at += chars;
                }
            }
        }
    }

    /// The first character of `text` that no frame drew, spaces aside.
    fn missing(&self, text: &str) -> Option<String> {
        let drawn = self.0.get(text);
        let at = text.chars().enumerate().find(|(n, c)| !c.is_whitespace() && !drawn.is_some_and(|d| d.contains(n)))?.0;
        Some(text.chars().skip(at).take(40).collect())
    }
}

#[derive(Clone, Copy)]
enum Step {
    /// A turn of the wheel by so many points under the height of the list, at once.
    Wheel(f32),
    PageDown,
    PageUp,
    /// The window's height changes by so many points.
    Resize(f32),
}

/// One step, collecting what every frame of it drew.
fn step(window: &mut Window, step: Step, drawn: &mut Drawn) {
    let mut frame = |window: &mut Window, events| {
        window.frame(events);
        drawn.collect(window);
    };
    match step {
        Step::Wheel(under) => {
            let list = window.app.request_visible();
            let turn = |phase, y| egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, y),
                modifiers: Default::default(),
                phase,
                source: egui::MouseWheelSource::Wheel,
            };
            // Under a finger egui does not smooth it: the list moves all of it in one frame.
            frame(window, vec![egui::Event::PointerMoved(list.center()), turn(egui::TouchPhase::Start, 0.0)]);
            frame(window, vec![turn(egui::TouchPhase::Move, -(list.height() - under))]);
            frame(window, vec![turn(egui::TouchPhase::End, 0.0)]);
        }
        Step::PageDown | Step::PageUp => {
            let key = if matches!(step, Step::PageDown) { Key::PageDown } else { Key::PageUp };
            for pressed in [true, false] {
                frame(window, vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }]);
            }
        }
        Step::Resize(by) => window.size.y += by,
    }
    for _ in 0..3 {
        frame(window, Vec::new());
    }
}

#[test]
fn what_counts_as_seen_is_what_was_drawn() {
    use Step::{PageDown, PageUp, Resize, Wheel};
    // A rule of each kind, no two with the same words.
    const RULES: [&str; 5] = ["vscode-caches", "pip-cache", "temp-old", "playwright-browsers", "demo-unknown-rule"];
    let steps = [Wheel(2.0), Wheel(2.0), Wheel(5.0), PageDown, Resize(-13.0), PageDown, Wheel(1.0), PageUp, PageDown, Resize(13.0), Wheel(9.0)];
    // What was counted as seen and never drawn, over all the sizes.
    let mut undrawn = Vec::new();
    for (width, height) in [(366.0, 229.0), (480.0, 300.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("small-drawn-{width}"));
        f.hello(true);
        let plan = f.long_plan(RULES.len());
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, true);
        f.open_id();
        let items = {
            let mut s = f.core.shared.lock().unwrap();
            let card = s.approval.approval.as_mut().unwrap();
            let mut items = card.plan.items.clone();
            for (n, (item, rule)) in items.iter_mut().zip(RULES).enumerate() {
                item.rule_id = rule.into();
                // Three lines and more of the list's own width.
                item.path = format!(r"C:\Users\demo\AppData\Local\{}\demo-{n}", "a-long-folder-name-to-wrap\\".repeat(4).trim_end_matches('\\'));
            }
            card.ask(Arc::new(Plan::new(items.clone(), 0)), true);
            items
        };
        let mut drawn = Drawn::default();
        let mut window = Window::new(&f, width, height);
        window.draw();
        // Every row of a known rule is opened, in a window high enough and without the focus,
        // so that nothing of it counts yet: then all of each row is what has to be drawn.
        window.focused = false;
        window.size.y = 2400.0;
        window.draw();
        let closed: Vec<String> = window.widgets.iter().filter(|w| w.expanded == Some(false)).map(|w| w.text.clone()).collect();
        // The four known rows, and "Details".
        assert_eq!(closed.len(), RULES.len(), "{:#?}", window.widgets);
        for name in closed.iter().filter(|name| *name != Lang::En.t(Msg::AppDetails)) {
            window.click(name);
            window.draw();
        }
        window.size.y = height;
        window.draw();
        window.focused = true;
        window.draw();
        drawn.collect(&window);
        let unseen = || usize::from(!f.card().expect("a request").seen.all());
        for &next in steps.iter().cycle().take(600) {
            if unseen() == 0 {
                break;
            }
            step(&mut window, next, &mut drawn);
        }
        // The list from its top again, for what a step skipped.
        for &next in steps.iter().cycle().take(300).skip(3) {
            if unseen() == 0 {
                break;
            }
            window.key(Key::Home);
            drawn.collect(&window);
            (0..40).for_each(|_| step(&mut window, next, &mut drawn));
        }
        assert_eq!(unseen(), 0, "{width}: {:?}", items.iter().map(|i| drawn.missing(&i.path)).collect::<Vec<_>>());
        let rules = wdc_core::rules::RuleSet::built_in().rules;
        for (n, item) in items.iter().enumerate() {
            let (name, line) = item_words(Lang::En, &item.rule_id)
                .unwrap_or_else(|| (Lang::En.t(Msg::ItemNameUnknown).into(), Lang::En.t(Msg::ItemLineUnknown).into()));
            // In these windows the end of a path that tells an item apart is a line of its own.
            let said = |msg: Msg, text: &str| Lang::En.fmt(msg, &[("text", text)]).replace('`', "");
            let reasons = match rules.iter().find(|r| r.id == item.rule_id) {
                Some(r) => vec![
                    said(Msg::ExplainEvidence, r.evidence(Lang::En)),
                    said(Msg::ExplainCost, r.cost(Lang::En)),
                    format!("{}  \u{b7}  {}", r.title(Lang::En), r.class.text(Lang::En)),
                ],
                None => vec![Lang::En.fmt(Msg::AppRuleUnknown, &[("rule", &item.rule_id)])],
            };
            undrawn.extend(reasons.iter().filter_map(|text| drawn.missing(text).map(|at| (width, text.clone(), at))));
            let name = match item.rule_id.as_str() {
                "temp-old" | "playwright-browsers" => vec![format!("{name}:"), format!("demo-{n}")],
                _ => vec![name],
            };
            for text in name.iter().chain([&line, &item.path]) {
                undrawn.extend(drawn.missing(text).map(|at| (width, text.clone(), at)));
            }
        }
        end(f, agent);
    }
    guard_assert!("approval-drawn", undrawn.is_empty(), "seen but never drawn: {undrawn:?}");
}

/// Every built-in rule that acts, in one deletion: Approve stays off until the sentence of the
/// last row was on screen, and every row and, once opened, every reason is drawn whole.
#[test]
fn a_deletion_waits_for_the_last_row_and_shows_every_sentence_and_reason_whole() {
    let rules = wdc_core::rules::RuleSet::built_in().rules;
    let acting: Vec<_> = rules.iter().filter(|r| crate::core::act::acts_on(&r.id)).collect();
    assert!(acting.len() > 10);
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let said = format!("{width} {}", lang.tag());
            let f = Fixture::new(&format!("small-every-rule-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            f.hello(true);
            let plan = f.long_plan(acting.len());
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, true);
            f.open_id();
            {
                let mut s = f.core.shared.lock().unwrap();
                let card = s.approval.approval.as_mut().unwrap();
                let mut items = card.plan.items.clone();
                for (item, rule) in items.iter_mut().zip(&acting) {
                    item.rule_id = rule.id.clone();
                }
                card.ask(Arc::new(Plan::new(items, 0)), true);
            }
            let mut window = Window::new(&f, width, height);
            window.draw();
            f.core.fake.advance(Duration::from_millis(500));
            window.draw();
            assert_eq!(window.rows().len(), acting.len(), "{said}");
            let words: Vec<_> = acting.iter().map(|r| item_words(lang, &r.id).expect("the rule")).collect();
            let mut drawn = Drawn::default();
            let mut enabled = false;
            for _ in 0..2000 {
                drawn.collect(&window);
                if !window.widget(lang.t(Msg::AppDeleteHello)).disabled {
                    enabled = true;
                    break;
                }
                step(&mut window, Step::PageDown, &mut drawn);
            }
            assert!(enabled, "{said}: never enabled, {} unseen", f.card().unwrap().seen.unseen());
            assert_eq!(drawn.missing(&words.last().unwrap().1), None, "{said}: enabled before the last sentence");
            for (_, line) in &words {
                assert_eq!(drawn.missing(line), None, "{said}: enabled before a sentence was drawn: {line}");
            }
            // Every row opened, in a window high enough to click each, then read through.
            window.size.y = 4000.0;
            window.draw();
            for row in window.rows() {
                window.click(&row.text);
                window.draw();
            }
            window.size.y = height;
            window.draw();
            window.key(Key::Home);
            let mut drawn = Drawn::default();
            drawn.collect(&window);
            // Down to where a page no longer moves the list.
            let at = |window: &Window| window.widgets.iter().find(|w| w.text == lang.t(Msg::AppDetails)).map(|w| w.rect.top());
            for _ in 0..600 {
                let before = at(&window);
                step(&mut window, Step::PageDown, &mut drawn);
                if at(&window) == before {
                    break;
                }
            }
            for r in &acting {
                let say = |msg: Msg, text: &str| lang.fmt(msg, &[("text", text)]).replace('`', "");
                let foot = format!("{}  \u{b7}  {}", r.title(lang), r.class.text(lang));
                for text in [say(Msg::ExplainEvidence, r.evidence(lang)), say(Msg::ExplainCost, r.cost(lang)), foot] {
                    assert_eq!(drawn.missing(&text), None, "{said} {}: {text}", r.id);
                }
            }
            end(f, agent);
        }
    }
}

/// Whether the text is whole on screen: inside its clip and the window, and not shortened.
fn whole(window: &Window, p: &crate::testing::Painted) -> bool {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
    !p.elided && p.clip.expand(1.0).contains_rect(p.ink) && screen.contains_rect(p.ink)
}

#[test]
fn without_windows_hello_a_line_outside_the_list_says_that_the_click_approves() {
    use crate::core::notice::{Asked, Who, Why};
    for (width, height) in [(479.0, 299.0), (427.0, 267.0), (320.0, 200.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            for (delete, state) in [(false, "plain"), (false, "notice"), (false, "error"), (false, "not started"), (true, "plain"), (true, "error")] {
                let said = format!("{width} {} {state} {delete}", lang.tag());
                let f = Fixture::new(&format!("small-click-{width}-{}-{state}-{delete}", lang.tag()));
                *f.core.lang.lock().unwrap() = lang;
                f.hello(false);
                let plan = f.long_plan(3);
                let mut agent = Agent::connect(&f);
                agent.apply(&plan, delete);
                f.open_id();
                {
                    let mut s = f.core.shared.lock().unwrap();
                    if state == "notice" {
                        s.notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
                    }
                    let card = s.approval.approval.as_mut().unwrap();
                    card.hello = false;
                    card.error = (state == "error").then_some(PresenceError::Canceled);
                    card.not_started = (state == "not started").then(|| "the demo thread did not start".to_string());
                }
                let mut window = Window::new(&f, width, height);
                window.draw();
                f.core.fake.advance(Duration::from_millis(500));
                window.draw();
                let approve = lang.t(if delete { Msg::AppDeleteForGood } else { Msg::AppApproveClick });
                let says = [Msg::AppSignThenClick, Msg::AppNoHelloClick, Msg::AppNoHelloDelete].map(|m| lang.t(m));
                let mut enabled = 0;
                for turn in 0..30 {
                    if !window.widget(approve).disabled {
                        enabled += 1;
                        let list = window.app.request_visible();
                        let told = window.painted.iter().any(|p| says.iter().any(|s| p.text.ends_with(s)) && !list.contains(p.ink.center()) && whole(&window, p));
                        assert!(told, "{said} after {turn}: {:#?}", window.painted);
                    }
                    window.key(Key::PageDown);
                }
                assert!(enabled > 0, "{said}");
                end(f, agent);
            }
        }
    }
    // A long error scrolls among the notes; the line does not go with it.
    for (width, height) in [(480.0, 300.0), (640.0, 300.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let said = format!("{width} {} long error", lang.tag());
            let f = Fixture::new(&format!("small-click-long-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            f.hello(false);
            let plan = f.long_plan(3);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, false);
            f.open_id();
            let detail = "the demo thread did not start ".repeat(24);
            {
                let mut s = f.core.shared.lock().unwrap();
                let card = s.approval.approval.as_mut().unwrap();
                card.hello = false;
                card.not_started = Some(detail.clone());
            }
            let mut window = Window::new(&f, width, height);
            window.draw();
            f.core.fake.advance(Duration::from_millis(500));
            window.draw();
            let approve = window.widget(lang.t(Msg::AppApproveClick));
            assert!(!approve.disabled, "{said}");
            let failed = lang.fmt(Msg::AppNotStarted, &[("detail", &detail)]);
            let top = |window: &Window| painted(window, &failed).map(|p| p.ink.top());
            let before = top(&window).unwrap_or_else(|| panic!("{said}: {:#?}", window.painted));
            let at = egui::pos2(approve.rect.center().x, approve.rect.top() - 14.0);
            for turn in 0..10 {
                let line = painted(&window, lang.t(Msg::AppNoHelloClick));
                assert!(line.is_some_and(|p| whole(&window, p)), "{said} after {turn}: {:#?}", window.painted);
                window.frame(vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -7.0),
                        modifiers: Default::default(),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                    },
                ]);
                window.draw();
            }
            // The wheel was over the notes: the error moved.
            assert!(top(&window).is_none_or(|y| y < before - 1.0), "{said}: nothing scrolled");
            end(f, agent);
        }
    }
}

#[test]
fn no_line_and_no_button_of_a_notice_or_of_the_bar_is_cut() {
    use crate::core::notice::{Asked, Who, Why};
    // The last is wide and low: there a notice is one row, lower than its button.
    for (width, height) in [(640.0, 400.0), (640.0, 300.0), (480.0, 300.0), (479.0, 299.0), (320.0, 200.0), (880.0, 260.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            for count in [1, 4] {
                let said = format!("{width}x{height} {} {count}", lang.tag());
                let f = Fixture::new(&format!("small-buttons-{width}-{height}-{}-{count}", lang.tag()));
                *f.core.lang.lock().unwrap() = lang;
                f.hello(true);
                let plan = f.long_plan(2);
                let mut agent = Agent::connect(&f);
                agent.apply(&plan, false);
                f.open_id();
                {
                    let mut s = f.core.shared.lock().unwrap();
                    for n in 0..count {
                        s.notice.push(Who::You, Asked::Plan(format!("d3m{n}")), Why::Expired);
                    }
                }
                let mut window = Window::new(&f, width, height);
                window.draw();
                let buttons = [lang.t(Msg::NoticeDismiss), lang.t(Msg::AppApproveHello), lang.t(Msg::AppReject)];
                // From 480x300 the notice above the request is one line, however many there are.
                if width >= 480.0 && height >= 300.0 {
                    let list = window.app.request_visible();
                    let button = window.widget(buttons[0]).rect;
                    assert!(button.bottom() <= list.top() + 1.0, "{said}: {button:?} {list:?}");
                    let beside = window.painted.iter().filter(|p| p.ink.bottom() <= list.top() && (p.ink.center().y - button.center().y).abs() < 8.0);
                    assert!(beside.clone().count() > 1 && beside.clone().all(|p| p.ink.height() < 20.0), "{said}: {:#?}", beside.collect::<Vec<_>>());
                    if count > 1 {
                        let more = lang.fmt(Msg::NoticeMore, &[("n", &(count - 1).to_string())]);
                        assert!(window.shows(&more), "{said}: {:#?}", window.widgets);
                    }
                }
                let mut dismiss = 0;
                for turn in 0..30 {
                    let said = format!("{said} after {turn}");
                    no_line_is_half_drawn(&window, &said);
                    for button in window.widgets.iter().filter(|w| buttons.contains(&w.text.as_str())) {
                        // What is drawn of it: its words, where their clip shows any.
                        let words = window.painted.iter().filter(|p| p.text == button.text && button.rect.contains(p.ink.center()) && p.clip.intersects(p.ink));
                        for p in words {
                            assert!(p.clip.expand(1.0).contains_rect(button.rect), "{said}: {button:?} in {:?}", p.clip);
                            dismiss += usize::from(button.text == buttons[0]);
                        }
                    }
                    // Twelve points at a time, so that an edge falls all over a button.
                    let at = window.app.request_visible().center();
                    window.frame(vec![
                        egui::Event::PointerMoved(at),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -7.0),
                            modifiers: Default::default(),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Wheel,
                        },
                    ]);
                    window.draw();
                }
                assert!(dismiss > 0, "{said}: no notice was drawn");
                end(f, agent);
            }
        }
    }
}

#[test]
fn a_row_of_a_request_under_a_tooltip_does_not_count() {
    let f = Fixture::new("small-covered");
    f.hello(true);
    // A rule of each kind: four rows.
    const RULES: [&str; 4] = ["vscode-caches", "pip-cache", "temp-old", "playwright-browsers"];
    let plan = f.long_plan(RULES.len());
    let mut window = Window::new(&f, 480.0, 300.0);
    window.cover = Some(egui::Rect::from_min_max(egui::pos2(0.0, 100.0), egui::pos2(480.0, 250.0)));
    window.draw();
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, true);
    f.open_id();
    {
        let mut shared = f.core.shared.lock().unwrap();
        let card = shared.approval.approval.as_mut().unwrap();
        let mut items = card.plan.items.clone();
        items.iter_mut().zip(RULES).for_each(|(item, rule)| item.rule_id = rule.into());
        card.ask(Arc::new(Plan::new(items, 0)), true);
    }
    window.draw();
    (0..20).for_each(|_| window.key(Key::PageDown));
    let unseen = || f.card().expect("a request").seen.unseen();
    guard_assert!("approval-covered", unseen() == 4, "what a tooltip covers counted: {} unseen", unseen());
    window.cover = None;
    window.key(Key::Home);
    (0..20).for_each(|_| window.key(Key::PageDown));
    assert!(unseen() < 4, "{}", unseen());
    end(f, agent);
}

/// The text, whole, with its middle in the list.
fn listed(window: &Window, text: &str) -> bool {
    let list = window.app.request_visible();
    window.painted.iter().any(|p| p.text == text && list.contains(p.ink.center()) && whole(window, p))
}

#[test]
fn how_many_stay_is_said_and_details_holds_what_may_happen() {
    use crate::core::notice::{Asked, Who, Why};
    for (width, height) in SIZES {
        let (f, agent) = request(&format!("row-four-{width}"), "unknown", Lang::En);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let row = painted(&window, Lang::En.t(Msg::AppPlanStayOne));
        assert!(row.is_some_and(|p| whole(&window, p)), "{width}: {:#?}", window.painted);
        end(f, agent);
    }
    let (f, agent) = request("rows-spill", "error", Lang::En);
    f.core.shared.lock().unwrap().notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
    let mut window = Window::new(&f, 480.0, 300.0);
    window.draw();
    window.open_details(Lang::En);
    window.key(Key::Home);
    let read = read(&mut window, "rows spill");
    let size = wdc_core::fmt::bytes(Lang::En, 17_000_000);
    let freed = format!("{}: {}", Lang::En.t(Msg::AppCardSpace), Lang::En.fmt(Msg::AppFreedLater, &[("size", &size)]));
    let happens = format!("{}: {}", Lang::En.t(Msg::AppCardHappens), Lang::En.t(Msg::AppCostInList));
    assert!(read.contains(&freed) && read.contains(&happens), "{read:#?}");
    end(f, agent);
}

#[test]
fn the_strip_of_a_request_still_says_that_the_agent_is_paused_or_the_link_failed() {
    for (width, height) in [(640.0, 400.0), (480.0, 300.0)] {
        let (f, agent) = request(&format!("strip-{width}"), "move", Lang::En);
        let mut window = Window::new(&f, width, height);
        window.draw();
        // Written, not only in the name of the line above.
        let written = |window: &Window, text: &str| window.painted.iter().any(|p| p.text.contains(text) && p.clip.expand(1.0).contains_rect(p.ink));
        f.core.pause_agent();
        window.draw();
        assert!(written(&window, Lang::En.t(Msg::AppAgentPausedBanner)), "{width}: {:#?}", window.painted);
        f.core.resume_agent();
        f.core.shared.lock().unwrap().link_error = Some("demo link error".into());
        window.draw();
        assert!(written(&window, "demo link error"), "{width}: {:#?}", window.painted);
        end(f, agent);
    }
}

#[test]
fn an_error_the_signs_place_cuts_is_whole_in_the_smallest_windows_list() {
    for hello in [true, false] {
        for long in [true, false] {
            let f = Fixture::new(&format!("small-error-{hello}-{long}"));
            f.hello(hello);
            let plan = f.long_plan(2);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, false);
            f.open_id();
            let detail = if long { "the demo thread did not start ".repeat(5) } else { "demo".into() };
            {
                let mut s = f.core.shared.lock().unwrap();
                let card = s.approval.approval.as_mut().unwrap();
                card.hello = hello;
                card.not_started = Some(detail.clone());
            }
            let mut window = Window::new(&f, 320.0, 200.0);
            window.draw();
            let text = Lang::En.fmt(Msg::AppNotStarted, &[("detail", &detail)]);
            let drawn = window.painted.iter().filter(|p| p.text == text).count();
            if long {
                assert_eq!(drawn, 2, "{hello}: {:#?}", window.painted);
                assert!(listed(&window, &text) || read(&mut window, "error").contains(&text), "{hello}: {:#?}", window.painted);
            } else {
                assert_eq!(drawn, 1, "{hello}: once: {:#?}", window.painted);
            }
            end(f, agent);
        }
    }
}

#[test]
fn a_deletion_of_some_and_one_that_may_not_be_made_keep_their_line_sign_and_button() {
    use crate::core::act::Act;
    for (width, height) in SIZES {
        for some in [true, false] {
            let f = Fixture::new(&format!("small-some-{width}-{some}"));
            f.hello(true);
            let plan = f.mixed_plan(17);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, true);
            f.open_id();
            {
                let mut s = f.core.shared.lock().unwrap();
                let card = s.approval.approval.as_mut().unwrap();
                card.act = if some {
                    Act::DeleteSome { delete: 2, items: 17, hash: "0".into(), freed: u64::MAX }
                } else {
                    Act::Move { items: 17, bytes: 1, hash: "0".into() }
                };
                card.purge_now = true;
            }
            let mut window = Window::new(&f, width, height);
            window.draw();
            let tiny = height < 300.0;
            let line = match (some, tiny) {
                (true, _) => Msg::AppLineSomeGone,
                (false, true) => Msg::AppRowRestorable,
                (false, false) => Msg::AppLineMove,
            };
            let line = Lang::En.t(line);
            assert!(painted(&window, line).is_some_and(|p| whole(&window, p)), "{width} {some}: {:#?}", window.painted);
            let then = match some {
                true => [Msg::AppSignThenDelete, Msg::AppSignThenDeleteTiny],
                false => [Msg::AppSignThenApprove, Msg::AppSignThenApproveTiny],
            }[usize::from(tiny)];
            let sign = window.painted.iter().find(|p| p.text.ends_with(Lang::En.t(then)));
            assert!(sign.is_some_and(|p| whole(&window, p)), "{width} {some}: {:#?}", window.painted);
            let approve = Lang::En.t(if some { Msg::AppDeleteHello } else { Msg::AppApproveHello });
            assert!(window.widget(approve).disabled, "{width} {some}");
            if !some {
                // Deletion was asked and nothing may go: the rows are closed, and scrolling alone,
                // with no click, turns Approve on.
                let why = Lang::En.fmt(Msg::ExplainEvidence, &[("text", "")]);
                assert!(window.rows().iter().all(|r| r.expanded == Some(false)) && !window.shows(&why), "{width}: {:#?}", window.widgets);
                for _ in 0..600 {
                    if f.card().unwrap().seen.unseen() == 0 {
                        break;
                    }
                    window.key(Key::ArrowDown);
                }
                f.core.fake.advance(std::time::Duration::from_millis(500));
                window.draw();
                assert!(!window.widget(approve).disabled, "{width}");
                // The 7 days are said, and nothing of what reading everything would change.
                window.open_details(Lang::En);
                assert!(window.shows(Lang::En.t(Msg::AppDetailsSevenDays)), "{width}: {:#?}", window.widgets);
                assert!(!window.shows(Lang::En.t(Msg::AppDetailsEarly)), "{width}");
            }
            end(f, agent);
        }
    }
}

#[test]
fn the_details_of_a_deletion_are_found_by_scrolling_a_small_window() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let said = format!("{width} {}", lang.tag());
            let f = Fixture::new(&format!("small-delete-details-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            f.hello(true);
            let plan = f.long_plan(2);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, true);
            f.open_id();
            let mut window = Window::new(&f, width, height);
            window.draw();
            window.open_details(lang);
            window.key(Key::Home);
            let read = read(&mut window, &said);
            let size = wdc_core::fmt::bytes(lang, 2_000_000);
            let act = f.card().unwrap().act.text(lang);
            let rules = wdc_core::rules::RuleSet::built_in().rules;
            let cost = rules.iter().find(|r| r.id == "vscode-caches").expect("the rule").cost(lang);
            let paragraph = |label: Msg, text: &str| format!("{}: {text}", lang.t(label));
            for wanted in [
                paragraph(Msg::AppCardLeaves, &format!("{}.", lang.fmt(Msg::AppCountCaches, &[("n", "2")]))),
                paragraph(Msg::AppCardSpace, lang.t(Msg::AppFreedAfter)),
                paragraph(Msg::AppCardHappens, cost),
                paragraph(Msg::AppCardUndo, lang.t(Msg::AppUndoNoneDetail)),
                lang.fmt(Msg::AppHelloWillShow, &[("act", &act)]),
            ] {
                let wanted = wanted.replace('`', "");
                assert!(read.contains(&wanted), "{said} {size}: {wanted:?} not in {read:#?}");
            }
            end(f, agent);
        }
    }
}

/// Where an error leaves no room for the header over the list, the header moves into it: the list
/// starts that much higher, and what is read stays where it is.
#[test]
fn the_list_does_not_jump_when_the_header_moves_into_it_and_back() {
    let f = Fixture::new("small-rows-move");
    f.hello(true);
    let plan = f.mixed_plan(6);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    let mut window = Window::new(&f, 640.0, 330.0);
    window.draw();
    let at = window.app.request_visible().center();
    (0..4).for_each(|_| wheel(&mut window, at));
    window.draw();
    let y = |window: &Window| window.rows()[1].rect.top();
    let (top, before) = (window.app.request_visible().top(), y(&window));
    // The header is 65 points high here: the list starts that much higher with it.
    let moved = |window: &Window| top - window.app.request_visible().top();
    f.core.shared.lock().unwrap().approval.approval.as_mut().unwrap().not_started = Some("detail ".repeat(200));
    window.draw();
    assert!((moved(&window) - 65.0).abs() < 1.0, "into the list: {}", moved(&window));
    assert!((y(&window) - before).abs() < 1.0, "into the list: {before} {}", y(&window));
    f.core.shared.lock().unwrap().approval.approval.as_mut().unwrap().not_started = None;
    window.draw();
    assert!(moved(&window).abs() < 1.0, "back: {}", moved(&window));
    assert!((y(&window) - before).abs() < 1.0, "back: {before} {}", y(&window));
    end(f, agent);
}

#[test]
fn the_smallest_window_keeps_the_sign_of_what_was_not_seen_beside_an_error() {
    let mut wrong = Vec::new();
    for lang in [Lang::En, Lang::PtBr] {
        for (state, hello, then) in [
            ("error", true, Msg::AppSignThenMoveTiny),
            // Without Windows Hello the sign says that the click approves.
            ("error", false, Msg::AppSignThenClick),
            ("hello", true, Msg::AppSignThenMoveTiny),
        ] {
            let said = format!("{} {state} {hello}", lang.tag());
            let (f, agent) = request(&format!("kept-{}-{state}-{hello}", lang.tag()), state, lang);
            f.hello(hello);
            f.core.shared.lock().unwrap().approval.approval.as_mut().unwrap().hello = hello;
            let mut window = Window::new(&f, 320.0, 200.0);
            window.draw();
            assert!(f.card().unwrap().seen.unseen() > 0, "{said}");
            let sign = window.painted.iter().find(|p| p.text.ends_with(lang.t(then)));
            let whole = sign.is_some_and(|p| !p.elided && p.clip.expand(1.0).contains_rect(p.ink));
            if !whole {
                wrong.push(format!("{said}: no whole sign: {:#?}", window.painted));
                end(f, agent);
                continue;
            }
            let sign = sign.unwrap().ink;
            // One line of the note stands with it, under it and over the answers.
            let note = match state {
                "hello" => lang.t(Msg::AppHelloNow).to_string(),
                _ => wdc_core::presence::PresenceError::Canceled.text(lang),
            };
            let line = window.painted.iter().find(|p| p.text == note && !window.app.request_visible().contains(p.ink.center()));
            let line = line.unwrap_or_else(|| panic!("{said}: {note}: {:#?}", window.painted));
            let [yes, _] = answers(if hello { "move" } else { "click" }, lang).map(|name| window.widget(name).rect);
            assert!(line.ink.height() < 20.0 && line.ink.top() >= sign.bottom() - 1.0 && line.ink.bottom() <= yes.top() + 0.5, "{said}: {line:?} {sign:?}");
            assert!(window.app.request_visible().height() >= 60.0, "{said}: {}", window.app.request_visible().height());
            no_line_is_half_drawn(&window, &said);
            end(f, agent);
        }
    }
    guard_assert!("unseen-sign-kept", wrong.is_empty(), "{}", wrong.join("\n"));
}
