//! One grid: every screen, the decisions and the navigation start and end on the same two
//! vertical lines, the dock's, and every title that owns a screen has one size.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, Rect, Shape};

use wdc_core::apply::{ApplyReport, ItemOutcome, Skip};
use wdc_core::diff::{Change, Diff, DirChange, Side};
use wdc_core::explain::Explanation;
use wdc_core::i18n::Lang;
use wdc_core::plan::Draft;
use wdc_core::presence::{Method, Proof};
use wdc_core::programs::{Program, Report, Scope as InstallScope, View as RegistryView};
use wdc_core::quarantine::{self, Entry};
use wdc_core::rules::Class;
use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};
use wdc_core::system::{Kind, Status, SystemItem};

use crate::core::{Loaded, View};
use crate::testing::{until, Agent, Fixture, Window};
use crate::ui::gutter;
use crate::ui::kit::{Density, Text};

const SIZES: [(f32, f32); 6] = [(1120.0, 720.0), (1920.0, 1080.0), (900.0, 600.0), (640.0, 400.0), (480.0, 300.0), (320.0, 200.0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Space,
    Growth,
    Explain,
    Plan,
    Quarantine,
    System,
    Programs,
    Agent,
    Settings,
    Request,
    Confirmation,
    Result,
    Drafting,
}

pub(crate) const SCREENS: [Screen; 13] = [
    Screen::Space,
    Screen::Growth,
    Screen::Explain,
    Screen::Plan,
    Screen::Quarantine,
    Screen::System,
    Screen::Programs,
    Screen::Agent,
    Screen::Settings,
    Screen::Request,
    Screen::Confirmation,
    Screen::Result,
    Screen::Drafting,
];

/// The two edges at this size: the dock's, 900 wide at most with 12 around it at Regular, and 6
/// from each side of a smaller window.
fn edges(width: f32, height: f32) -> (f32, f32) {
    let regular = Density::of(width, height) == Density::Regular;
    let span = if regular { (width - 24.0).min(900.0) } else { width - 12.0 };
    ((width - span) / 2.0, (width + span) / 2.0)
}

/// A scan whose root holds `n` folders, three at least.
fn scan(n: usize) -> Loaded {
    const GB: u64 = 1 << 30;
    let dir = |name: &str, parent, bytes| DirNode { name: name.into(), parent, depth: 0, bytes, files: 1, own_bytes: 0, own_files: 0 };
    let mut dirs = vec![
        dir(r"C:\Users\demo", NO_PARENT, 100 * GB),
        dir("AppData", 0, 60 * GB),
        dir("demo-projects", 0, 30 * GB),
        dir("demo-media", 0, 10 * GB),
    ];
    dirs.extend((3..n).map(|i| dir(&format!("demo-folder-{i:02}"), 0, GB / 10)));
    let count = dirs.len() as u64;
    let root = RootReport { path: r"C:\Users\demo".into(), node: Some(0), bytes_on_disk: 100 * GB, files: 3, is_link: false, error: None };
    let report = ScanReport {
        started_unix_ms: 1_000_000,
        duration_ms: 1500,
        roots: vec![root],
        totals: Totals { bytes_on_disk: 100 * GB, dirs: count, ..Default::default() },
        dirs,
        top_files: vec![],
        links: vec![],
        errors: vec![],
        excluded: vec![],
        cancelled: false,
        large_files: vec![],
    };
    let children = Arc::new(report.children_index());
    Loaded { report: Arc::new(report), children, real: Default::default() }
}

fn entry(n: usize) -> Entry {
    Entry {
        id: format!("demo-{n}"),
        plan_hash: "demo".into(),
        original: format!(r"C:\Users\demo\AppData\Roaming\Code\demo-{n:02}"),
        stored: format!(r"C:\Users\demo\quarantine\{n}"),
        file_id: n.to_string(),
        is_dir: true,
        rule_id: ["vscode-caches", "pip-cache", "uv-cache"][n % 3].into(),
        class: Class::RegenerableCache,
        bytes_on_disk: 1 << 20,
        expected_freed_bytes: 1 << 20,
        moved_at: 0,
        explained: true,
    }
}

/// The quarantine's screen over `n` entries, all old enough to delete.
fn held(f: &Fixture, n: usize) {
    let items: Vec<Entry> = (0..n).map(entry).collect();
    quarantine::record(&f.data, &items).unwrap();
    f.hello(true);
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
    until("the list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() == n);
}

/// Something on `screen`: `n` rows of it, few for a page that fits and many for one that scrolls.
pub(crate) fn fill(f: &Fixture, screen: Screen, n: usize) -> Option<Agent> {
    let mut agent = None;
    match screen {
        Screen::Space => {
            f.core.shared.lock().unwrap().space.loaded = Some(scan(n));
            f.core.set_view(View::Space);
        }
        Screen::Growth => {
            let side = |created: &str| Side { snapshot: "demo".into(), created: created.into(), bytes_on_disk: 1, files: 1 };
            let dirs = (0..n)
                .map(|i| DirChange {
                    path: format!(r"C:\Users\demo\folder-{i:02}"),
                    change: Change::Grown,
                    old_bytes: 1 << 20,
                    new_bytes: 500 << 20,
                    delta_bytes: 499 << 20,
                    old_files: 0,
                    new_files: 0,
                    rule: None,
                    unknown: false,
                })
                .collect();
            let diff = Diff {
                from: side("2030-01-01T03:04:05Z"),
                to: side("2030-01-02T03:04:05Z"),
                roots: vec![r"C:\Users\demo".into()],
                delta_bytes: 900 << 20,
                dirs,
                files: vec![],
                more: 0,
                min_bytes: 1 << 20,
            };
            f.core.shared.lock().unwrap().growth.diff = Some(Ok(Arc::new(diff)));
            f.core.set_view(View::Growth);
        }
        Screen::Explain => {
            f.cache("CachedData");
            let path = f.base.join("u").join("AppData").join("Roaming").join("Code").join("CachedData");
            f.core.start_explain(path.to_string_lossy().into_owned());
            until("an explanation", || explanation(f).is_some());
        }
        Screen::Plan => {
            let draft = Draft { plan: f.mixed_plan(n.min(12)), not_included: vec![] };
            f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
            f.core.set_view(View::Plan);
        }
        Screen::Quarantine => held(f, n),
        Screen::System => {
            let kinds = [Kind::RecycleBin, Kind::PageFile, Kind::HibernationFile, Kind::ErrorReports, Kind::CrashDumps];
            let items = kinds
                .into_iter()
                .take(n.max(2))
                .map(|kind| SystemItem {
                    kind,
                    name: "demonstration".into(),
                    path: Some(r"C:\demo".into()),
                    bytes: Some(3 << 30),
                    items: None,
                    status: Status::Measured,
                    managed_by: "demonstration".into(),
                    note: None,
                })
                .collect();
            f.core.shared.lock().unwrap().system.items = Some(Arc::new(items));
            f.core.set_view(View::System);
        }
        Screen::Programs => {
            let programs = (0..n)
                .map(|i| Program {
                    key_name: format!("demo-{i}"),
                    scope: InstallScope::User,
                    view: RegistryView::X64,
                    name: format!("Demo program {i:02}"),
                    publisher: Some("Demo Vendor".into()),
                    version: None,
                    install_date: None,
                    reported_size_bytes: Some(1 << 30),
                    install_location: None,
                    uninstall_command: None,
                    quiet_uninstall_command: None,
                })
                .collect();
            let report = Report { programs, leftovers_checked: true, ..Default::default() };
            f.core.shared.lock().unwrap().programs.report = Some(Arc::new(report));
            f.core.set_view(View::Programs);
        }
        Screen::Agent => {
            for i in 0..n {
                let call = wdc_core::activity::What::Call { tool: "tree".into(), target: format!(r"C:\Users\demo\{i:02}") };
                f.core.log.push("Demo Agent", call, wdc_core::activity::Status::Done);
            }
            f.core.set_view(View::Agent);
        }
        Screen::Settings => {
            f.core.set_view(View::Space);
            f.core.open_settings();
        }
        Screen::Request => {
            let plan = f.mixed_plan(n.min(12));
            let mut client = Agent::connect(f);
            client.apply(&plan, false);
            f.open_id();
            agent = Some(client);
        }
        Screen::Confirmation => {
            held(f, n);
            f.core.start_delete(true);
            until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        }
        Screen::Result => {
            let items: Vec<ItemOutcome> = (0..n)
                .map(|i| ItemOutcome {
                    path: format!(r"C:\Users\demo\item-{i:02}"),
                    rule_id: "vscode-caches".into(),
                    expected_freed_bytes: 1 << 20,
                    moved: (i > 0).then(|| entry(i)),
                    skipped: (i == 0).then_some(Skip::Missing),
                })
                .collect();
            let report = ApplyReport {
                plan_hash: "demo".into(),
                items,
                moved: n - 1,
                skipped: 1,
                moved_bytes: (n as u64 - 1) << 20,
                skipped_bytes: 1 << 20,
                purged_bytes: None,
                expected_freed_bytes: (n as u64 - 1) << 20,
                volumes: vec![],
                purge: None,
                quarantine_held_bytes: (n as u64 - 1) << 20,
                proof: Proof::new(Method::AppApproval),
            };
            f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(report));
            f.core.set_view(View::Plan);
        }
        Screen::Drafting => {
            f.core.shared.lock().unwrap().plan.drafting = 1;
            f.core.set_view(View::Plan);
        }
    }
    agent
}

fn explanation(f: &Fixture) -> Option<Arc<Explanation>> {
    f.core.shared.lock().unwrap().explain.explanation.clone()
}

/// Every shape of the latest frame that the central panel drew, with what clips it. The strip's
/// clip starts at the window's top, and the navigation's panel is under the dock's line.
fn central(window: &Window, bottom: f32) -> Vec<(Rect, Shape)> {
    fn flat(shape: &Shape, clip: Rect, out: &mut Vec<(Rect, Shape)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| flat(s, clip, out)),
            _ => out.push((clip, shape.clone())),
        }
    }
    let mut out = Vec::new();
    for clipped in window.shapes.iter().filter(|s| s.clip_rect.top() > 0.5 && s.clip_rect.top() < bottom) {
        flat(&clipped.shape, clipped.clip_rect, &mut out);
    }
    out
}

