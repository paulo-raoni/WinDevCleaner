//! "What grew?": the comparison with the previous scan.

use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use wdc_core::diff::{Change, Diff, DiffError};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::is_inside_quarantine;
use wdc_core::rules::canon;
use wdc_core::tools;

use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    /// The latest comparison with the previous scan of the same folders, or why there is none.
    pub diff: Option<Result<Arc<wdc_core::diff::Diff>, String>>,
    /// The path of a folder whose row the screen should show open, taken once: for when
    /// something other than a click on it decides.
    pub show: Option<String>,
    /// The year and the offset dates are told by, in place of this machine's: for a picture
    /// that does not change from one year to the next.
    pub clock: Option<Clock>,
}

/// What a date is told by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// The year it is, in local time: a date of it is told without its year.
    pub year: i32,
    /// Minutes from UTC to local time, at the moment the date tells.
    pub offset_minutes: i32,
}

/// One folder or file of a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub path: String,
    pub change: Change,
    pub delta: i64,
    /// How many folders of the same row it lies in: it stands under the one it is in.
    pub depth: usize,
}

/// One row as the screen lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// A large file; of one that is `New` only its size now is known.
    pub file: bool,
    /// The built-in rule that knows its folders, all of which went the same way.
    pub rule: Option<String>,
    /// `New` or `Removed` where every folder of it is; else `Grown` or `Shrunk`.
    pub change: Change,
    /// A folder inside another of the same row is counted by that one.
    pub delta: i64,
    /// `old` and `new` are both 0 when the two sizes would not give the change on the row.
    pub old: u64,
    pub new: u64,
    /// A folder of another row of the same group is inside one of this row's.
    pub holds: bool,
    /// Empty for the row that joins what changed in the tool's own quarantine.
    pub folders: Vec<Folder>,
}

impl Item {
    /// The path of its first folder; none for the quarantine's row.
    pub fn path(&self) -> Option<&str> {
        self.folders.first().map(|f| f.path.as_str())
    }
}

/// A comparison as the screen lists it: each group the largest first.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub grew: Vec<Item>,
    pub shrank: Vec<Item>,
    /// The large files that are new among the largest, or larger.
    pub files: Vec<Item>,
    /// The largest change on the screen: what every bar is measured against.
    pub scale: u64,
}

/// A folder that changed, before it has a row.
struct Changed {
    key: String,
    rule: Option<String>,
    path: String,
    change: Change,
    delta: i64,
    old: u64,
    new: u64,
}

fn went_up(change: Change) -> bool {
    matches!(change, Change::New | Change::Grown)
}

/// The id, if it is a rule this program ships: what a local rule knows is a row of its own.
fn built_in_rule(rule: Option<&str>) -> Option<String> {
    rule.filter(|id| super::act::built_in().rules.iter().any(|r| r.id == *id)).map(str::to_string)
}

/// The folders of one row, the largest first, each followed by those inside it, with how deep
/// each lies.
fn nested(mut members: Vec<Changed>) -> Vec<Folder> {
    members.sort_by_key(|c| std::cmp::Reverse(c.delta.unsigned_abs()));
    // The closest of the others that holds each.
    let above: Vec<Option<usize>> = members
        .iter()
        .map(|c| (0..members.len()).filter(|&n| holds(&members[n].key, &c.key)).max_by_key(|&n| members[n].key.len()))
        .collect();
    let mut out = Vec::new();
    let mut next: Vec<(usize, usize)> = (0..members.len()).rev().filter(|&n| above[n].is_none()).map(|n| (n, 0)).collect();
    while let Some((n, depth)) = next.pop() {
        let c = &members[n];
        out.push(Folder { path: c.path.clone(), change: c.change, delta: c.delta, depth });
        next.extend((0..members.len()).rev().filter(|&m| above[m] == Some(n)).map(|m| (m, depth + 1)));
    }
    out
}

/// One row for the folders of each built-in rule that went the same way, and one for each other
/// folder.
fn rows(changed: Vec<Changed>) -> Vec<Item> {
    let mut groups: Vec<Vec<Changed>> = Vec::new();
    for c in changed {
        let same = |g: &&mut Vec<Changed>| g[0].rule == c.rule && went_up(g[0].change) == went_up(c.change);
        match groups.iter_mut().find(same).filter(|_| c.rule.is_some()) {
            Some(group) => group.push(c),
            None => groups.push(vec![c]),
        }
    }
    // Each row's way and the keys of its folders.
    let keys: Vec<(bool, Vec<String>)> =
        groups.iter().map(|g| (went_up(g[0].change), g.iter().map(|c| c.key.clone()).collect())).collect();
    groups
        .into_iter()
        .enumerate()
        .map(|(n, members)| {
            let first = &members[0];
            let change = if members.iter().all(|c| c.change == first.change) {
                first.change
            } else if went_up(first.change) {
                Change::Grown
            } else {
                Change::Shrunk
            };
            let others = keys.iter().enumerate().filter(|(other, row)| *other != n && row.0 == keys[n].0);
            let holds = others.flat_map(|(_, row)| &row.1).any(|inner| keys[n].1.iter().any(|outer| holds(outer, inner)));
            let (old, new) = if members.len() == 1 { (first.old, first.new) } else { (0, 0) };
            let rule = first.rule.clone();
            let folders = nested(members);
            let delta = folders.iter().filter(|f| f.depth == 0).fold(0i64, |sum, f| sum.saturating_add(f.delta));
            Item { file: false, rule, change, delta, old, new, holds, folders }
        })
        .collect()
}

