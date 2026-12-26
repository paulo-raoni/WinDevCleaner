//! What an approval does, named: the same words for Windows Hello and for the messages that
//! stay.

use std::collections::HashSet;
use std::sync::OnceLock;

use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Plan, PlanItem};
use wdc_core::quarantine::{self, Entry};
use wdc_core::rules::{Action, Class, RuleSet};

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

/// Whether `apply` can act on an item of this rule at all: the rule is one of this version's,
/// and one that moves. What `apply` finds on the disk when it runs can still make it skip an
/// item.
#[allow(unused_mut, unused_assignments)]
pub(crate) fn acts_on(rule_id: &str) -> bool {
    // Asked of every item, several times a frame.
    static MOVING: OnceLock<HashSet<&str>> = OnceLock::new();
    let moving = MOVING.get_or_init(|| {
        let moves = built_in().rules.iter().filter(|r| r.action == Action::Quarantine && r.class != Class::NeverTouch);
        moves.map(|r| r.id.as_str()).collect()
    });
    let mut acts = true;
    // GUARD-BEGIN(act-actable)
    acts = moving.contains(rule_id);
    // GUARD-END(act-actable)
    acts
}

/// The items of the plan `apply` can act on: what every number of a request counts.
pub(crate) fn actable(plan: &Plan) -> impl Iterator<Item = &PlanItem> {
    plan.items.iter().filter(|i| acts_on(&i.rule_id))
}

/// Sizes added up, stopping at the largest number.
pub(crate) fn sum(sizes: impl IntoIterator<Item = u64>) -> u64 {
    sizes.into_iter().fold(0, u64::saturating_add)
}

/// The size on disk of every item of the plan, added up as `sum` does: the engine's own total
/// does not stop.
pub(crate) fn on_disk(plan: &Plan) -> u64 {
    sum(plan.items.iter().map(|i| i.bytes_on_disk))
}

