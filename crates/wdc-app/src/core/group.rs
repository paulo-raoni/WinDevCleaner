//! Which items of a plan or a result share one row of a list: the items of one built-in rule
//! that came out alike. The list, what counts as seen and the images all go by this.

use std::collections::HashMap;

use wdc_core::plan::{Plan, PlanItem};

use super::act::{acts_on, built_in, deletes_now};

/// What of an item decides its row.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grouped<'a> {
    pub rule_id: &'a str,
    /// Unknown where a report holds no entry of the item.
    pub is_dir: Option<bool>,
    pub bytes: Option<u64>,
    /// What deleting it is expected to free.
    pub expected: Option<u64>,
    /// Items of different outcomes are not in one row.
    pub outcome: u8,
    /// It carries a reason of its own, and so a row of its own.
    pub reason: bool,
}

/// What the items of a row are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Noun {
    Folders,
    Files,
    Items,
}

/// One row: its items, in their order, and their sizes added up, none where one is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Group {
    pub of: Vec<usize>,
    pub bytes: Option<u64>,
    pub expected: Option<u64>,
    pub noun: Noun,
}

/// The rows of these items, in the order each first appears. An item of a rule this version does
/// not have, and one with a reason of its own, is never grouped.
pub(crate) fn rows(items: &[Grouped<'_>]) -> Vec<Group> {
    let mut at: HashMap<(&str, u8), usize> = HashMap::new();
    let mut out: Vec<Group> = Vec::new();
    for (n, i) in items.iter().enumerate() {
        let noun = match i.is_dir {
            Some(true) => Noun::Folders,
            Some(false) => Noun::Files,
            None => Noun::Items,
        };
        let alone = i.reason || !built_in().rules.iter().any(|r| r.id == i.rule_id);
        let found = if alone { None } else { at.get(&(i.rule_id, i.outcome)).copied() };
        match found {
            Some(k) => {
                let row = &mut out[k];
                let add = |a: Option<u64>, b: Option<u64>| a.zip(b).map(|(a, b)| a.saturating_add(b));
                row.of.push(n);
                row.bytes = add(row.bytes, i.bytes);
                row.expected = add(row.expected, i.expected);
                if row.noun != noun {
                    row.noun = Noun::Items;
                }
            }
            None => {
                if !alone {
                    at.insert((i.rule_id, i.outcome), out.len());
                }
                out.push(Group { of: vec![n], bytes: i.bytes, expected: i.expected, noun });
            }
        }
    }
    out
}

/// The deepest folder that all these paths lie under, as the first of them writes it, and the
/// rest of each path under it. Paths are compared part by part, exactly. None for a single path,
/// or where they share no more than the drive (of a network path, the server and the share).
pub(crate) fn shared_folder<'a>(paths: &[&'a str]) -> Option<(&'a str, Vec<&'a str>)> {
    // Where each part of a path begins and ends.
    let parts = |path: &str| {
        let mut at = 0;
        let mut out = Vec::new();
        for part in path.split(['\\', '/']) {
            if !part.is_empty() {
                out.push((at, at + part.len()));
            }
            at += part.len() + 1;
        }
        out
    };
    let (first, others) = paths.split_first().filter(|(_, others)| !others.is_empty())?;
    let ours = parts(first);
    let network = |path: &str| path.starts_with(r"\\");
    // Each path keeps at least its own name under the folder.
    let mut common = ours.len().saturating_sub(1);
    for path in others {
        if network(path) != network(first) {
            return None;
        }
        let theirs = parts(path);
        let same = ours.iter().zip(&theirs).take_while(|((a, b), (c, d))| first[*a..*b] == path[*c..*d]).count();
        common = common.min(same).min(theirs.len().saturating_sub(1));
    }
    if common <= if network(first) { 2 } else { 1 } {
        return None;
    }
    let rest = paths.iter().map(|path| &path[parts(path)[common].0..]).collect();
    Some((&first[..ours[common - 1].1], rest))
}

/// Whether the request deletes this item right after moving it.
pub(crate) fn goes_now(plan: &Plan, purge_now: bool, i: &PlanItem) -> bool {
    purge_now && acts_on(&i.rule_id) && deletes_now(plan, i)
}