/// The comparison told the two scans are missing, not that something failed.
pub fn not_enough(error: &str) -> bool {
    error == DiffError::NotEnoughSnapshots.to_string()
}

/// A path as two of them are compared.
fn key(path: &str) -> String {
    canon(path).to_lowercase()
}

/// Whether the folder of one key is above the other's, by whole path parts.
fn holds(outer: &str, inner: &str) -> bool {
    inner.starts_with(&format!(r"{outer}\"))
}

/// A quarantine folder, or anything under one.
fn in_quarantine(path: &str, data_dir: &Path) -> bool {
    // A name under the path stands for the quarantine's own folder, which is not "inside" it.
    is_inside_quarantine(&format!(r"{}\x", canon(path)), data_dir)
}

/// What the screen lists of a comparison. The tool's own quarantine is not growth: its changes
/// are joined in one item, taken out of the folders that hold it, and its files are left out. It
/// asks the disk for the real path of the quarantine, so it is made once per comparison and not
/// for every frame.
pub fn listed(diff: &Diff, data_dir: &Path) -> Listed {
    let mut folders = Vec::new();
    let mut quarantined = Vec::new();
    for c in &diff.dirs {
        let item = Changed {
            key: key(&c.path),
            rule: built_in_rule(c.rule.as_deref()),
            path: c.path.clone(),
            change: c.change,
            delta: c.delta_bytes,
            old: c.old_bytes,
            new: c.new_bytes,
        };
        if in_quarantine(&c.path, data_dir) {
            quarantined.push(item);
        } else {
            folders.push(item);
        }
    }
    // A folder listed with one that holds it is counted by that one.
    let tops: Vec<&Changed> = quarantined.iter().filter(|q| !quarantined.iter().any(|p| holds(&p.key, &q.key))).collect();
    let mut kept = Vec::new();
    for mut item in folders {
        let held = tops.iter().filter(|top| holds(&item.key, &top.key)).fold(0i64, |sum, i| sum.saturating_add(i.delta));
        if held != 0 {
            item.delta = item.delta.saturating_sub(held);
            if item.delta.unsigned_abs() < diff.min_bytes.max(1) {
                continue;
            }
            // New and removed stay so while the sign holds.
            item.change = match (item.change, item.delta > 0) {
                (Change::New | Change::Grown, false) => Change::Shrunk,
                (Change::Removed | Change::Shrunk, true) => Change::Grown,
                (same, _) => same,
            };
            (item.old, item.new) = (0, 0);
        }
        kept.push(item);
    }
    let mut out = Listed::default();
    for item in rows(kept) {
        if went_up(item.change) {
            out.grew.push(item);
        } else {
            out.shrank.push(item);
        }
    }
    let mut all = Item { file: false, rule: None, change: Change::Grown, delta: 0, old: 0, new: 0, holds: false, folders: Vec::new() };
    // Its two sizes are told only when each joined folder is a quarantine folder itself: what is
    // listed from inside one says nothing of what the quarantine held.
    let whole = tops.iter().all(|i| !is_inside_quarantine(&i.path, data_dir));
    for item in tops {
        all.delta = all.delta.saturating_add(item.delta);
        if whole {
            all.old = all.old.saturating_add(item.old);
            all.new = all.new.saturating_add(item.new);
        }
    }
    if all.delta > 0 {
        out.grew.push(all);
    } else if all.delta < 0 {
        all.change = Change::Shrunk;
        out.shrank.push(all);
    }
    for group in [&mut out.grew, &mut out.shrank] {
        group.sort_by_key(|i| std::cmp::Reverse(i.delta.unsigned_abs()));
    }
    out.files = diff
        .files
        .iter()
        .filter(|f| !in_quarantine(&f.path, data_dir))
        .map(|f| Item {
            file: true,
            rule: None,
            change: f.change,
            delta: f.delta_bytes,
            old: f.old_bytes,
            new: f.new_bytes,
            holds: false,
            folders: vec![Folder { path: f.path.clone(), change: f.change, delta: f.delta_bytes, depth: 0 }],
        })
        .collect();
    let barred = out.files.iter().filter(|f| f.change != Change::New);
    out.scale = out.grew.iter().chain(&out.shrank).chain(barred).map(|i| i.delta.unsigned_abs()).max().unwrap_or(0);
    out
}

/// A time as the engine writes it, `2030-01-02T03:04:05Z`, in minutes since 1970 began.
fn minutes_of(utc: &str) -> Option<i64> {
    let b = utc.as_bytes();
    let shape = b.len() == 20
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return None;
    }
    let number = |from: usize, to: usize| utc[from..to].parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute) = (number(11, 13)?, number(14, 16)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    Some(days_from_civil(year, month, day) * 1440 + hour * 60 + minute)
}

/// Days since 1970-01-01 of a date, proleptic Gregorian.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The year, month and day of a count of days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

const MONTHS: [Msg; 12] = [
    Msg::AppGrowthJanuary,
    Msg::AppGrowthFebruary,
    Msg::AppGrowthMarch,
    Msg::AppGrowthApril,
    Msg::AppGrowthMay,
    Msg::AppGrowthJune,
    Msg::AppGrowthJuly,
    Msg::AppGrowthAugust,
    Msg::AppGrowthSeptember,
    Msg::AppGrowthOctober,
    Msg::AppGrowthNovember,
    Msg::AppGrowthDecember,
];

/// A snapshot's time as a person says it, in local time: the day, the month and the time, and
/// the year where it is another than `this_year`. Text that is not such a time is given as it is.
pub fn date(lang: Lang, utc: &str, offset_minutes: i32, this_year: i32) -> String {
    let Some(at) = minutes_of(utc) else { return utc.to_string() };
    let local = at + i64::from(offset_minutes);
    let (year, month, day) = civil_from_days(local.div_euclid(1440));
    let of_day = local.rem_euclid(1440);
    let day = if day == 1 { lang.t(Msg::AppGrowthFirstDay).to_string() } else { day.to_string() };
    let time = format!("{:02}:{:02}", of_day / 60, of_day % 60);
    let msg = if year == i64::from(this_year) { Msg::AppGrowthDate } else { Msg::AppGrowthDateYear };
    let month = lang.t(MONTHS[(month - 1) as usize]);
    lang.fmt(msg, &[("day", &day), ("month", month), ("year", &year.to_string()), ("time", &time)])
}

/// The year it is where the clocks are `offset_minutes` from UTC.
fn year_now(offset_minutes: i32) -> i32 {
    let minutes = (wdc_core::time::now_unix_ms() / 60_000) as i64 + i64::from(offset_minutes);
    civil_from_days(minutes.div_euclid(1440)).0 as i32
}

/// Minutes from UTC to local time as Windows had it at that time; 0 for a text that is no time,
/// and on a system that is not Windows.
#[cfg(windows)]
fn offset_at(utc: &str) -> i32 {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;

    let Some(at) = minutes_of(utc) else { return 0 };
    let (year, month, day) = civil_from_days(at.div_euclid(1440));
    let of_day = at.rem_euclid(1440);
    let universal = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDayOfWeek: 0,
        wDay: day as u16,
        wHour: (of_day / 60) as u16,
        wMinute: (of_day % 60) as u16,
        wSecond: 0,
        wMilliseconds: 0,
    };
    let mut local = universal;
    // SAFETY: a null time zone means the current one; both times are valid for the call.
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &universal, &mut local) } == 0 {
        return 0;
    }
    let days = days_from_civil(local.wYear.into(), local.wMonth.into(), local.wDay.into());
    (days * 1440 + i64::from(local.wHour) * 60 + i64::from(local.wMinute) - at) as i32
}

