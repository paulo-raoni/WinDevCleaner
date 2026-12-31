//! `demo OUT`: the moving demo of the README. The real app, driven frame by frame: a drawn pointer
//! goes from place to place and each screen is the app's own.
//!
//! **Nothing real runs.** A completed click on Scan, "See what can be cleaned", Move, Approve or
//! Restore would scan this machine, draft from it or act. None is completed: the pointer presses,
//! the pressed look is drawn, the pointer is taken off the button before it is let go, and the
//! next state is set through the app's public shared state, as the states of the tool do. The only
//! real click opens a row of the request. The decision is an approval with no open request behind
//! it, and Windows Hello is never asked: the states are the app's own while it waits.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, pos2, Pos2};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use image::RgbaImage;
use wdc_app::platform::Settings;
use wdc_core::apply::{ApplyReport, ItemOutcome};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Draft, Plan};
use wdc_core::presence::{Method, Proof};
use wdc_core::quarantine::{Entry, VolumeMeasure};
use wdc_core::rules::Class;
use wdc_core::scan::Progress;

use crate::core::quarantine::Change;
use crate::core::space::{Disk, Reading};
use crate::core::{AppCore, Approval, Loaded, ScanBy, ScanProgress, Snapshot, View};
use crate::demo::{self, GIB, HOME, MIB};
use crate::render::DataDir;
use crate::ui::WdcApp;

/// The window in points, and the pixels a point takes: frames of 900 by 579 pixels.
const WINDOW: [f32; 2] = [1000.0, 643.0];
const SCALE: f32 = 0.9;
/// The interface time of one step, and so the finest time a frame is kept.
const TICK_MS: u32 = 40;
/// The free space of the volume, the same on every screen.
const FREE: u64 = 52 * GIB + 614 * MIB;

/// The one list of what the story moves: the plan, the result, the quarantine and the restore are
/// all made of it.
fn moved_items() -> Vec<Entry> {
    let plan = story_plan();
    let now = wdc_core::time::now_unix_ms() / 1000;
    plan.items
        .iter()
        .enumerate()
        .map(|(n, item)| Entry {
            id: format!("d3m0d3m0-{n}"),
            plan_hash: plan.hash.clone(),
            original: item.path.clone(),
            stored: format!(r"{HOME}\AppData\Local\WinDevCleaner\quarantine\d3m0d3m0-{n}"),
            file_id: item.file_id.clone(),
            is_dir: true,
            rule_id: item.rule_id.clone(),
            class: Class::RegenerableCache,
            bytes_on_disk: item.bytes_on_disk,
            expected_freed_bytes: item.expected_freed_bytes,
            moved_at: now - 60,
            explained: false,
        })
        .collect()
}

fn story_plan() -> Plan {
    let item = |path: &str, rule: &str, bytes| demo::plan_item(&format!(r"{HOME}\{path}"), rule, rule, bytes);
    Plan::new(
        vec![
            item(r"AppData\Local\pip\Cache", "pip-cache", 2 * GIB + 310 * MIB),
            item(r"AppData\Local\uv\cache", "uv-cache", GIB + 87 * MIB),
            item(r"AppData\Roaming\Code\CachedData", "vscode-caches", 412 * MIB),
        ],
        demo::T0,
    )
}