#[cfg(test)]
thread_local! {
    /// How many acts of plans this thread has made.
    pub(crate) static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Act {
    /// The act of applying `plan`, of the items `apply` can act on. With `purge_now`, how many
    /// items would be deleted now is what the engine's own early-purge rule says of each.
    pub fn for_plan(plan: &Plan, purge_now: bool) -> Act {
        #[cfg(test)]
        MADE.with(|made| made.set(made.get() + 1));
        let items = actable(plan).count();
        let bytes = sum(actable(plan).map(|i| i.bytes_on_disk));
        let hash = plan.short_hash().to_string();
        let now: Vec<_> = actable(plan).filter(|i| purge_now && deletes_now(plan, i)).collect();
        let delete = now.len();
        let freed = sum(now.iter().map(|i| i.expected_freed_bytes));
        Act::of(delete, items, bytes, hash, freed)
    }

    /// The act of applying `items` items, `delete` of which are deleted right away. With the
    /// built-in rules that is all of them or none.
    fn of(delete: usize, items: usize, bytes: u64, hash: String, freed: u64) -> Act {
        if delete == 0 {
            Act::Move { items, bytes, hash }
        } else if delete == items {
            Act::Delete { items, bytes, hash, freed }
        } else {
            Act::DeleteSome { delete, items, hash, freed }
        }
    }

    pub fn text(&self, lang: Lang) -> String {
        let size = |b: &u64| wdc_core::fmt::bytes(lang, *b);
        match self {
            Act::Move { items, bytes, hash } => {
                // The command line's sentence, with the app's own for one item.
                let msg = if *items == 1 { Msg::AppActMoveOne } else { Msg::CliApplyWhat };
                lang.fmt(msg, &[("n", &items.to_string()), ("size", &size(bytes)), ("hash", hash)])
            }
            Act::Delete { items, bytes, hash, .. } => {
                let msg = if *items == 1 { Msg::AppActDeleteOne } else { Msg::AppActDelete };
                lang.fmt(msg, &[("n", &items.to_string()), ("size", &size(bytes)), ("hash", hash)])
            }
            Act::DeleteSome { delete, items, hash, .. } => {
                let msg = if items - delete == 1 { Msg::AppActDeleteSomeOne } else { Msg::AppActDeleteSome };
                lang.fmt(msg, &[("d", &delete.to_string()), ("n", &items.to_string()), ("hash", hash)])
            }
            Act::Restore { path } => lang.fmt(Msg::AppActRestore, &[("path", path)]),
            Act::DeleteHeld { items, bytes } => {
                let msg = if *items == 1 { Msg::AppActDeleteHeldOne } else { Msg::AppActDeleteHeld };
                lang.fmt(msg, &[("n", &items.to_string()), ("size", &size(bytes))])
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
        let other = "demo-no-such-rule";
        let act = |rules: &[&str], purge| Act::for_plan(&Plan::new(rules.iter().map(|r| item(r)).collect(), 0), purge);
        assert!(matches!(act(&[cache, cache], true), Act::Delete { items: 2, .. }));
        assert!(matches!(act(&[cache], false), Act::Move { .. }));
        assert!(matches!(act(&[cache, cache], true), Act::Delete { freed: 2, .. }));
        // A rule this version does not have is not counted.
        assert!(matches!(act(&[cache, other], true), Act::Delete { items: 1, bytes: 1, freed: 1, .. }));
        assert!(matches!(act(&[other], true), Act::Move { items: 0, bytes: 0, .. }));
        assert!(matches!(act(&[cache, other], false), Act::Move { items: 1, bytes: 1, .. }));
    }

    #[test]
    fn the_class_the_plan_file_says_changes_neither_move_nor_delete() {
        for rule in &built_in().rules {
            for class in [Class::RegenerableCache, Class::InstallLeftover, Class::AppManaged, Class::NeverTouch] {
                let plan = Plan::new(vec![PlanItem { class, ..item(&rule.id) }], 0);
                // What the engine would say of the moved item, which it gives its rule's class.
                let entry = Entry {
                    id: String::new(),
                    plan_hash: String::new(),
                    original: String::new(),
                    stored: String::new(),
                    file_id: String::new(),
                    is_dir: true,
                    rule_id: rule.id.clone(),
                    class: rule.class,
                    bytes_on_disk: 1,
                    expected_freed_bytes: 1,
                    moved_at: 0,
                    explained: true,
                };
                let deletes = acts_on(&rule.id) && quarantine::early_purge_allowed(&entry, built_in()).is_ok();
                let act = Act::for_plan(&plan, true);
                assert_eq!(matches!(act, Act::Delete { .. }), deletes, "{} {class:?}: {act:?}", rule.id);
                assert!(matches!(Act::for_plan(&plan, false), Act::Move { .. }), "{} {class:?}", rule.id);
            }
        }
    }

    #[test]
    fn deleting_only_some_items_is_not_said_as_deleting_all() {
        let act = Act::of(1, 3, 1, "d3m0".into(), 1);
        assert!(matches!(act, Act::DeleteSome { delete: 1, items: 3, freed: 1, .. }), "{act:?}");
        assert_eq!(act.text(Lang::En), Lang::En.fmt(Msg::AppActDeleteSome, &[("d", "1"), ("n", "3"), ("hash", "d3m0")]));
        assert!(matches!(Act::of(3, 3, 1, "d3m0".into(), 1), Act::Delete { items: 3, .. }));
        assert!(matches!(Act::of(0, 3, 1, "d3m0".into(), 0), Act::Move { items: 3, .. }));
    }

    #[test]
    fn a_move_of_one_item_is_said_in_the_singular() {
        let act = |n: usize| Act::for_plan(&Plan::new(vec![item("vscode-caches"); n], 0), false);
        assert!(act(1).text(Lang::En).starts_with("Move 1 item ("), "{}", act(1).text(Lang::En));
        assert!(act(1).text(Lang::PtBr).starts_with("Mover 1 item ("), "{}", act(1).text(Lang::PtBr));
        assert!(act(1).text(Lang::En).ends_with("to quarantine") && act(1).text(Lang::PtBr).ends_with("para a quarentena"));
        assert!(act(2).text(Lang::En).starts_with("Move 2 items ("));
        assert!(act(2).text(Lang::PtBr).starts_with("Mover 2 itens ("));
    }
}
