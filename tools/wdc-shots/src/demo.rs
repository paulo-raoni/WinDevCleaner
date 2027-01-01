//! Fictional demonstration data and the helpers more than one screen uses. Nothing here fills
//! the app's shared state: the state files do that.

use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use eframe::egui::Color32;
use wdc_app::platform::SystemColors;

use wdc_core::activity::{Status, What};
use wdc_core::link::{self, AgentHandler, LineConn, LinkControl};
use wdc_core::plan::{Plan, PlanItem};
use wdc_core::quarantine::Entry;
use wdc_core::rules::Class;
use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};

use crate::core::{AppCore, Loaded};

pub const GIB: u64 = 1 << 30;
pub const MIB: u64 = 1 << 20;
/// 2030-01-02 03:04:05 UTC: visibly not a real date.
pub const T0: u64 = 1_893_553_445;
pub const AGENT: &str = "Demo Agent";
pub const HOME: &str = r"C:\Users\demo";

/// A scanned tree under [`HOME`], built node by node.
pub struct Tree(pub Vec<DirNode>);

impl Tree {
    /// The demonstration tree. Node 0 is the home folder.
    pub fn new() -> Tree {
        let mut t = Tree(Vec::new());
        let home = t.add(HOME, NO_PARENT, 61 * GIB, 412_345);
        let app_data = t.add("AppData", home, 38 * GIB, 301_222);
        t.add("Local", app_data, 27 * GIB, 210_001);
        t.add("Roaming", app_data, 11 * GIB, 91_221);
        t.add("demo-projects", home, 14 * GIB, 98_000);
        t.add(".cargo", home, 5 * GIB, 11_002);
        t.add(".vscode", home, 3 * GIB, 2_100);
        t.add("Saved Games", home, 900 * MIB, 21);
        t
    }

    pub fn add(&mut self, name: &str, parent: u32, bytes: u64, files: u64) -> u32 {
        let depth = if parent == NO_PARENT { 0 } else { self.0[parent as usize].depth + 1 };
        self.0.push(DirNode { name: name.into(), parent, depth, bytes, files, own_bytes: 0, own_files: 0 });
        self.0.len() as u32 - 1
    }

    /// The node with this name.
    pub fn node(&self, name: &str) -> u32 {
        self.0.iter().position(|d| d.name == name).expect("a demo folder") as u32
    }

    /// The scan report, with `more_roots` after the home folder, ready for the tree view.
    pub fn loaded(self, more_roots: Vec<RootReport>) -> Loaded {
        let home = RootReport { path: HOME.into(), node: Some(0), bytes_on_disk: 61 * GIB, files: 412_345, is_link: false, error: None };
        let report = ScanReport {
            started_unix_ms: T0 * 1000,
            duration_ms: 12_300,
            roots: std::iter::once(home).chain(more_roots).collect(),
            totals: Totals { bytes_on_disk: 61 * GIB, files: 412_345, dirs: 38_201, ..Default::default() },
            dirs: self.0,
            top_files: vec![],
            links: vec![],
            errors: vec![],
            excluded: vec![],
            cancelled: false,
            large_files: vec![],
        };
        let children = report.children_index();
        Loaded { report: Arc::new(report), children: Arc::new(children), real: Default::default() }
    }
}

/// The demonstration scan, as loaded.
pub fn loaded() -> Loaded {
    Tree::new().loaded(vec![])
}

pub fn plan_item(path: &str, rule: &str, title: &str, bytes: u64) -> PlanItem {
    PlanItem {
        path: path.into(),
        file_id: "0:0".into(),
        is_dir: true,
        large_files: vec![],
        rule_id: rule.into(),
        rule_title: title.into(),
        class: Class::RegenerableCache,
        bytes_on_disk: bytes,
        expected_freed_bytes: bytes,
        files: 1200,
        measured_at: T0,
    }
}