/// What the app says after the items are moved.
fn report(items: &[Entry]) -> ApplyReport {
    let plan = story_plan();
    let moved_bytes = items.iter().map(|e| e.bytes_on_disk).sum();
    ApplyReport {
        plan_hash: plan.hash,
        items: items
            .iter()
            .map(|e| ItemOutcome {
                path: e.original.clone(),
                rule_id: e.rule_id.clone(),
                expected_freed_bytes: e.expected_freed_bytes,
                moved: Some(e.clone()),
                skipped: None,
            })
            .collect(),
        moved: items.len(),
        skipped: 0,
        moved_bytes,
        skipped_bytes: 0,
        purged_bytes: None,
        expected_freed_bytes: moved_bytes,
        volumes: vec![VolumeMeasure { volume: r"C:\".into(), free_before: Some(FREE), free_after: Some(FREE), expected_freed_bytes: 0 }],
        purge: None,
        quarantine_held_bytes: moved_bytes,
        proof: Proof::new(Method::AppApproval),
    }
}

/// A pointer's arrow, 20 points tall, white with a dark edge, smoothed by sampling each pixel.
fn draw_pointer(img: &mut RgbaImage, at: Pos2, pressed: bool) {
    const ARROW: [(f32, f32); 7] = [(0.0, 0.0), (0.0, 17.0), (4.2, 13.2), (7.0, 20.0), (10.0, 18.7), (7.2, 12.2), (12.8, 12.0)];
    let inside = |x: f32, y: f32| {
        let mut within = false;
        for (i, &(x1, y1)) in ARROW.iter().enumerate() {
            let (x2, y2) = ARROW[(i + 1) % ARROW.len()];
            if (y1 > y) != (y2 > y) && x < x1 + (y - y1) / (y2 - y1) * (x2 - x1) {
                within = !within;
            }
        }
        within
    };
    let near = |x: f32, y: f32| [(-1.3, 0.0), (1.3, 0.0), (0.0, -1.3), (0.0, 1.3), (-0.9, -0.9), (0.9, 0.9)].iter().any(|d| inside(x + d.0, y + d.1));
    let put = |img: &mut RgbaImage, x: i32, y: i32, colour: [u8; 3], amount: f32| {
        if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() && amount > 0.0 {
            let p = img.get_pixel_mut(x as u32, y as u32);
            for c in 0..3 {
                p.0[c] = (f32::from(p.0[c]) * (1.0 - amount) + f32::from(colour[c]) * amount).round() as u8;
            }
        }
    };
    let (left, top) = (at.x.round() as i32, at.y.round() as i32);
    if pressed {
        // A ring round the tip says the button is down.
        for y in -12..=12 {
            for x in -12..=12 {
                let off = ((x * x + y * y) as f32).sqrt() - 10.0;
                put(img, left + x, top + y, [0x60, 0xa5, 0xfa], (1.6 - off.abs()).clamp(0.0, 1.0));
            }
        }
    }
    for y in -2..24 {
        for x in -2..18 {
            let (mut fill, mut edge) = (0.0, 0.0);
            for sy in 0..4 {
                for sx in 0..4 {
                    let (px, py) = (x as f32 + (sx as f32 + 0.5) / 4.0, y as f32 + (sy as f32 + 0.5) / 4.0);
                    if inside(px, py) {
                        fill += 1.0 / 16.0;
                    } else if near(px, py) {
                        edge += 1.0 / 16.0;
                    }
                }
            }
            put(img, left + x, top + y, [0x10, 0x14, 0x20], edge);
            put(img, left + x, top + y, [0xff, 0xff, 0xff], fill);
        }
    }
}

/// The frames as they are made: a frame that is the one before lengthens it.
struct Film {
    harness: Harness<'static, WdcApp>,
    app: Arc<AppCore>,
    /// Where the frames go; none in the test, which only drives the story.
    out: Option<PathBuf>,
    pointer: Pos2,
    pressed: bool,
    last: Option<RgbaImage>,
    /// How long each frame stays, in milliseconds.
    stays: Vec<u32>,
    /// Steps since the request's clock last moved.
    counted: u32,
}

impl Film {
    /// One step of interface time, and its frame.
    fn step(&mut self) -> Result<(), String> {
        self.counted += 1;
        if self.counted * TICK_MS >= 1000 {
            self.counted = 0;
            if let Some(a) = self.app.shared.lock().unwrap().approval.approval.as_mut() {
                a.left_secs = a.left_secs.saturating_sub(1);
            }
        }
        self.harness.run_steps(1);
        let Some(out) = &self.out else { return Ok(()) };
        let mut img = self.harness.render()?;
        draw_pointer(&mut img, (self.pointer.to_vec2() * SCALE).to_pos2(), self.pressed);
        if self.last.as_ref() == Some(&img) {
            *self.stays.last_mut().ok_or("no frame")? += TICK_MS;
            return Ok(());
        }
        let file = out.join(format!("frame-{:04}.png", self.stays.len()));
        img.save(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        self.stays.push(TICK_MS);
        self.last = Some(img);
        Ok(())
    }

    fn hold(&mut self, seconds: f32) -> Result<(), String> {
        (0..(seconds * 1000.0 / TICK_MS as f32).round() as u32).try_for_each(|_| self.step())
    }

    /// The pointer goes there, gathering speed and losing it.
    fn go(&mut self, to: Pos2, seconds: f32) -> Result<(), String> {
        let from = self.pointer;
        let steps = (seconds * 1000.0 / TICK_MS as f32).round().max(1.0) as u32;
        for n in 1..=steps {
            let t = n as f32 / steps as f32;
            self.pointer = from + (to - from) * (t * t * (3.0 - 2.0 * t));
            self.harness.hover_at(self.pointer);
            self.step()?;
        }
        Ok(())
    }

    /// The middle of the button of this name; of those that share it, the one nearest the height
    /// `near`, or the highest.
    fn button(&self, name: &str, near: Option<f32>) -> Result<Pos2, String> {
        let found = self.harness.query_all(By::new().role(Role::Button).label(name)).map(|n| n.rect().center());
        let far = |p: &Pos2| near.map_or(p.y, |y| (p.y - y).abs());
        found.min_by(|a, b| far(a).total_cmp(&far(b))).ok_or_else(|| format!("no button {name:?}"))
    }

    /// The middle of the first thing whose name holds `name`.
    fn row(&self, name: &str) -> Result<Pos2, String> {
        let found = self.harness.query_all_by_label_contains(name).next();
        found.map(|n| n.rect().center()).ok_or_else(|| format!("no row {name:?}"))
    }

    fn button_event(&mut self, pos: Pos2, pressed: bool) {
        let button = egui::PointerButton::Primary;
        self.harness.event(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
    }

    /// What a press that completed would have changed.
    fn acted(&self) -> String {
        let s = self.app.shared.lock().unwrap();
        format!(
            "{:?} {} {} {} {} {:?}",
            s.view,
            s.space.scanning.is_some(),
            s.plan.drafting,
            s.approval.approval.as_ref().is_some_and(|a| a.busy),
            s.quarantine.busy || s.quarantine.confirm.is_some(),
            s.approval.approval.as_ref().map(|a| a.id),
        )
    }

    /// Presses the button under the pointer without completing the click: down, the pressed look,
    /// then away from it before letting go. The pointer is left where it was.
    fn press(&mut self) -> Result<(), String> {
        let at = self.pointer;
        let before = self.acted();
        self.pressed = true;
        self.button_event(at, true);
        self.hold(0.3)?;
        // Away, to the window's empty edge: the pointer let go there clicks nothing.
        let away = pos2(3.0, WINDOW[1] / 2.0);
        self.harness.hover_at(away);
        self.harness.run_steps(1);
        self.button_event(away, false);
        self.harness.run_steps(1);
        self.pressed = false;
        self.harness.hover_at(at);
        self.harness.run_steps(1);
        match self.acted() == before {
            true => Ok(()),
            false => Err("a press that was not to complete did".into()),
        }
    }

    /// A whole click, for what only changes what the window shows.
    fn click(&mut self) -> Result<(), String> {
        let at = self.pointer;
        self.pressed = true;
        self.button_event(at, true);
        self.step()?;
        self.pressed = false;
        self.button_event(at, false);
        self.step()
    }
}

/// The story, with the app's data in `data`; the frames go to `out`, where there is one. Returns
/// how long each frame stays.
fn play(data: &Path, out: Option<PathBuf>) -> Result<Vec<u32>, String> {
    let lang = Lang::En;
    let mut made = None;
    let harness: Harness<'static, WdcApp> = HarnessBuilder::default()
        .with_size(WINDOW)
        .with_pixels_per_point(SCALE)
        .with_theme(egui::Theme::Dark)
        .with_os(egui::os::OperatingSystem::Windows)
        .with_render_cursor(false)
        .with_step_dt(TICK_MS as f32 / 1000.0)
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .with_render_options(Default::default())
        .wgpu()
        .build_eframe(|cc| {
            let app = Arc::new(AppCore::new(cc.egui_ctx.clone(), data.to_path_buf(), lang));
            app.platform.replace(Some(Settings { animations: true, contrast: None, software: false }));
            app.shared.lock().unwrap().space.disk = Some(Disk { volume: r"C:\".into(), free: Some(FREE) });
            made = Some(app.clone());
            WdcApp::new(app)
        });
    let app = made.ok_or("the app was not built")?;
    // Where the pointer waits: empty on every screen of the story.
    let rest = pos2(170.0, 500.0);
    let mut film = Film { harness, app, out, pointer: rest, pressed: false, last: None, stays: Vec::new(), counted: 0 };
    let t = |m: Msg| lang.t(m);
    film.harness.hover_at(rest);
    film.harness.run_steps(40);

    // 1. No scan yet; Scan; the scan as it advances.
    film.hold(0.8)?;
    let scan = film.button(t(Msg::AppScan), None)?;
    film.go(scan, 0.6)?;
    film.hold(0.1)?;
    film.press()?;
    scanning(&mut film, rest)?;

    // 2. Where the space is.
    {
        let mut s = film.app.shared.lock().unwrap();
        s.space.reading = None;
        s.space.scanning = None;
        s.space.loaded = Some(scan_before_the_move());
    }
    film.hold(3.0)?;

    // 3. The drafted plan.
    let see = film.button(t(Msg::AppSpaceSee), None)?;
    film.go(see, 0.6)?;
    film.press()?;
    let plan = story_plan();
    let draft = Draft { plan: plan.clone(), not_included: vec![] };
    {
        let mut s = film.app.shared.lock().unwrap();
        s.plan.draft = Some(Ok(Arc::new(draft.clone())));
        s.view = View::Plan;
    }
    film.hold(3.0)?;
    let move_them = film.button(t(Msg::AppApplyPlan), None)?;
    film.go(move_them, 0.6)?;
    film.press()?;

    // 4. The decision: read, open a row and read it, go to Approve, confirm.
    {
        let mut s = film.app.shared.lock().unwrap();
        let mut approval = Approval::new(1, Arc::new(plan), false, None, true);
        approval.snapshot = Arc::new(Snapshot::of(&approval.plan, Some(&draft), s.space.loaded.as_ref(), &[]));
        s.approval.approval = Some(approval);
    }
    film.counted = 0;
    film.hold(1.0)?;
    // The uv cache's row: open, it fits above the answers whole.
    let row = film.row(t(Msg::ItemNameUv))?;
    film.go(row, 0.8)?;
    film.click()?;
    // Aside, off the words that are being read.
    film.go(rest, 0.6)?;
    film.hold(2.4)?;
    let approve = film.button(t(Msg::AppApproveHello), None)?;
    film.go(approve, 1.5)?;
    film.hold(0.4)?;
    film.press()?;
    if let Some(a) = film.app.shared.lock().unwrap().approval.approval.as_mut() {
        a.busy = true;
    }
    film.hold(2.0)?;

    // 5. The result.
    let entries = moved_items();
    {
        let mut s = film.app.shared.lock().unwrap();
        s.approval.approval = None;
        s.plan.draft = None;
        s.approval.last_apply = Some(Arc::new(report(&entries)));
    }
    film.go(rest, 0.5)?;
    film.hold(2.0)?;

    // 6. The quarantine, and one item back.
    let open = film.button(t(Msg::AppResultOpen), None)?;
    film.go(open, 0.6)?;
    film.press()?;
    {
        let mut s = film.app.shared.lock().unwrap();
        s.quarantine.items = Some(Arc::new(entries.clone()));
        s.quarantine.hello = Some(true);
        s.view = View::Quarantine;
    }
    film.hold(1.5)?;
    let row = film.row(t(Msg::ItemNamePip))?;
    let restore = film.button(t(Msg::AppRestore), Some(row.y))?;
    film.go(restore, 0.8)?;
    film.press()?;
    {
        let mut s = film.app.shared.lock().unwrap();
        (s.quarantine.busy, s.quarantine.asking) = (true, true);
    }
    film.hold(1.5)?;
    {
        let mut s = film.app.shared.lock().unwrap();
        (s.quarantine.busy, s.quarantine.asking) = (false, false);
        s.quarantine.items = Some(Arc::new(entries[1..].to_vec()));
        s.quarantine.last_change = Some(Change::Restored(entries[0].original.clone()));
    }
    // What is restored is said, and then the story rests before it starts again.
    film.hold(0.3)?;
    film.go(rest, 0.6)?;
    film.hold(5.1)?;
    Ok(film.stays)
}

/// The demonstration scan, started an hour ago: the result draws what left within the scan only
/// where the scan is older than the move, and the demonstration's own date is in the future.
fn scan_before_the_move() -> Loaded {
    let mut loaded = demo::loaded();
    Arc::make_mut(&mut loaded.report).started_unix_ms = wdc_core::time::now_unix_ms() - 3_600_000;
    loaded
}

/// The scan's figures going up, folder by folder.
fn scanning(film: &mut Film, rest: Pos2) -> Result<(), String> {
    let names = ["AppData", "demo-projects", ".cargo", ".vscode", "Saved Games"];
    let folders = names.iter().map(|n| (n.to_string(), format!(r"{HOME}\{n}"))).collect();
    let mut reading = Reading::new(folders, true);
    // The folder being read, and the megabytes read before this look at it.
    let looks: [(&str, u64); 9] = [
        ("AppData", 0),
        ("AppData", 9_000),
        ("AppData", 21_000),
        ("AppData", 33_000),
        ("demo-projects", 38 * 1024),
        ("demo-projects", 45 * 1024),
        (".cargo", 52 * 1024),
        (".vscode", 57 * 1024),
        ("Saved Games", 60 * 1024),
    ];
    for (name, mib) in looks {
        let progress = Progress {
            dirs: mib / 2,
            files: mib * 412_345 / (61 * 1024),
            bytes_on_disk: mib * MIB,
            current: format!(r"{HOME}\{name}"),
        };
        reading.progress(&progress);
        {
            let mut s = film.app.shared.lock().unwrap();
            s.space.reading = Some(reading.clone());
            s.space.scanning = Some(ScanProgress { by: ScanBy::Human, target: HOME.into(), progress });
        }
        // Off the list, which fills under the pointer.
        match film.pointer == rest {
            true => film.hold(0.25)?,
            false => film.go(rest, 0.25)?,
        }
    }
    Ok(())
}

/// The frames in `out` and `frames.txt`, in ffmpeg's `concat` form.
pub fn run(out: &Path) -> Result<ExitCode, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    if std::fs::read_dir(out).map_err(|e| e.to_string())?.next().is_some() {
        return Err(format!("{} is not empty", out.display()));
    }
    let data = DataDir::new("demo")?;
    let stays = play(&data.0, Some(out.to_path_buf()))?;
    let mut table = String::from("ffconcat version 1.0\n");
    for (n, ms) in stays.iter().enumerate() {
        let _ = writeln!(table, "file frame-{n:04}.png\nduration {}.{:03}", ms / 1000, ms % 1000);
    }
    // `concat` gives the last frame its time only when a file comes after it.
    let _ = writeln!(table, "file frame-{:04}.png", stays.len() - 1);
    let file = out.join("frames.txt");
    std::fs::write(&file, table).map_err(|e| format!("{}: {e}", file.display()))?;
    println!("{} frames, {:.1} s", stays.len(), stays.iter().sum::<u32>() as f32 / 1000.0);
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scenes_say_the_same_figures() {
        let entries = moved_items();
        let plan = story_plan();
        let held: u64 = entries.iter().map(|e| e.bytes_on_disk).sum();
        assert_eq!(held, plan.items.iter().map(|i| i.bytes_on_disk).sum::<u64>(), "plan and quarantine");
        let said = report(&entries);
        assert_eq!((said.moved_bytes, said.moved, said.quarantine_held_bytes), (held, entries.len(), held));
        assert_eq!(said.items.iter().filter_map(|i| i.moved.clone()).collect::<Vec<_>>(), entries);
        let left: u64 = entries[1..].iter().map(|e| e.bytes_on_disk).sum();
        assert_eq!(left, held - entries[0].bytes_on_disk, "what is restored leaves");
        assert!(entries[0].original.ends_with(r"pip\Cache"), "the item whose Restore is pressed");
    }

    /// Every press is let go away from its button (`press` fails where one completes), and the
    /// app's data folder shows that nothing was scanned, planned or changed.
    #[test]
    fn the_story_runs_and_acts_on_nothing() {
        let data = DataDir::new("demo-test").expect("a folder");
        let stays = play(&data.0, None).expect("the story");
        assert!(stays.is_empty());
        for name in ["snapshots", "plans", "changes.jsonl"] {
            assert!(!data.0.join(name).exists(), "{name}");
        }
    }
}
