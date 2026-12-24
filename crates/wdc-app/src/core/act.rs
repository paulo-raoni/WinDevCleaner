//! What an approval does, named: the same words for Windows Hello and for the messages that
//! stay.

use std::sync::OnceLock;

use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Plan, PlanItem};
use wdc_core::quarantine::{self, Entry};
use wdc_core::rules::RuleSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Move the plan's items to quarantine.
    Move { items: usize, bytes: u64, hash: String },
    /// Move the plan's items and delete them all for good. `freed` is what deleting them is
    /// expected to free.
    Delete { items: usize, bytes: u64, hash: String, freed: u64 },
    /// Move the plan's items, delete some for good and keep the others.
    DeleteSome { delete: usize, items: usize, hash: String, freed: u64 },
    /// Put one quarantined item back.
    Restore { path: String },
    /// Delete items of the quarantine for good.
    DeleteHeld { items: usize, bytes: u64 },
}

impl Act {
    /// The act of applying `plan`. With `purge_now`, how many items would be deleted now is
    /// what the engine's own early-purge rule says of each.
    pub fn for_plan(plan: &Plan, purge_now: bool) -> Act {
        let items = plan.items.len();
        let bytes = plan.bytes_on_disk();
        let hash = plan.short_hash().to_string();
        let now: Vec<_> = plan.items.iter().filter(|i| purge_now && deletes_now(plan, i)).collect();
        let delete = now.len();
        let freed = now.iter().map(|i| i.expected_freed_bytes).sum();
        if delete == 0 {
            Act::Move { items, bytes, hash }
        } else if delete == items {
            Act::Delete { items, bytes, hash, freed }
        } else {
            Act::DeleteSome { delete, items, hash, freed }
        }
    }

    pub fn text(&self, lang: Lang) -> String {
        let size = |b: &u64| wdc_core::fmt::bytes(*b);
        match self {
            Act::Move { items, bytes, hash } => {
                lang.fmt(Msg::CliApplyWhat, &[("n", &items.to_string()), ("size", &size(bytes)), ("hash", hash)])
            }
            Act::Delete { items, bytes, hash, .. } => {
                lang.fmt(Msg::AppActDelete, &[("n", &items.to_string()), ("size", &size(bytes)), ("hash", hash)])
            }
            Act::DeleteSome { delete, items, hash, .. } => lang.fmt(
                Msg::AppActDeleteSome,
                &[("d", &delete.to_string()), ("n", &items.to_string()), ("hash", hash)],
            ),
            Act::Restore { path } => lang.fmt(Msg::AppActRestore, &[("path", path)]),
            Act::DeleteHeld { items, bytes } => {
                lang.fmt(Msg::AppActDeleteHeld, &[("n", &items.to_string()), ("size", &size(bytes))])
            }
        }
    }
}

/// The built-in rules. Read once: a card and a list ask for them every frame.
pub(super) fn built_in() -> &'static RuleSet {
    static RULES: OnceLock<RuleSet> = OnceLock::new();
    RULES.get_or_init(RuleSet::built_in)
}

/// Whether the engine would delete this item of the plan right after moving it, once the list
/// was seen.
pub(crate) fn deletes_now(plan: &Plan, i: &PlanItem) -> bool {
    let entry = Entry {
        id: String::new(),
        plan_hash: plan.hash.clone(),
        original: i.path.clone(),
        stored: String::new(),
        file_id: i.file_id.clone(),
        is_dir: i.is_dir,
        rule_id: i.rule_id.clone(),
        class: i.class,
        bytes_on_disk: i.bytes_on_disk,
        expected_freed_bytes: i.expected_freed_bytes,
        moved_at: 0,
        explained: true,
    };
    quarantine::early_purge_allowed(&entry, built_in()).is_ok()
}

#[cfg(test)]
mod tests {
    use wdc_core::rules::Class;

    use super::*;

    fn item(rule: &str) -> PlanItem {
        PlanItem {
            path: "demo".into(),
            file_id: "1".into(),
            is_dir: true,
            large_files: vec![],
            rule_id: rule.into(),
            rule_title: rule.into(),
            class: Class::RegenerableCache,
            bytes_on_disk: 1,
            expected_freed_bytes: 1,
            files: 1,
            measured_at: 0,
        }
    }

    #[test]
    fn the_act_says_how_many_items_the_engine_would_delete() {
        let cache = "vscode-caches";
        // No built-in rule has this id, so the engine never deletes it early.
        let other = "demo-no-such-rule";
        let act = |rules: &[&str], purge| Act::for_plan(&Plan::new(rules.iter().map(|r| item(r)).collect(), 0), purge);
        assert!(matches!(act(&[cache, cache], true), Act::Delete { items: 2, .. }));
        assert!(matches!(act(&[cache, other], true), Act::DeleteSome { delete: 1, items: 2, .. }));
        assert!(matches!(act(&[other], true), Act::Move { items: 1, .. }));
        assert!(matches!(act(&[cache], false), Act::Move { .. }));
        // The bytes are those of the items deleted now.
        assert!(matches!(act(&[cache, other], true), Act::DeleteSome { freed: 1, .. }));
        assert!(matches!(act(&[cache, cache], true), Act::Delete { freed: 2, .. }));
    }
}