/// A plan of three items, one of them by a rule the built-in set does not have.
pub fn plan() -> Plan {
    Plan::new(
        vec![
            plan_item(r"C:\Users\demo\AppData\Local\pip\Cache", "pip-cache", "pip download and wheel cache", 2 * GIB + 310 * MIB),
            plan_item(r"C:\Users\demo\AppData\Local\uv\cache", "uv-cache", "uv cache", GIB + 87 * MIB),
            plan_item(r"C:\Users\demo\demo-projects\build-output", "demo-unknown-rule", "Demo build output", 412 * MIB),
        ],
        T0,
    )
}

/// A plan of `n` items with invented names, by a rule that has evidence and cost.
pub fn long_plan(n: usize) -> Plan {
    let item = |i: usize| {
        let path = format!(r"{HOME}\AppData\Roaming\Code\demo-cache-with-a-rather-long-name-{i:02}");
        plan_item(&path, "vscode-caches", "VS Code caches", 64 * MIB)
    };
    Plan::new((1..=n).map(item).collect(), T0)
}

/// Several items of one rule, and of those of which there are many on a disk.
pub fn many_plan() -> Plan {
    let item = |path: &str, rule: &str, bytes| plan_item(&format!(r"{HOME}\{path}"), rule, rule, bytes);
    Plan::new(
        vec![
            item(r"AppData\Local\ms-playwright\chromium-1148", "playwright-browsers", 540 * MIB),
            item(r"AppData\Local\ms-playwright\firefox-1466", "playwright-browsers", 310 * MIB),
            item(r"AppData\Local\Microsoft\Edge\User Data\Default\Cache", "edge-cache", 870 * MIB),
            item(r"AppData\Local\Microsoft\Edge\User Data\Profile 1\Cache", "edge-cache", 214 * MIB),
            item(r"AppData\Local\Temp\demo-installer-7f3a9c2e-with-a-name-that-goes-on-and-on-to-the-end", "temp-old", 95 * MIB),
            item(r".vscode\extensions\demo-publisher.demo-extension-with-a-long-name-1.0.0-win32-x64", "vscode-obsolete-extension", 41 * MIB),
        ],
        T0,
    )
}

/// A group of two folders, single items, an old temporary folder and an item of an unknown rule.
pub fn mixed_plan() -> Plan {
    let item = |path: &str, rule: &str, bytes| plan_item(&format!(r"{HOME}\{path}"), rule, rule, bytes);
    Plan::new(
        vec![
            item(r"AppData\Local\ms-playwright\chromium-1148", "playwright-browsers", 540 * MIB),
            item(r"AppData\Local\pip\Cache", "pip-cache", 2 * GIB + 310 * MIB),
            item(r"AppData\Local\ms-playwright\firefox-1466", "playwright-browsers", 310 * MIB),
            item(r"AppData\Local\Temp\demo-installer-7f3a9c2e", "temp-old", 95 * MIB),
            item(r"demo-projects\build-output", "demo-unknown-rule", 412 * MIB),
        ],
        T0,
    )
}

/// A deletion's plan with twelve old temporary items among others.
pub fn temp_plan() -> Plan {
    let item = |path: String, rule: &str, bytes| plan_item(&format!(r"{HOME}\{path}"), rule, rule, bytes);
    let mut items = vec![item(r"AppData\Local\pip\Cache".into(), "pip-cache", 2 * GIB + 310 * MIB)];
    let names = [
        "demo-installer-7f3a9c2e", "demo-build-0412", "demo-unpack-a81f", "demo-setup-with-a-name-that-goes-on-and-on-to-the-very-end-2030",
        "demo-logs", "demo-render-cache", "demo-update-9921", "demo-extract-3b7d", "demo-session-55", "demo-report-export",
        "demo-crash-dump-17", "demo-scratch",
    ];
    items.extend(names.iter().zip(1u64..).map(|(name, n)| item(format!(r"AppData\Local\Temp\{name}"), "temp-old", n * 17 * MIB)));
    items.push(item(r"AppData\Roaming\Code\CachedData".into(), "vscode-caches", 412 * MIB));
    Plan::new(items, T0)
}

