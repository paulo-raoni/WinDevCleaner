//! What the tests of the app share: a fixture on disk with the fake Windows Hello, an agent
//! connected through the real session code, and the window drawn without a window.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::{json, Value};
use wdc_core::i18n::Lang;
use wdc_core::link::{serve_session, LineConn, ServerMsg};
use wdc_core::plan::{draft, DraftOptions, Plan, PlanItem};
use wdc_core::rules::{Class, Context, RuleSet};
use wdc_testkit::{fresh_dir, remove_tree};

use crate::core::{AppCore, Approval};
use crate::platform::Settings;
use crate::ui::WdcApp;

/// How long a test waits for another thread before it gives up.
pub const WAIT: Duration = Duration::from_secs(60);

pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < end, "gave up waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn now() -> u64 {
    wdc_core::time::now_unix_ms() / 1000
}

/// Every built-in rule that moves, one of each: the items of a list made of them have a row each.
pub const MOVING: [&str; 17] = [
    "vscode-caches",
    "pip-cache",
    "uv-cache",
    "vscode-insiders-caches",
    "cursor-caches",
    "edge-cache",
    "steam-htmlcache",
    "nvidia-shader-caches",
    "cpptools-ipch",
    "vscode-obsolete-extension",
    "vscode-staging-folder",
    "vscode-insiders-obsolete-extension",
    "vscode-insiders-staging-folder",
    "cursor-obsolete-extension",
    "cursor-staging-folder",
    "playwright-browsers",
    "temp-old",
];

/// The app over a fake user's folder, removed when dropped.
pub struct Fixture {
    pub core: Arc<AppCore>,
    pub base: PathBuf,
    pub data: PathBuf,
}

/// The folders of a fake user whose profile, AppData and Temp are inside `base`.
fn user_folders(base: &Path) -> [(&'static str, PathBuf); 4] {
    let profile = base.join("u");
    let app_data = profile.join("AppData");
    [
        ("USERPROFILE", profile),
        ("APPDATA", app_data.join("Roaming")),
        ("LOCALAPPDATA", app_data.join("Local")),
        ("TEMP", app_data.join("Local").join("Temp")),
    ]
}

/// A fake user with no program running.
fn context(base: &Path) -> Context {
    let env: HashMap<String, String> =
        user_folders(base).into_iter().map(|(k, v)| (k.to_string(), v.to_string_lossy().into_owned())).collect();
    Context::new(env, Some(Default::default()), None)
}

/// Set in a child of this test binary to the folder that its user folders are inside.
const OWN_FOLDERS: &str = "WDC_TEST_OWN_FOLDERS";

/// For a test whose scan takes the default read scope, which reads the folders that the
/// process's environment names. The test runs again, alone, in a child of this test binary
/// with those variables pointing into a new folder: the environment of this process, which
/// other tests share, is not touched. In the child this gives that folder, for
/// [`Fixture::at`]. In the parent it gives `None` once the child has passed, and the test
/// returns. Call it from the test's own thread, which bears the test's name.
pub fn own_folders(name: &str) -> Option<PathBuf> {
    if let Some(base) = std::env::var_os(OWN_FOLDERS) {
        return Some(base.into());
    }
    let base = fresh_dir(name);
    let program_data = base.join("ProgramData");
    std::fs::create_dir_all(&program_data).unwrap();
    let test = std::thread::current().name().expect("a test's thread has its name").to_string();
    let mut child = Command::new(std::env::current_exe().unwrap());
    child.args([&test, "--exact", "--test-threads=1"]).env(OWN_FOLDERS, &base);
    child.envs(user_folders(&base)).env("HOME", base.join("u")).env("ProgramData", program_data);
    let out = child.output().expect("run the test's child");
    remove_tree(&base);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && said.contains("test result: ok. 1 passed;"),
        "{test} in a child process, {}:\n{said}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr),
    );
    None
}

/// Every root of the loaded scan is inside the fixture's folder: the scan read none of the
/// machine's own.
pub fn scanned_only(f: &Fixture) {
    let s = f.core.shared.lock().unwrap();
    let roots = &s.space.loaded.as_ref().expect("a loaded scan").report.roots;
    let inside = !roots.is_empty() && roots.iter().all(|r| Path::new(&r.path).starts_with(&f.base));
    assert!(inside, "the scan left {}: {roots:#?}", f.base.display());
}