/// The rows of a request's or a draft's list.
pub(crate) fn of_plan(plan: &Plan, purge_now: bool) -> Vec<Group> {
    let items: Vec<Grouped<'_>> = plan
        .items
        .iter()
        .map(|i| Grouped {
            rule_id: &i.rule_id,
            is_dir: Some(i.is_dir),
            bytes: Some(i.bytes_on_disk),
            expected: Some(i.expected_freed_bytes),
            outcome: u8::from(goes_now(plan, purge_now, i)),
            reason: false,
        })
        .collect();
    rows(&items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(rule_id: &str, bytes: u64) -> Grouped<'_> {
        Grouped { rule_id, is_dir: Some(true), bytes: Some(bytes), expected: Some(bytes), outcome: 0, reason: false }
    }

    fn members(items: &[Grouped<'_>]) -> Vec<Vec<usize>> {
        rows(items).into_iter().map(|g| g.of).collect()
    }

    #[test]
    fn a_row_holds_the_items_of_one_rule_in_the_order_each_first_appears() {
        let items = [item("pip-cache", 1), item("uv-cache", 2), item("pip-cache", 4), item("vscode-caches", 8), item("cursor-caches", 16)];
        assert_eq!(members(&items), [vec![0, 2], vec![1], vec![3], vec![4]], "two rules never share a row");
    }

    #[test]
    fn an_unknown_item_a_reason_and_another_outcome_each_keep_their_own_row() {
        let unknown = [item("demo-unknown-rule", 1), item("demo-unknown-rule", 1)];
        assert_eq!(members(&unknown), [vec![0], vec![1]]);
        let reason = Grouped { reason: true, ..item("pip-cache", 1) };
        let other = Grouped { outcome: 1, ..item("pip-cache", 1) };
        assert_eq!(members(&[item("pip-cache", 1), reason, reason, other, item("pip-cache", 1)]), [vec![0, 4], vec![1], vec![2], vec![3]]);
    }

    #[test]
    fn folders_share_the_deepest_folder_of_all_and_no_less_than_one_under_the_drive() {
        let of = |paths: &[&'static str]| shared_folder(paths);
        assert_eq!(of(&[r"C:\u\ms\chromium-1", r"C:\u\ms\firefox-2"]), Some((r"C:\u\ms", vec!["chromium-1", "firefox-2"])));
        assert_eq!(of(&[r"C:\u\a\x\Cache", r"C:\u\b\Cache"]), Some((r"C:\u", vec![r"a\x\Cache", r"b\Cache"])));
        // One inside another keeps its own name.
        assert_eq!(of(&[r"C:\u\a", r"C:\u\a\b"]), Some((r"C:\u", vec!["a", r"a\b"])));
        // Exactly: another case is another part.
        assert_eq!(of(&[r"C:\U\a", r"C:\u\b"]), None);
        // No more than the drive, the share of a network path, or one path alone.
        assert_eq!(of(&[r"C:\a\x", r"C:\b\x"]), None);
        assert_eq!(of(&[r"C:\a\x", r"D:\a\y"]), None);
        assert_eq!(of(&[r"\\srv\share\a", r"\\srv\share\b"]), None);
        assert_eq!(of(&[r"\\srv\share\d\a", r"\\srv\share\d\b"]), Some((r"\\srv\share\d", vec!["a", "b"])));
        assert_eq!(of(&[r"C:\u\ms\a"]), None);
    }

    #[test]
    fn a_row_adds_its_sizes_and_says_what_its_items_are() {
        let file = Grouped { is_dir: Some(false), expected: Some(1), ..item("temp-old", 4) };
        let gone = Grouped { is_dir: None, bytes: None, ..item("temp-old", 0) };
        let of = |items: &[Grouped<'_>]| {
            let g = rows(items).remove(0);
            (g.of.len(), g.bytes, g.expected, g.noun)
        };
        assert_eq!(of(&[item("temp-old", 2), item("temp-old", 3)]), (2, Some(5), Some(5), Noun::Folders));
        assert_eq!(of(&[file, file, file]), (3, Some(12), Some(3), Noun::Files));
        assert_eq!(of(&[item("temp-old", 2), file]), (2, Some(6), Some(3), Noun::Items));
        assert_eq!(of(&[gone]), (1, None, Some(0), Noun::Items));
        assert_eq!(of(&[item("temp-old", 2), gone]).1, None);
    }
}