/// An item no act touches, one of a rule this version does not have and one that moves.
pub fn untouched_plan() -> Plan {
    let item = |path: &str, rule: &str, bytes| plan_item(&format!(r"{HOME}\{path}"), rule, rule, bytes);
    Plan::new(
        vec![
            item(r"AppData\Roaming\Claude", "claude-desktop-data", 3 * GIB),
            item(r"demo-projects\build-output", "demo-unknown-rule", 412 * MIB),
            item(r"AppData\Roaming\Code\CachedData", "vscode-caches", 264 * MIB),
        ],
        T0,
    )
}

/// Windows' "High contrast black" colours.
pub fn high_contrast_black() -> SystemColors {
    SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::from_rgb(0xff, 0xff, 0x00),
        gray_text: Color32::from_rgb(0x3f, 0xf2, 0x3f),
    }
}

/// What a quarantine holds, as the ring shows it.
pub fn held() -> Vec<Entry> {
    let entry = |n: u32, bytes| Entry {
        id: format!("demo-{n}"),
        plan_hash: String::new(),
        original: format!(r"{HOME}\AppData\Local\demo-held-{n}"),
        stored: format!(r"C:\demo-quarantine\{n}"),
        file_id: "0:0".into(),
        is_dir: true,
        rule_id: "pip-cache".into(),
        class: Class::RegenerableCache,
        bytes_on_disk: bytes,
        expected_freed_bytes: bytes,
        moved_at: T0,
        explained: true,
    };
    vec![entry(1, 9 * GIB), entry(2, 3 * GIB)]
}

/// Waits, for a limited time, for something a worker thread does.
pub fn wait(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// An in-memory line connection, so [`AGENT`] connects through the product's own protocol on
/// any system, with no pipe or socket.
struct Line(mpsc::Receiver<String>, mpsc::Sender<String>);

impl LineConn for Line {
    fn poll_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
        match self.0.recv_timeout(timeout) {
            Ok(line) => Ok(Some(line)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(std::io::ErrorKind::UnexpectedEof.into()),
        }
    }
    fn send_line(&mut self, line: &str) -> std::io::Result<()> {
        self.1.send(line.to_string()).map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }
}

/// The connected demonstration agent. It leaves when dropped.
pub struct Agent {
    client: link::Client<Box<dyn LineConn>>,
    control: Arc<LinkControl>,
}

impl Drop for Agent {
    fn drop(&mut self) {
        self.client.bye();
        let control = self.control.clone();
        if !std::thread::panicking() {
            wait("the agent to leave", || control.state().client.is_none());
        }
    }
}

/// Connects [`AGENT`] to the app and waits until the app has logged it.
pub fn connect_agent(app: &Arc<AppCore>) -> Agent {
    connect_agent_as(app, AGENT)
}

/// Connects a demonstration agent of this name, and waits until the app has logged this very
/// connection: an earlier agent's line says nothing of it.
pub fn connect_agent_as(app: &Arc<AppCore>, name: &str) -> Agent {
    let connections = || app.log.entries().iter().filter(|e| e.what == What::Connected).count();
    let before = connections();
    let ((to_app, from_agent), (to_agent, from_app)) = (mpsc::channel(), mpsc::channel());
    let mut server = Line(from_agent, to_agent);
    let (control, handler) = (app.control.clone(), app.clone() as Arc<dyn AgentHandler>);
    std::thread::spawn(move || link::serve_session(&mut server, &control, handler.as_ref()));
    let conn: Box<dyn LineConn> = Box::new(Line(from_app, to_app));
    let client = link::Client::handshake(conn, name).expect("the app welcomes the demo agent");
    wait("the connection in the log", || connections() > before);
    Agent { client, control: app.control.clone() }
}

/// An activity line saying that what the window shows is demonstration data, for the states
/// whose screen has no demo path or name of its own.
pub fn mark(app: &AppCore) {
    app.log.push(AGENT, What::Connected, Status::Info);
    app.log.push(AGENT, What::Disconnected { reason: "demonstration data".into() }, Status::Info);
}