impl Fixture {
    pub fn new(name: &str) -> Fixture {
        Fixture::at(fresh_dir(name))
    }

    /// As [`Fixture::new`], in a folder that is there already (see [`own_folders`]).
    pub fn at(base: PathBuf) -> Fixture {
        let data = base.join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(base.join("u").join("AppData").join("Local").join("Temp")).unwrap();
        let core = Arc::new(AppCore::new(egui::Context::default(), data.clone(), Lang::En));
        *core.fake.context.lock().unwrap() = context(&base);
        // The machine's own settings (high contrast, animations off) decide nothing in a test: one
        // that is about them sets its own.
        core.platform.replace(Some(Settings { animations: true, contrast: None, software: false }));
        Fixture { core, base, data }
    }

    /// A VS Code cache folder, something `apply` can move.
    pub fn cache(&self, name: &str) -> PathBuf {
        let cache = self.base.join("u").join("AppData").join("Roaming").join("Code").join(name);
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("data.bin"), vec![7u8; 5000]).unwrap();
        cache
    }

    /// Drafts and saves a plan of these folders.
    pub fn plan(&self, paths: &[&PathBuf]) -> Plan {
        let opts = DraftOptions { paths: paths.iter().map(|p| p.to_string_lossy().into_owned()).collect(), ..Default::default() };
        let d = draft(&opts, &RuleSet::built_in(), &context(&self.base), Some(&self.data.to_string_lossy()), now());
        assert_eq!(d.plan.items.len(), paths.len(), "{:#?}", d.not_included);
        d.plan.save_in(&self.data).unwrap();
        d.plan
    }

    /// A saved plan of `n` made-up items: for what the card shows, not for applying.
    pub fn long_plan(&self, n: usize) -> Plan {
        let item = |i: usize| PlanItem {
            path: format!(r"C:\Users\demo\AppData\Roaming\Code\demo-cache-with-a-rather-long-name-{i:02}"),
            file_id: i.to_string(),
            is_dir: true,
            large_files: vec![],
            rule_id: "vscode-caches".into(),
            rule_title: "VS Code caches".into(),
            class: Class::RegenerableCache,
            bytes_on_disk: 1_000_000,
            expected_freed_bytes: 1_000_000,
            files: 1,
            measured_at: now(),
        };
        let plan = Plan::new((0..n).map(item).collect(), now());
        plan.save_in(&self.data).unwrap();
        plan
    }

    /// As [`Fixture::long_plan`], with a rule of its own for each item: `n` rows, not one.
    pub fn mixed_plan(&self, n: usize) -> Plan {
        assert!(n <= MOVING.len(), "a row for each needs a rule for each");
        let mut items = self.long_plan(n).items;
        items.iter_mut().zip(MOVING).for_each(|(i, rule)| i.rule_id = rule.into());
        let plan = Plan::new(items, now());
        plan.save_in(&self.data).unwrap();
        plan
    }

    /// A cache folder of another editor than VS Code: a rule, and so a row, of its own.
    pub fn cache_of(&self, editor: &str) -> PathBuf {
        let cache = self.base.join("u").join("AppData").join("Roaming").join(editor).join("CachedData");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("data.bin"), vec![7u8; 5000]).unwrap();
        cache
    }

    pub fn card(&self) -> Option<Approval> {
        self.core.shared.lock().unwrap().approval.approval.clone()
    }

    /// The id of the open request, once there is one.
    pub fn open_id(&self) -> u64 {
        until("a request to open", || self.card().is_some());
        self.card().unwrap().id
    }

    /// Lets the open request be on screen long enough for a click to count, without any row.
    pub fn settle(&self) -> u64 {
        let id = self.open_id();
        self.core.request_drawn(id);
        self.core.fake.advance(Duration::from_millis(500));
        id
    }

    pub fn hello(&self, set_up: bool) {
        self.core.fake.available.store(set_up, Ordering::SeqCst);
    }

    /// The lasting messages, oldest first, in English.
    pub fn messages(&self) -> Vec<String> {
        self.core.shared.lock().unwrap().notice.messages().iter().map(|m| m.text(Lang::En)).collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        remove_tree(&self.base);
    }
}