/// The leftmost and the rightmost of what the screen draws: blocks, lines, texts and the ring's
/// plate. Not a scroll bar, which is narrow, nor the glow around the plate.
fn extent(window: &Window) -> (f32, f32) {
    // The dock's top, where there is one.
    let destination = window.widgets.iter().find(|w| w.role == Role::Tab).map(|w| w.rect.top() - 8.0);
    let bottom = destination.unwrap_or(window.size.y);
    let (mut left, mut right) = (f32::INFINITY, f32::NEG_INFINITY);
    for (clip, shape) in central(window, bottom) {
        let rect = match &shape {
            Shape::Rect(r) if r.rect.width() > 6.5 && r.rect.width() < window.size.x - 0.5 => r.rect,
            Shape::LineSegment { points: [a, b], .. } if (a.x - b.x).abs() > 6.5 => Rect::from_two_pos(*a, *b),
            Shape::Circle(c) if c.radius > 40.0 => Rect::from_center_size(c.center, egui::Vec2::splat(2.0 * c.radius)),
            // An icon's box is wider than what it draws.
            Shape::Text(t) if t.galley.job.sections.iter().all(|s| s.format.font_id.family != crate::ui::kit::fonts::icon_family()) => {
                t.galley.rect.translate(t.pos.to_vec2())
            }
            _ => continue,
        };
        let seen = rect.intersect(clip);
        if seen.width() > 0.0 && seen.height() >= 0.0 && seen.top() < bottom {
            (left, right) = (left.min(seen.left()), right.max(seen.right()));
        }
    }
    (left, right)
}

