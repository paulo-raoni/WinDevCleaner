//! The agent link: the human's controls over the agent, and what each of its events does.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde_json::Value;

use wdc_core::activity::{Status, What};
use wdc_core::i18n::Msg;
use wdc_core::link::AgentHandler;
use wdc_core::tools;

use super::AppCore;

#[derive(Default)]
pub struct State {
    /// The id of the activity entry that is open on the screen.
    pub open: Option<u64>,
}

impl AppCore {
    pub fn pause_agent(&self) {
        if let Some(client) = self.control.state().client {
            // Under the conversation's lock: no ask gives a message once this has returned.
            let talk = self.talk_lock();
            self.control.pause();
            drop(talk);
            self.log.push(&client, What::Paused, Status::Info);
        }
        self.ctx.request_repaint();
    }

    pub(crate) fn resume_agent(&self) {
        if let Some(client) = self.control.state().client {
            self.control.resume();
            self.log.push(&client, What::Resumed, Status::Info);
        }
        self.ctx.request_repaint();
    }

    pub fn disconnect_agent(&self) {
        self.control.disconnect();
        self.ctx.request_repaint();
    }

    pub(crate) fn allow_agents(&self) {
        self.control.allow();
        self.ctx.request_repaint();
    }
}

/// Short display of a call's target.
fn call_target(tool: &str, args: &Value) -> String {
    match tool {
        tools::SCAN => tools::parse_scan_args(args).map(|a| a.target).unwrap_or_default(),
        tools::TREE => args.get("path").and_then(Value::as_str).unwrap_or_default().to_string(),
        // A reply's words are never in the log.
        tools::DIFF | tools::SYSTEM_ITEMS | tools::PROGRAMS | tools::REPLY => String::new(),
        tools::EXPLAIN => args.get("path").and_then(Value::as_str).unwrap_or_default().to_string(),
        tools::REQUEST_APPLY => args.get("plan").and_then(Value::as_str).unwrap_or_default().to_string(),
        _ => String::new(),
    }
}

impl AgentHandler for AppCore {
    fn connected(&self, client: &str) {
        self.talk_connected(client);
        self.log.push(client, What::Connected, Status::Info);
        self.ctx.request_repaint();
    }

    fn disconnected(&self, client: &str, reason: &str) {
        self.talk_disconnected();
        self.log.push(client, What::Disconnected { reason: reason.to_string() }, Status::Info);
        self.ctx.request_repaint();
    }

    #[allow(unused_mut, unused_assignments)]
    fn call_started(&self, client: &str, tool: &str, args: &Value, waiting: bool) -> u64 {
        let status = if waiting { Status::Waiting } else { Status::Running };
        let mut entry = 0;
        // Every agent call is shown on the Agent screen as it happens.
        // GUARD-BEGIN(activity-mirror)
        entry = self.log.push(client, What::Call { tool: tool.to_string(), target: call_target(tool, args) }, status);
        // GUARD-END(activity-mirror)
        self.talk_call_started(tool, entry);
        self.ctx.request_repaint();
        entry
    }

    fn call_resumed(&self, entry: u64) {
        self.log.update(entry, Status::Running, None, None);
        self.ctx.request_repaint();
    }

    fn call(&self, tool: &str, args: &Value, cancel: &AtomicBool) -> Result<Value, String> {
        match tool {
            tools::SCAN => self.agent_scan(args, cancel),
            tools::TREE => self.agent_tree(args),
            tools::DIFF => self.agent_diff(args),
            tools::SYSTEM_ITEMS => self.agent_system_items(),
            tools::PROGRAMS => self.agent_programs(),
            tools::EXPLAIN => self.agent_explain(args),
            tools::PLAN => self.agent_plan(args),
            tools::QUARANTINE => self.agent_quarantine(),
            tools::REQUEST_APPLY => self.agent_request_apply(args, cancel),
            tools::REPLY => self.agent_reply(args, cancel),
            other => Err(format!("unknown tool `{other}`")),
        }
    }

