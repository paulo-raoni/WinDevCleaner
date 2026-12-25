//! The request in a small window: what the first view says, what stays reachable, what is cut.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Key};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::Plan;
use wdc_core::presence::PresenceError;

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
        _ => 48,
    };
    let plan = f.long_plan(items);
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
                    let label = window.painted.iter().find(|p| button.contains(p.ink.center()) && p.text.chars().count() > 2);
                    let label = label.unwrap_or_else(|| panic!("{said}: no words in {button:?}"));
                    assert!(label.ink.height() < 20.0 && !label.elided && button.contains_rect(label.ink), "{said}: {label:?}");
                }

                // Row 1, or the key line: whole, above the list.
                let undo = match state {
                    "delete" => Msg::AppRowUndoNone,
                    "nothing" => Msg::AppUndoNothing,
                    _ => Msg::AppRowRestorable,
                };
                let first = if tiny {
                    match state {
                        "delete" => lang.fmt(Msg::AppKeyDelete, &[("size", &wdc_core::fmt::bytes(48_000_000))]),
                        "nothing" => lang.t(Msg::AppUndoNothing).to_string(),
                        _ => lang.t(Msg::AppKeyMove).to_string(),
                    }
                } else {
                    lang.t(undo).to_string()
                };
                let row = painted(&window, &first).unwrap_or_else(|| panic!("{said}: {first}: {:#?}", window.painted));
                assert!(!row.elided && screen.contains_rect(row.ink) && row.clip.expand(1.0).contains_rect(row.ink), "{said}: {row:?}");
                assert!(row.ink.bottom() <= list.top() + 0.5, "{said}: {row:?} {list:?}");

                // The sign: one line.
                if state != "nothing" && f.card().unwrap().seen.unseen() > 0 && !(tiny && (state == "hello" || state == "error")) {
                    let then = match state {
                        "delete" => [Msg::AppSignThenDelete, Msg::AppSignThenDeleteTiny],
                        _ => [Msg::AppSignThenMove, Msg::AppSignThenMoveTiny],
                    }[usize::from(tiny)];
                    let sign = window.painted.iter().find(|p| p.text.ends_with(lang.t(then)));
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

                if state != "error" {
                    let least = match height as u32 {
                        400 => 80.0,
                        200 => 60.0,
                        _ => 0.0,
                    };
                    assert!(list.height() >= least, "{said}: {}", list.height());
                }
                if state == "click" {
                    let line = window.painted.iter().find(|p| p.text == lang.t(Msg::AppNoHelloClick));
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
                let read = read(&mut window, &said);
                let size = wdc_core::fmt::bytes(2_000_000);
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
                    lang.t(Msg::AppDetailsSevenDays).to_string(),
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
        let plan = f.long_plan(6);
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
        let undo = if height < 300.0 {
            Lang::PtBr.fmt(Msg::AppKeyDelete, &[("size", &wdc_core::fmt::bytes(48_000_000))])
        } else {
            Lang::PtBr.t(Msg::AppRowUndoNone).to_string()
        };
        let row = painted(&window, &undo).unwrap_or_else(|| panic!("{width}: {:#?}", window.painted));
        assert!(!row.elided && row.clip.expand(1.0).contains_rect(row.ink), "{width}: {row:?}");
        assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, window.size).contains_rect(row.ink), "{width}: {row:?}");
        assert!(row.ink.bottom() <= window.app.request_visible().top() + 0.5, "{width}: {row:?}");
        end(f, agent);
    }
}