struct Lines {
    from_agent: mpsc::Receiver<String>,
    to_agent: mpsc::Sender<String>,
    hello_given: bool,
    /// Told when the session asks for the line after the hello: `connected` has returned by then.
    listening: Option<mpsc::Sender<()>>,
}

impl LineConn for Lines {
    fn poll_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
        if self.hello_given {
            if let Some(listening) = self.listening.take() {
                let _ = listening.send(());
            }
        }
        match self.from_agent.recv_timeout(timeout) {
            Ok(l) => {
                self.hello_given = true;
                Ok(Some(l))
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(std::io::ErrorKind::BrokenPipe.into()),
        }
    }

    fn send_line(&mut self, line: &str) -> std::io::Result<()> {
        self.to_agent.send(line.to_string()).map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }
}

/// An agent connected to the app.
pub struct Agent {
    to_app: Option<mpsc::Sender<String>>,
    from_app: mpsc::Receiver<String>,
    session: Option<JoinHandle<()>>,
    calls: u64,
}

pub const AGENT: &str = "Demo Agent";

impl Agent {
    pub fn connect(f: &Fixture) -> Agent {
        Agent::connect_as(f, AGENT)
    }

    /// An agent whose client reports this name.
    pub fn connect_as(f: &Fixture, name: &str) -> Agent {
        let (to_app, from_agent) = mpsc::channel();
        let (to_agent, from_app) = mpsc::channel();
        let (listening, listens) = mpsc::channel();
        let core = f.core.clone();
        let session = std::thread::spawn(move || {
            let mut lines = Lines { from_agent, to_agent, hello_given: false, listening: Some(listening) };
            serve_session(&mut lines, &core.control, core.as_ref());
        });
        let mut agent = Agent { to_app: Some(to_app), from_app, session: Some(session), calls: 0 };
        agent.send(json!({ "type": "hello", "client": name, "client_version": "0" }));
        assert!(matches!(agent.reply(), ServerMsg::Welcome { .. }));
        // `Welcome` is sent before `connected` runs, and that asks for a frame.
        listens.recv_timeout(WAIT).expect("the session to listen again, its agent connected");
        agent
    }

    fn send(&mut self, v: Value) {
        self.to_app.as_ref().unwrap().send(v.to_string()).unwrap();
    }

    fn reply(&mut self) -> ServerMsg {
        serde_json::from_str(&self.from_app.recv_timeout(WAIT).expect("a reply from the app")).unwrap()
    }

    /// Sends a call without waiting for its result.
    pub fn call(&mut self, tool: &str, args: Value) {
        self.calls += 1;
        let id = self.calls;
        self.send(json!({ "type": "call", "id": id, "tool": tool, "args": args }));
    }

    pub fn apply(&mut self, plan: &Plan, purge_now: bool) {
        self.call("request_apply", json!({ "plan": plan.hash, "purge_now": purge_now }));
    }

    /// The result of the oldest unanswered call, or the error it got.
    pub fn result(&mut self) -> Result<Value, String> {
        match self.reply() {
            ServerMsg::Result { ok: true, result, .. } => Ok(result),
            ServerMsg::Result { error, .. } => Err(error.unwrap_or_default()),
            ServerMsg::Disconnected { reason } => Err(reason),
            other => Err(format!("{other:?}")),
        }
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        self.to_app = None;
        // A test that failed may leave a call waiting; do not hang on it.
        if !std::thread::panicking() {
            if let Some(s) = self.session.take() {
                let _ = s.join();
            }
        }
    }
}

/// A widget as a screen reader sees it.
#[derive(Clone, Debug)]
pub struct Widget {
    pub text: String,
    pub rect: egui::Rect,
    pub disabled: bool,
    pub role: egui::accesskit::Role,
    pub selected: Option<bool>,
    /// The checked state of a radio button, a switch or a button that stays pressed.
    pub checked: Option<bool>,
    pub expanded: Option<bool>,
    pub description: Option<String>,
    pub value: Option<String>,
    /// Assistive technology can press it.
    pub presses: bool,
    /// It is announced politely when it changes.
    pub live: bool,
}

/// A text as it was painted.
#[derive(Clone, Debug)]
pub struct Painted {
    /// The whole text, also when only a part of it is drawn.
    pub text: String,
    pub ink: egui::Rect,
    pub clip: egui::Rect,
    /// It ends in an ellipsis.
    pub elided: bool,
}