/// The size of the font the screen's title is painted in.
fn title_size(window: &Window) -> Option<f32> {
    let title = window.widgets.iter().find(|w| w.role == Role::Heading)?.text.replace('\u{a0}', " ");
    central(window, window.size.y).into_iter().find_map(|(_, shape)| match shape {
        Shape::Text(t) if t.galley.job.text.replace('\u{a0}', " ") == title => t.galley.job.sections.first().map(|s| s.format.font_id.size),
        _ => None,
    })
}

/// Runs `check` on every screen, size and language, with a short page and a long one.
fn sweep(mut check: impl FnMut(&Window, Screen, (f32, f32), &str)) {
    // Tests run side by side in one process: a sweep's folders are its own, or one sweep removes
    // what the other is waiting to read.
    static SWEEPS: AtomicUsize = AtomicUsize::new(0);
    let sweep = SWEEPS.fetch_add(1, Ordering::Relaxed);
    for screen in SCREENS {
        for (width, height) in SIZES {
            for lang in [Lang::En, Lang::PtBr] {
                for n in [3, 30] {
                    let said = format!("{screen:?} {width}x{height} {lang:?} {n}");
                    let f = Fixture::new(&format!("grid{sweep}-{screen:?}-{width}-{}-{n}", lang.tag()));
                    *f.core.lang.lock().unwrap() = lang;
                    let agent = fill(&f, screen, n);
                    let mut window = Window::new(&f, width, height);
                    for _ in 0..8 {
                        window.frame(Vec::new());
                    }
                    check(&window, screen, (width, height), &said);
                    drop(window);
                    if agent.is_some() {
                        f.core.disconnect_agent();
                    }
                }
            }
        }
    }
}

