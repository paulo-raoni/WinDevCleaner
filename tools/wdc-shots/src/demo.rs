//! Demonstration data, all fictional. Fills the public fields of the app's own `Shared` state.
//! It never calls the approval function, so no one waits for the answer: Approve and Reject on
//! an injected card do nothing (`AppCore::send_decision` finds no receiver).
use crate::core::{AppCore, Approval, Loaded, View};
use eframe::egui;
use std::any::Any;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::Duration;
use wdc_core::diff::{Change, Diff, DirChange, FileChange, Side};
use wdc_core::explain::{Explanation, HardLinked, ManualSteps, RuleInfo};
use wdc_core::i18n::Lang;
use wdc_core::link::{self, AgentHandler, LineConn};
use wdc_core::plan::{Draft, Plan, PlanItem};
use wdc_core::programs::{Field, Leftover, Program, Report, Scope, View as RegView};
use wdc_core::quarantine::Entry;
use wdc_core::rules::{Class, CondResult, Condition, Found, RuleSet};
use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};
use wdc_core::system::{Kind, Status, SystemItem};

pub const STATES: [&str; 9] = [
    "empty",
    "space",
    "plan",
    "approval",
    "growth",
    "system",
    "programs",
    "explain",
    "quarantine",
];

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

fn growth() -> Diff {
    let side = |day: u64, bytes: u64| Side {
        snapshot: format!("demo-{day}.json"),
        created: wdc_core::time::rfc3339((T0 + day * 86_400) * 1000),
        bytes_on_disk: bytes,
        files: 412_345,
    };
    let dir = |path: &str, change: Change, old: u64, new: u64| DirChange {
        path: path.into(),
        change,
        old_bytes: old,
        new_bytes: new,
        delta_bytes: new as i64 - old as i64,
        old_files: 10,
        new_files: 20,
        rule: None,
        unknown: true,
    };
    Diff {
        from: side(0, 55 * GIB),
        to: side(7, 61 * GIB),
        roots: vec![r"C:\Users\demo".into()],
        delta_bytes: 6 * GIB as i64,
        dirs: vec![
            dir(
                r"C:\Users\demo\demo-projects\new-app",
                Change::New,
                0,
                4 * GIB,
            ),
            dir(
                r"C:\Users\demo\.cargo\registry",
                Change::Grown,
                GIB,
                4 * GIB,
            ),
            dir(
                r"C:\Users\demo\.vscode\extensions",
                Change::Shrunk,
                3 * GIB,
                2 * GIB,
            ),
            dir(
                r"C:\Users\demo\demo-projects\old-app",
                Change::Removed,
                700 * MIB,
                0,
            ),
        ],
        files: vec![FileChange {
            path: r"C:\Users\demo\Videos\demo-capture.mkv".into(),
            change: Change::New,
            old_bytes: 0,
            new_bytes: 2 * GIB,
            delta_bytes: 2 * GIB as i64,
        }],
        more: 12,
        min_bytes: MIB,
    }
}

fn system_items() -> Vec<SystemItem> {
    let item = |kind: Kind, path: Option<&str>, bytes: Option<u64>, status: Status| SystemItem {
        kind,
        name: format!("Demo {kind:?}"),
        path: path.map(Into::into),
        bytes,
        items: Some(3),
        status,
        managed_by: "demo".into(),
        note: None,
    };
    vec![
        item(Kind::RecycleBin, None, Some(3 * GIB), Status::Measured),
        item(
            Kind::PageFile,
            Some(r"C:\demo-pagefile.sys"),
            Some(8 * GIB),
            Status::Measured,
        ),
        item(
            Kind::HibernationFile,
            Some(r"C:\demo-hiberfil.sys"),
            Some(0),
            Status::Absent,
        ),
        item(
            Kind::ErrorReports,
            Some(r"C:\ProgramData\Demo\WER"),
            Some(210 * MIB),
            Status::PartialNeedsAdmin,
        ),
        item(
            Kind::MemoryDumps,
            Some(r"C:\Windows\demo.dmp"),
            None,
            Status::NeedsAdmin,
        ),
    ]
}