fn painted_texts(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Painted>) {
    match shape {
        egui::Shape::Text(t) => out.push(Painted { text: t.galley.job.text.clone(), ink: t.visual_bounding_rect(), clip, elided: t.galley.elided }),
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| painted_texts(s, clip, out)),
        _ => {}
    }
}

/// The app's window, drawn by hand.
pub struct Window {
    pub app: WdcApp,
    app_core: Arc<AppCore>,
    ctx: egui::Context,
    pub size: egui::Vec2,
    /// Physical pixels in a point, as Windows' scale.
    pub scale: f32,
    /// The largest texture the graphics card would take, when a test is about it.
    pub max_texture_side: Option<usize>,
    pub focused: bool,
    pub minimised: bool,
    time: f64,
    pub widgets: Vec<Widget>,
    /// The egui id of each of `widgets`, in the same order.
    pub ids: Vec<egui::Id>,
    /// The names of the accessibility tree, in the order it is read.
    pub read: Vec<String>,
    pub painted: Vec<Painted>,
    /// The shapes of the latest frame, for what only colour and outline say.
    pub shapes: Vec<egui::epaint::ClippedShape>,
    /// The short forms the latest frame declared, each with its whole (`kit::text::shortened`).
    pub declared: Vec<(String, String)>,
    /// The theme Windows asks for.
    pub system_theme: Option<egui::Theme>,
    pub commands: Vec<egui::ViewportCommand>,
    /// Each text a frame put on the clipboard.
    pub copied: Vec<String>,
    /// What lies over this part of the window, on the layer a tooltip is on, drawn after the app.
    pub cover: Option<egui::Rect>,
    /// A menu of the test's own, over the app: whether it is drawn, and opened by the next frame.
    menu: (bool, bool),
    /// The text of each text run of the accessibility tree.
    pub runs: Vec<String>,
}

/// The one entry of the menu of [`Window::open_menu`].
pub const MENU_ENTRY: &str = "Demo menu entry";

impl Window {
    pub fn new(f: &Fixture, width: f32, height: f32) -> Window {
        let ctx = f.core.context();
        ctx.enable_accesskit();
        Window {
            app: WdcApp::new(f.core.clone()),
            app_core: f.core.clone(),
            ctx,
            size: egui::vec2(width, height),
            scale: 1.0,
            max_texture_side: None,
            focused: true,
            minimised: false,
            time: 0.0,
            widgets: Vec::new(),
            ids: Vec::new(),
            read: Vec::new(),
            painted: Vec::new(),
            shapes: Vec::new(),
            declared: Vec::new(),
            system_theme: None,
            commands: Vec::new(),
            copied: Vec::new(),
            cover: None,
            menu: (false, false),
            runs: Vec::new(),
        }
    }

    /// The egui context the window is drawn in.
    pub fn app_context(&self) -> &egui::Context {
        &self.ctx
    }