#[cfg(not(windows))]
fn offset_at(_utc: &str) -> i32 {
    0
}

impl Clock {
    /// This machine's, for a date at `utc`. It asks Windows, so it is made once per comparison.
    pub fn at(utc: &str) -> Clock {
        let offset_minutes = offset_at(utc);
        Clock { year: year_now(offset_minutes), offset_minutes }
    }
}

impl State {
    /// Takes the comparison a finished scan brings.
    pub(super) fn scan_finished(&mut self, diff: Result<Arc<wdc_core::diff::Diff>, String>) {
        self.diff = Some(diff);
    }
}

impl AppCore {
    /// The agent's `diff` call.
    pub(super) fn agent_diff(&self, args: &Value) -> Result<Value, String> {
        let opts = tools::parse_diff_args(args)?;
        let result = tools::run_diff(&self.data_dir, opts).map(Arc::new);
        let value = result.as_ref().map(|d| serde_json::to_value(d.as_ref()).unwrap_or(Value::Null)).map_err(|e| e.clone());
        let who = self.who_is_the_agent();
        {
            // The window shows the comparison the agent is reading.
            let mut s = self.shared.lock().unwrap();
            s.growth.diff = Some(result);
            s.follow(View::Growth, who);
        }
        self.ctx.request_repaint();
        value
    }
}