fn programs() -> Report {
    let program = |name: &str, scope: Scope, size: Option<u64>| Program {
        key_name: name.into(),
        scope,
        view: RegView::X64,
        name: name.into(),
        publisher: Some("Demo Publisher".into()),
        version: Some("1.2.3".into()),
        install_date: Some("2030-01-02".into()),
        reported_size_bytes: size,
        install_location: None,
        uninstall_command: None,
        quiet_uninstall_command: None,
    };
    let mut editor = program("Demo Editor", Scope::User, Some(640 * MIB));
    editor.uninstall_command = Some(r#""C:\Users\demo\Demo Editor\uninstall.exe""#.into());
    editor.quiet_uninstall_command = Some(r#""C:\Users\demo\Demo Editor\uninstall.exe" /S"#.into());
    Report {
        programs: vec![editor, program("Demo Driver", Scope::Machine, None)],
        leftovers: vec![Leftover {
            folder: r"C:\Users\demo\AppData\Local\Demo Player".into(),
            program: "Demo Player".into(),
            publisher: Some("Demo Publisher".into()),
            matched: Field::Name,
            class: Class::InstallLeftover,
            candidate: true,
            actionable: false,
            explain: r#"wdc explain "C:\Users\demo\AppData\Local\Demo Player""#.into(),
            note: "demo".into(),
        }],
        first_look: false,
        leftovers_checked: true,
        // Above 0 the view shows a note INSTEAD of the leftovers.
        unreadable: 0,
        errors: vec!["demo key: access denied".into()],
    }
}

fn explanation() -> Explanation {
    let rule = RuleSet::built_in()
        .rules
        .into_iter()
        .find(|r| r.id == "uv-cache")
        .unwrap();
    let cond = |condition: Condition, passed: bool, found: Found| CondResult {
        condition,
        passed,
        found,
        detail: "demo".into(),
    };
    let item = r"C:\Users\demo\AppData\Local\uv\cache";
    let inside = format!(r"{item}\demo.whl");
    let outside = r"C:\Users\demo\demo-projects\demo.whl".to_string();
    Explanation {
        path: item.into(),
        exists: true,
        kind: "folder",
        final_path: Some(item.into()),
        item: item.into(),
        bytes_on_disk: GIB + 87 * MIB,
        logical_bytes: GIB + 87 * MIB,
        files: 1200,
        errors: 2,
        complete: false,
        first_error_kind: Some("access-denied"),
        expected_freed_bytes: GIB,
        hard_links: vec![HardLinked {
            path: inside.clone(),
            bytes_on_disk: 87 * MIB,
            links: 2,
            names: vec![inside, outside.clone()],
            names_outside: vec![outside],
        }],
        large_files: vec![],
        rule: Some(RuleInfo {
            id: rule.id.clone(),
            title: rule.title.clone(),
            class: rule.class,
            action: rule.action,
            origin: rule.origin.clone(),
            evidence: rule.evidence.clone(),
            source: rule.source.clone(),
            cost: rule.cost.clone(),
            instructions: rule.instructions.clone(),
            last_verified: rule.last_verified.clone(),
            full: rule,
        }),
        unknown: false,
        match_conditions: vec![cond(
            Condition::ProcessNotRunning {
                names: vec!["uv.exe".into()],
            },
            true,
            Found::NotRunning {
                names: vec!["uv.exe".into()],
            },
        )],
        require_conditions: vec![cond(
            Condition::OlderThan { days: 30 },
            false,
            Found::Age { days: 2, needs: 30 },
        )],
        running_owners: vec![],
        act_scope: Default::default(),
        actionable: true,
        why_not: vec![],
        manual: Some(ManualSteps::Remove {
            command: r"Remove-Item C:\Users\demo\demo-folder".into(),
            parent: r"C:\Users\demo".into(),
        }),
        manual_steps: None,
    }
}

fn quarantine() -> Vec<Entry> {
    let now = wdc_core::time::now_unix_ms() / 1000;
    let entry = |n: u32, original: &str, rule: &str, class: Class, bytes: u64, days: u64| Entry {
        id: format!("0000demo-{n}"),
        plan_hash: "0000demo".into(),
        original: original.into(),
        stored: format!(r"C:\Users\demo\AppData\Local\WinDevCleaner\quarantine\demo\q\{n}"),
        file_id: "0:0".into(),
        is_dir: true,
        rule_id: rule.into(),
        class,
        bytes_on_disk: bytes,
        expected_freed_bytes: bytes,
        // Half a day from the next change of the age the view shows.
        moved_at: now - days * 86_400 - 43_200,
        explained: true,
    };
    vec![
        entry(
            1,
            r"C:\Users\demo\AppData\Local\pip\Cache",
            "pip-cache",
            Class::RegenerableCache,
            2 * GIB,
            3,
        ),
        entry(
            2,
            r"C:\Users\demo\AppData\Local\uv\cache",
            "uv-cache",
            Class::RegenerableCache,
            GIB,
            12,
        ),
    ]
}

/// The temporary data folder of this process.
fn dir() -> PathBuf {
    std::env::temp_dir().join(format!("wdc-demo-{}", std::process::id()))
}

/// Removes the temporary data folder of this process.
pub fn clean() {
    let _ = std::fs::remove_dir_all(dir());
}

/// Removes the temporary data folder when dropped, so also when drawing panics.
pub struct Cleanup;

impl Drop for Cleanup {
    fn drop(&mut self) {
        clean();
    }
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
    match state {
        "growth" => {
            s.view = View::Growth;
            s.diff = Some(Ok(Arc::new(growth())));
        }
        "system" => {
            s.view = View::System;
            s.system = Some(Arc::new(system_items()));
        }
        "programs" => {
            s.view = View::Programs;
            s.programs = Some(Arc::new(programs()));
        }
        "explain" => {
            s.view = View::Explain;
            s.explanation = Some(Arc::new(explanation()));
        }
        "quarantine" => {
            s.view = View::Quarantine;
            s.quarantine = Some(Arc::new(quarantine()));
            s.last_change = Some("Demo: 1 item restored.".into());
        }
        _ => {}
    }
    drop(s);
    (app, keep)
}