    /// Draws one frame and says when egui wants the next one.
    pub fn frame(&mut self, events: Vec<egui::Event>) -> Duration {
        self.time += 0.1;
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.time),
            focused: self.focused,
            max_texture_side: self.max_texture_side,
            events,
            system_theme: self.system_theme,
            ..Default::default()
        };
        let view = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        view.native_pixels_per_point = Some(self.scale);
        view.focused = Some(self.focused);
        view.minimized = Some(self.minimised);
        view.occluded = Some(false);
        let app = &mut self.app;
        let cover = self.cover;
        let declared = &mut self.declared;
        let menu = self.menu;
        self.menu.1 = false;
        let out = self.ctx.run_ui(input, |ui| {
            // Before the app, as a menu of the strip is before what is under it: what is drawn
            // after it knows in the same pass that a popup is open.
            if menu.0 {
                let id = egui::Id::unique("test-menu");
                let at = egui::PopupAnchor::Position(egui::pos2(4.0, 4.0));
                egui::Popup::new(id, ui.ctx().clone(), at, ui.layer_id())
                    .open_memory(menu.1.then_some(egui::SetOpenCommand::Bool(true)))
                    .show(|ui| ui.label(MENU_ENTRY));
            }
            app.draw(ui);
            *declared = crate::ui::kit::text::declared(ui);
            if let Some(r) = cover {
                let area = egui::Area::new(egui::Id::unique("cover")).order(egui::Order::Tooltip).fixed_pos(r.min);
                area.show(ui.ctx(), |ui| ui.allocate_space(r.size()));
            }
        });
        let update = out.platform_output.accesskit_update.as_ref().expect("accesskit is on");
        (self.ids, self.widgets) = update
            .nodes
            .iter()
            // A text run repeats the text of the widget it belongs to.
            .filter(|(_, n)| n.role() != egui::accesskit::Role::TextRun)
            .filter_map(|(id, n)| {
                let text = n.label().or_else(|| n.value())?.to_string();
                let b = n.bounds()?;
                let rect = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
                // SAFETY: an id of egui's own tree, so as good as it was when egui made it.
                let id = unsafe { egui::Id::from_high_entropy_bits(id.0) };
                Some((id, Widget { text, rect, disabled: n.is_disabled(), role: n.role(), selected: n.is_selected(), checked: n.toggled().map(|t| t == egui::accesskit::Toggled::True), expanded: n.is_expanded(), description: n.description().map(str::to_string), value: n.value().map(str::to_string), presses: n.supports_action(egui::accesskit::Action::Click), live: n.live() == Some(egui::accesskit::Live::Polite) }))
            })
            .unzip();
        self.runs = update.nodes.iter().filter(|(_, n)| n.role() == egui::accesskit::Role::TextRun).filter_map(|(_, n)| n.value().map(str::to_string)).collect();
        self.read.clear();
        if let Some(tree) = &update.tree {
            let nodes: HashMap<_, _> = update.nodes.iter().map(|(id, n)| (*id, n)).collect();
            let mut next = vec![tree.root];
            while let Some(node) = next.pop().and_then(|id| nodes.get(&id)) {
                self.read.extend(node.label().or_else(|| node.value()).map(str::to_string));
                next.extend(node.children().iter().rev());
            }
        }
        self.shapes = out.shapes.clone();
        self.painted.clear();
        for clipped in &out.shapes {
            painted_texts(&clipped.shape, clipped.clip_rect, &mut self.painted);
        }
        for command in &out.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                self.copied.push(text.clone());
            }
        }
        let root = &out.viewport_output[&egui::ViewportId::ROOT];
        self.commands.extend(root.commands.iter().cloned());
        let delay = root.repaint_delay;
        out.drop_without_applying_deltas();
        delay
    }

    /// The texts painted in this frame where a line ends between a size's figure and its unit.
    pub fn parted_sizes(&self) -> Vec<String> {
        fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(t) => {
                    let rows: Vec<String> = t.galley.rows.iter().map(|r| r.text()).collect();
                    let parted = rows.windows(2).any(|w| {
                        let next = w[1].split_whitespace().next().unwrap_or_default().trim_end_matches(['.', ',']);
                        w[0].trim_end().ends_with(|c: char| c.is_ascii_digit()) && ["B", "KB", "MB", "GB", "TB"].contains(&next)
                    });
                    if parted {
                        out.push(t.galley.job.text.clone());
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        self.shapes.iter().for_each(|s| walk(&s.shape, &mut out));
        out
    }

    /// A real menu of egui opens with the next frame, and stays until egui closes it.
    pub fn open_menu(&mut self) {
        self.menu = (true, true);
    }

    /// Whether egui asks for no frame: the one it asks for when a click starts to count, at the
    /// end of the half second, is waited for, not drawn. While an approved act runs, its page asks
    /// for one frame a second, for the seconds: that one is not drawn either. Nor is the one an
    /// open assistant asks for, for when it closes by itself.
    fn still(&self, delay: Duration) -> bool {
        let running = !self.app_core.shared.lock().unwrap().approval.running.is_empty();
        delay == Duration::MAX
            || self.app.assistant_wake().is_some_and(|wake| delay + Duration::from_millis(50) >= wake && delay <= wake + Duration::from_millis(50))
            || (running && delay >= Duration::from_millis(950) && delay <= Duration::from_secs(1))
            || self
                .app_core
                .click_waits()
                .is_some_and(|wait| delay > Duration::ZERO && delay + Duration::from_millis(50) >= wait && delay <= wait + Duration::from_millis(50))
    }

    /// Draws until egui asks for no more frames. While a change of the quarantine runs it asks
    /// for one each second: those frames are not counted, and the change is waited for.
    pub fn draw(&mut self) {
        let core = self.app_core.clone();
        let changing = || {
            let s = core.shared.lock().unwrap();
            s.quarantine.busy && !s.quarantine.asking
        };
        let end = Instant::now() + WAIT;
        while changing() {
            assert!(Instant::now() < end, "gave up waiting for the change to end");
            self.frame(Vec::new());
            std::thread::sleep(Duration::from_millis(5));
        }
        for _ in 0..30 {
            let delay = self.frame(Vec::new());
            if self.still(delay) {
                return;
            }
        }
        panic!("the window never settles");
    }

    /// Draws until egui asks for no more frames, and counts them.
    pub fn frames_until_still(&mut self) -> usize {
        (1..=30)
            .find(|_| {
                let delay = self.frame(Vec::new());
                self.still(delay)
            })
            .expect("the window never settles")
    }

    /// The rows of items that open and close, top to bottom: all that expands but "Details" and
    /// the assistant's tile.
    pub fn rows(&self) -> Vec<Widget> {
        use wdc_core::i18n::Msg;
        let details = [Lang::En, Lang::PtBr].map(|l| [l.t(Msg::AppDetails), l.t(Msg::AssistOpen)]).concat();
        let mut rows: Vec<Widget> = self.widgets.iter().filter(|w| w.expanded.is_some() && !details.contains(&w.text.as_str())).cloned().collect();
        rows.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
        rows
    }

    /// Opens "Details", scrolling to it first.
    pub fn open_details(&mut self, lang: Lang) {
        self.key(egui::Key::End);
        self.click(lang.t(wdc_core::i18n::Msg::AppDetails));
        self.draw();
    }

    /// Opens the first group of what was left out, by its button.
    pub fn open_group(&mut self, lang: Lang) {
        self.key(egui::Key::End);
        let shows = lang.t(wdc_core::i18n::Msg::AppLeftOutShow);
        let button = self.widgets.iter().filter(|w| w.text.starts_with(shows)).min_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
        let name = button.unwrap_or_else(|| panic!("no group in {:#?}", self.widgets)).text.clone();
        self.click(&name);
        self.draw();
    }

    /// The widgets with exactly this text, top to bottom.
    pub fn all(&self, text: &str) -> Vec<Widget> {
        let mut found: Vec<Widget> = self.widgets.iter().filter(|w| w.text == text).cloned().collect();
        found.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
        found
    }

    pub fn find(&self, text: &str) -> Option<&Widget> {
        self.widgets.iter().find(|w| w.text == text)
    }

    pub fn widget(&self, text: &str) -> Widget {
        self.find(text).unwrap_or_else(|| panic!("no widget {text:?} in {:#?}", self.widgets)).clone()
    }

    /// The fill and outline of the box drawn exactly where the widget with this text is.
    pub fn boxed(&self, text: &str) -> (egui::Color32, egui::Color32) {
        let at = self.widget(text).rect;
        let found = self.shapes.iter().rev().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if (r.rect.min - at.min).length() < 1.0 && (r.rect.max - at.max).length() < 1.0 => {
                Some((r.fill, r.stroke.color))
            }
            _ => None,
        });
        found.unwrap_or_else(|| panic!("no box where {text:?} is"))
    }

    /// The colour the text written as `text` is drawn in.
    pub fn ink(&self, text: &str) -> egui::Color32 {
        let found = self.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == text => {
                let colour = t.galley.job.sections.first().map(|s| s.format.color);
                colour.map(|c| if c == egui::Color32::PLACEHOLDER { t.fallback_color } else { c })
            }
            _ => None,
        });
        found.unwrap_or_else(|| panic!("{text:?} is not drawn"))
    }

    /// The names of the headings on screen.
    pub fn headings(&self) -> Vec<String> {
        self.widgets.iter().filter(|w| w.role == egui::accesskit::Role::Heading).map(|w| w.text.clone()).collect()
    }

    /// Whether a text that ends in an ellipsis can be read whole: a widget's name holds it, or
    /// it was declared as a short form and one widget where it is drawn has a name that holds
    /// the declared whole.
    pub fn reachable(&self, p: &Painted) -> bool {
        let here = |whole: &str| self.widgets.iter().any(|w| w.rect.expand(1.0).contains_rect(p.ink) && w.text.contains(whole));
        self.widgets.iter().any(|w| w.text.contains(&p.text)) || self.declared.iter().any(|(short, whole)| *short == p.text && here(whole))
    }

    pub fn shows(&self, part: &str) -> bool {
        self.widgets.iter().any(|w| w.text.contains(part))
    }

    pub fn pointer(&mut self, at: egui::Pos2, pressed: bool) {
        self.frame(vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() },
        ]);
    }

    pub fn click_at(&mut self, at: egui::Pos2) {
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.pointer(at, true);
        self.pointer(at, false);
    }

    /// Lets `secs` seconds pass without drawing a frame.
    pub fn wait(&mut self, secs: f64) {
        self.time += secs;
    }

    pub fn click(&mut self, text: &str) {
        let at = self.widget(text).rect.center();
        self.click_at(at);
    }

    /// The width the notice panel's scroll bar took.
    pub fn notice_bar(&self) -> Option<f32> {
        self.app.notice_bar(&self.ctx)
    }

    pub fn focused(&self) -> Option<egui::Id> {
        self.ctx.memory(|m| m.focused())
    }

    /// Where the widget `id` was drawn last.
    pub fn rect_of(&self, id: egui::Id) -> egui::Rect {
        self.ctx.read_response(id).map_or(egui::Rect::NOTHING, |r| r.rect)
    }

    /// Presses Tab until the widget at `at` has the focus.
    pub fn tab_to(&mut self, at: egui::Pos2) -> egui::Id {
        for _ in 0..60 {
            self.key(egui::Key::Tab);
            let response = self.focused().and_then(|id| self.ctx.read_response(id));
            if let Some(r) = response.filter(|r| r.rect.contains(at)) {
                return r.id;
            }
        }
        panic!("the focus never reached {at:?}");
    }

    /// Presses Tab until the widget named `name` has the focus, wherever it scrolls to.
    pub fn tab_to_named(&mut self, name: &str) -> egui::Id {
        for _ in 0..80 {
            self.key(egui::Key::Tab);
            let Some(id) = self.focused() else { continue };
            if (self.rect_of(id).center() - self.widget(name).rect.center()).length() < 1.0 {
                return id;
            }
        }
        panic!("the focus never reached {name:?}");
    }

    /// Whether the button named `name` is painted whole where it shows.
    pub fn button_whole(&self, name: &str) -> bool {
        let at = self.widget(name).rect;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, self.size);
        self.painted.iter().any(|p| p.text == name && p.clip.intersect(screen).expand(0.5).contains_rect(at))
    }

    /// Rests the pointer on the button whose name starts with `name`, and returns it.
    pub fn hover(&mut self, name: &str) -> Widget {
        let button = self.widgets.iter().find(|w| w.text.starts_with(name)).unwrap_or_else(|| panic!("no {name}")).clone();
        for _ in 0..25 {
            self.frame(vec![egui::Event::PointerMoved(button.rect.center())]);
        }
        button
    }

    /// Where the tooltip of `button` is: its name again, below it.
    pub fn tooltip(&self, button: &Widget) -> egui::Rect {
        let below = |w: &&Widget| w.text == button.text && w.rect.top() > button.rect.bottom() - 1.0;
        self.widgets.iter().find(below).unwrap_or_else(|| panic!("no tooltip of {}: {:#?}", button.text, self.widgets)).rect
    }

    pub fn key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            self.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }]);
        }
        self.draw();
    }
}

/// A name from outside that holds a direction override, told apart by `tag`.
pub fn hostile(tag: &str) -> String {
    format!("demo-{tag}\u{202e}x")
}

/// Each of these hostile names is on screen with its override written as a code, and nothing on
/// screen holds the override itself.
pub fn shows_and_never_obeys(window: &Window, tags: &[&str]) {
    let raw: Vec<&Widget> = window.widgets.iter().filter(|w| w.text.contains('\u{202e}')).collect();
    assert!(raw.is_empty(), "{raw:?}");
    let painted: Vec<&Painted> = window.painted.iter().filter(|p| p.text.contains('\u{202e}')).collect();
    assert!(painted.is_empty(), "{painted:?}");
    for tag in tags {
        let shown = format!("demo-{tag}<U+202E>x");
        assert!(window.shows(&shown), "{tag}: {:#?}", window.widgets);
    }
}
