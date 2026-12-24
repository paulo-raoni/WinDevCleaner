//! Demonstration data, all fictional. Fills the public fields of the app's own `Shared` state.
//! It never calls the approval function, so no one waits for the answer: Approve and Reject on
//! an injected card do nothing (`AppCore::send_decision` finds no receiver).
use crate::core::{AppCore, Approval, Loaded, View};
use eframe::egui;
use std::any::Any;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::Duration;
use wdc_core::i18n::Lang;
use wdc_core::link::{self, AgentHandler, LineConn};
use wdc_core::plan::{Draft, Plan, PlanItem};
use wdc_core::rules::Class;
use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};

pub const STATES: [&str; 4] = ["empty", "space", "plan", "approval"];

const GIB: u64 = 1 << 30;
const MIB: u64 = 1 << 20;
/// 2030-01-02 03:04:05 UTC: visibly not a real date.
const T0: u64 = 1_893_553_445;

/// An in-memory line connection, so "Demo Agent" connects through the product's own protocol
/// on any system, with no pipe or socket.
struct Line(mpsc::Receiver<String>, mpsc::Sender<String>);

impl LineConn for Line {
    fn poll_line(&mut self, wait: Duration) -> std::io::Result<Option<String>> {
        match self.0.recv_timeout(wait) {
            Ok(l) => Ok(Some(l)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err(std::io::ErrorKind::UnexpectedEof.into())
            }
        }
    }

    fn send_line(&mut self, line: &str) -> std::io::Result<()> {
        self.1
            .send(line.to_string())
            .map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }
}

/// An open connection. Dropping it closes it and waits for the app to finish with it: the app
/// logs the disconnection, and that must happen before the temporary folder is removed.
struct Connection<T> {
    client: Option<T>,
    server: Option<std::thread::JoinHandle<()>>,
}

impl<T> Drop for Connection<T> {
    fn drop(&mut self) {
        self.client = None;
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
    }
}

/// Connects "Demo Agent". The returned value keeps the connection open.
fn connect_agent(app: &Arc<AppCore>) -> Box<dyn Any> {
    let ((to_app, from_agent), (to_agent, from_app)) = (mpsc::channel(), mpsc::channel());
    let mut server = Line(from_agent, to_agent);
    let (control, handler) = (app.control.clone(), app.clone() as Arc<dyn AgentHandler>);
    let server = std::thread::spawn(move || {
        link::serve_session(&mut server, &control, handler.as_ref());
    });
    let client = link::Client::handshake(Line(from_app, to_app), "Demo Agent").unwrap();
    while app.log.entries().is_empty() {
        std::thread::sleep(Duration::from_millis(2));
    }
    Box::new(Connection {
        client: Some(client),
        server: Some(server),
    })
}

fn item(path: &str, rule: &str, title: &str, bytes: u64) -> PlanItem {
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

fn plan() -> Plan {
    Plan::new(
        vec![
            item(
                r"C:\Users\demo\AppData\Local\pip\Cache",
                "pip-cache",
                "pip download and wheel cache",
                2 * GIB + 310 * MIB,
            ),
            item(
                r"C:\Users\demo\AppData\Local\uv\cache",
                "uv-cache",
                "uv cache",
                GIB + 87 * MIB,
            ),
            item(
                r"C:\Users\demo\AppData\Local\ms-playwright\chromium-0000",
                "playwright-browsers",
                "Playwright downloaded browser",
                412 * MIB,
            ),
        ],
        T0,
    )
}

fn report() -> ScanReport {
    let mut dirs: Vec<DirNode> = vec![];
    let mut add = |name: &str, parent: u32, depth: u16, bytes: u64, files: u64| {
        dirs.push(DirNode {
            name: name.into(),
            parent,
            depth,
            bytes,
            files,
            own_bytes: 0,
            own_files: 0,
        });
        dirs.len() as u32 - 1
    };
    let r = add(r"C:\Users\demo", NO_PARENT, 0, 61 * GIB, 412_345);
    let local = add("AppData", r, 1, 38 * GIB, 301_222);
    for (n, b, f) in [("Local", 27 * GIB, 210_001), ("Roaming", 11 * GIB, 91_221)] {
        add(n, local, 2, b, f);
    }
    for (n, b, f) in [
        ("demo-projects", 14 * GIB, 98_000),
        (".cargo", 5 * GIB, 11_002),
        (".vscode", 3 * GIB, 2_100),
        ("Saved Games", 900 * MIB, 21),
    ] {
        add(n, r, 1, b, f);
    }
    ScanReport {
        started_unix_ms: T0 * 1000,
        duration_ms: 12_300,
        roots: vec![RootReport {
            path: r"C:\Users\demo".into(),
            node: Some(0),
            bytes_on_disk: 61 * GIB,
            files: 412_345,
            is_link: false,
            error: None,
        }],
        totals: Totals {
            bytes_on_disk: 61 * GIB,
            files: 412_345,
            dirs: 38_201,
            ..Default::default()
        },
        dirs,
        top_files: vec![],
        links: vec![],
        errors: vec![],
        excluded: vec![],
        cancelled: false,
        large_files: vec![],
    }
}

/// The temporary data folder of this process.
fn dir() -> PathBuf {
    std::env::temp_dir().join(format!("wdc-demo-{}", std::process::id()))
}

/// Removes the temporary data folder of this process.
pub fn clean() {
    let _ = std::fs::remove_dir_all(dir());
}

/// The app's state for one of [`STATES`], and what must be kept alive while it is drawn.
pub fn app(ctx: egui::Context, lang: Lang, state: &str) -> (Arc<AppCore>, Option<Box<dyn Any>>) {
    let dir = dir();
    std::fs::create_dir_all(&dir).unwrap();
    let app = Arc::new(AppCore::new(ctx, dir, lang));
    let keep = (state == "approval").then(|| connect_agent(&app));
    let mut s = app.shared.lock().unwrap();
    if state != "empty" {
        let rep = report();
        let children = rep.children_index();
        s.loaded = Some(Loaded {
            report: Arc::new(rep),
            children: Arc::new(children),
        });
    }
    if state == "plan" || state == "approval" {
        s.view = View::Plan;
        s.draft = Some(Ok(Arc::new(Draft {
            plan: plan(),
            not_included: vec![],
        })));
    }
    if state == "approval" {
        s.approval = Some(Approval {
            plan: Arc::new(plan()),
            purge_now: false,
            agent: Some("Demo Agent".into()),
            hello: true,
            busy: false,
            error: None,
        });
    }
    drop(s);
    (app, keep)
}