#[test]
fn every_screen_starts_and_ends_on_the_docks_edges() {
    let mut wrong = Vec::new();
    sweep(|window, screen, (width, height), said| {
        let (start, end) = edges(width, height);
        let regular = Density::of(width, height) == Density::Regular;
        // Where a list reserves the bar, a smaller window ends one gutter before the edge.
        let end = if regular || screen == Screen::Settings { end } else { end - gutter() };
        let (left, right) = extent(window);
        // The one place short of the rule (plan, "One grid"): the compact Space ring stays whole
        // in a margin narrower than its glow, so its plate starts under 3 points inside.
        let inside = if screen == Screen::Space && !regular { 3.0 } else { 1.0 };
        if left - start < -1.0 || left - start > inside {
            wrong.push(format!("{said}: left {left}, not {start}"));
        }
        // A plan being drafted has nothing that spans its width.
        let spans = screen != Screen::Drafting;
        if (spans && (right - end).abs() > 1.0) || right > end + 1.0 {
            wrong.push(format!("{said}: right {right}, not {end}"));
        }
    });
    assert!(wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_screens_title_has_one_size() {
    let mut wrong = Vec::new();
    sweep(|window, screen, (width, height), said| {
        let d = Density::of(width, height);
        // A request in a low window keeps its smaller title.
        let low = screen == Screen::Request && d == Density::Compact && height < 400.0;
        let wanted = if low { Text::Title } else { Text::Head }.font(d).size;
        match title_size(window) {
            Some(size) if size == wanted => {}
            size => wrong.push(format!("{said}: {size:?}, not {wanted}")),
        }
    });
    assert!(wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_screens_title_starts_at_one_height() {
    let mut wrong = Vec::new();
    // The top and the line height of the first screen's title, at this size and language.
    let mut base = std::collections::HashMap::new();
    sweep(|window, screen, (width, height), said| {
        // A request's title stands under who asks.
        if screen == Screen::Request || said.ends_with(" 30") {
            return;
        }
        let at = (width as u32, height as u32, said.contains("PtBr"));
        let Some(title) = window.widgets.iter().find(|w| w.role == Role::Heading) else {
            wrong.push(format!("{said}: no title"));
            return;
        };
        let (top, line) = *base.entry(at).or_insert((title.rect.top(), title.rect.height()));
        // A button level with the title that is taller than its line centres it lower.
        let beside = window.widgets.iter().find(|w| {
            let b = w.rect;
            w.role == Role::Button && (b.left() >= title.rect.right() || b.right() <= title.rect.left()) && b.top() < title.rect.top() + line && b.bottom() > title.rect.top()
        });
        let wanted = top + beside.map_or(0.0, |b| ((b.rect.height() - line) / 2.0).max(0.0));
        if (title.rect.top() - wanted).abs() > 2.0 {
            wrong.push(format!("{said}: top {}, not {wanted}", title.rect.top()));
        }
    });
    assert!(wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.join("\n"));
}

/// The titles of System and Programs hold a size, which a no-break space keeps whole: what can be
/// selected and copied has none.
#[test]
fn no_selectable_text_holds_a_joiner() {
    let mut wrong = Vec::new();
    for screen in [Screen::System, Screen::Programs] {
        for (width, height) in SIZES {
            let f = Fixture::new(&format!("joiner-{screen:?}-{width}"));
            fill(&f, screen, 5);
            let mut window = Window::new(&f, width, height);
            for _ in 0..8 {
                window.frame(Vec::new());
            }
            let title = window.widgets.iter().find(|w| w.role == Role::Heading).unwrap().text.clone();
            assert!(title.contains(" GB"), "{title}");
            wrong.extend(window.runs.iter().filter(|r| r.contains('\u{a0}')).map(|r| format!("{screen:?} {width}x{height}: {r:?}")));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