    fn call_finished(&self, entry: u64, result: &Result<Value, String>) {
        let lang = self.lang();
        // A reply's entry says no more than its name; its words are in the conversation only.
        if self.talk_call_finished(entry) {
            match result {
                Ok(_) => self.log.update(entry, Status::Done, None, None),
                Err(e) => self.log.update(entry, Status::Failed, Some(e.clone()), None),
            }
            self.ctx.request_repaint();
            return;
        }
        match result {
            Ok(v) => {
                let totals = tools::scan_totals(v);
                let text = if let Some(bytes) = totals.get("bytes_on_disk").and_then(Value::as_u64) {
                    let files = totals.get("files").and_then(Value::as_u64).unwrap_or(0);
                    lang.fmt(
                        Msg::AppActScanResult,
                        &[("size", &wdc_core::fmt::bytes(lang, bytes)), ("files", &wdc_core::fmt::count(lang, files))],
                    )
                } else if let Some(freed) = v.get("expected_freed_bytes").and_then(Value::as_u64) {
                    lang.fmt(Msg::ExplainFreed, &[("size", &wdc_core::fmt::bytes(lang, freed))])
                } else if let Some(delta) = v.get("delta_bytes").and_then(Value::as_i64) {
                    wdc_core::fmt::signed(lang, delta)
                } else if let Some(status) = v.get("status").and_then(Value::as_str) {
                    status.to_string()
                } else if let Some(bytes) = v.get("total_bytes").and_then(Value::as_u64) {
                    wdc_core::fmt::bytes(lang, bytes)
                } else if let Some(bytes) = v.get("bytes_on_disk").and_then(Value::as_u64) {
                    wdc_core::fmt::bytes(lang, bytes)
                } else if let (Some(n), Some(left)) = (v.get("count").and_then(Value::as_u64), v.get("leftovers").and_then(Value::as_array)) {
                    lang.fmt(Msg::AppActProgramsResult, &[("n", &n.to_string()), ("left", &left.len().to_string())])
                } else {
                    String::new()
                };
                let data = if !totals.is_null() {
                    Some(serde_json::json!({ "totals": totals }))
                } else if v.get("expected_freed_bytes").is_some() {
                    Some(serde_json::json!({
                        "expected_freed_bytes": v["expected_freed_bytes"],
                        "rule": v["rule"]["id"],
                        "actionable": v["actionable"],
                    }))
                } else if v.get("delta_bytes").is_some() {
                    Some(serde_json::json!({
                        "delta_bytes": v["delta_bytes"],
                        "changes": v["dirs"].as_array().map(|a| a.len()).unwrap_or(0),
                    }))
                } else if v.get("status").is_some() {
                    Some(serde_json::json!({ "status": v["status"], "changed": v["changed"] }))
                } else if v.get("total_bytes").is_some() {
                    Some(serde_json::json!({ "total_bytes": v["total_bytes"] }))
                } else if v.get("leftovers").is_some() {
                    Some(serde_json::json!({
                        "count": v["count"],
                        "reported_bytes_total": v["reported_bytes_total"],
                        "leftovers": v["leftovers"].as_array().map(|a| a.len()).unwrap_or(0),
                    }))
                } else {
                    None
                };
                self.log.update(entry, Status::Done, Some(text), data);
            }
            Err(e) => self.log.update(entry, Status::Failed, Some(e.clone()), None),
        }
        self.ctx.request_repaint();
    }

    fn wait_asked(&self, args: &Value) -> Result<Value, String> {
        self.talk_wait_asked(args)
    }

    fn wait_not_given(&self) {
        self.talk_wait_not_given();
    }

    fn idle(&self) {
        self.talk_idle();
    }
}

/// Opens the agent link (Windows named pipe). The app works without it; the window shows
/// why agents cannot connect.
pub(crate) fn start_agent_link(app: &Arc<AppCore>) {
    #[cfg(windows)]
    {
        let handler: Arc<dyn AgentHandler> = app.clone();
        if let Err(e) = wdc_core::link::pipe::listen(app.control.clone(), handler) {
            app.shared.lock().unwrap().link_error = Some(e.to_string());
        }
    }
    #[cfg(not(windows))]
    {
        app.shared.lock().unwrap().link_error = Some("the agent link needs Windows".into());
    }
}
