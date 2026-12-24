//! "Quarantine": what is held, restore and purge.

use std::sync::Arc;

use serde_json::Value;

use wdc_core::i18n::Msg;
use wdc_core::presence::{self, Method, Proof};
use wdc_core::quarantine::{self, Entry as QEntry};
use wdc_core::tools;

use super::{now_secs, AppCore, View};

#[derive(Default)]
pub struct State {
    pub items: Option<Arc<Vec<QEntry>>>,
    /// The result of the latest restore or purge, as a sentence.
    pub last_change: Option<String>,
    /// A plan, restore or purge is running.
    pub busy: bool,
}

impl AppCore {
    pub(crate) fn refresh_quarantine(&self) {
        self.shared.lock().unwrap().quarantine.items = Some(Arc::new(quarantine::list(&self.data_dir)));
        self.ctx.request_repaint();
    }

    /// Restore or purge from the quarantine view. The click is made by the person in the app;
    /// Windows Hello is asked too when it is set up.
    pub(crate) fn start_quarantine_change(self: &Arc<Self>, restore: Option<String>, early: bool) {
        let me = self.clone();
        let hwnd = presence::foreground_window();
        self.shared.lock().unwrap().quarantine.busy = true;
        std::thread::Builder::new()
            .name("quarantine".into())
            .spawn(move || {
                let lang = me.lang();
                let proof = if presence::hello_available() {
                    presence::hello(hwnd, lang.t(Msg::AppTabQuarantine))
                } else {
                    Ok(Proof::new(Method::AppApproval))
                };
                let text = match proof {
                    Err(e) => e.text(lang),
                    Ok(proof) => match &restore {
                        Some(id) => {
                            let r = quarantine::restore(&me.data_dir, id, &wdc_core::rules::Context::system(), &proof);
                            wdc_core::apply::log(&me.data_dir, "restore", &serde_json::json!({ "id": id, "result": r.as_ref().map(|e| &e.original) }));
                            match r {
                                Ok(e) => lang.fmt(Msg::CliRestored, &[("path", &e.original)]),
                                Err(why) => lang.fmt(Msg::CliRefused, &[("why", &why.text(lang))]),
                            }
                        }
                        None => {
                            let r = quarantine::purge(&me.data_dir, None, early, now_secs(), &proof);
                            wdc_core::apply::log(&me.data_dir, "purge", &r);
                            let n = r.items.iter().filter(|i| i.purged).count();
                            lang.fmt(Msg::CliPurged, &[("n", &n.to_string()), ("size", &wdc_core::fmt::bytes(r.purged_bytes))])
                        }
                    },
                };
                let mut s = me.shared.lock().unwrap();
                s.quarantine.busy = false;
                s.quarantine.last_change = Some(text);
                s.quarantine.items = Some(Arc::new(quarantine::list(&me.data_dir)));
                drop(s);
                me.ctx.request_repaint();
            })
            .ok();
    }

    /// The agent's `quarantine` call.
    pub(super) fn agent_quarantine(&self) -> Result<Value, String> {
        let value = tools::run_quarantine(&self.data_dir);
        self.refresh_quarantine();
        self.set_view(View::Quarantine);
        Ok(value)
    }
}
