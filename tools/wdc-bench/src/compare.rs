//! The verdict on the app's CPU during a scan: this version against 1.0.0 (plan, 11.4, row 12).
//! Values in, verdict out, so that it is tested on every platform.

use serde::Serialize;

/// Measured runs of each version.
pub const RUNS: usize = 5;

/// The rule, as the report states it.
pub const RULE: &str = "The check passes when this version's median is not above 1.0.0's median plus the spread of \
1.0.0's own middle three runs (max less min of them): what the same program differs from itself by.";

/// One measured run of one version.
#[derive(Clone, Debug, Default, Serialize)]
pub struct AppRun {
    /// CPU ms (user and kernel) the app used from before the scan call to 1 s after its answer.
    pub cpu_ms: Option<f64>,
    /// Wall ms of the scan call.
    pub wall_ms: Option<f64>,
    /// Size on disk the scan returned.
    pub bytes_on_disk: Option<u64>,
    /// Why the run failed, if it did.
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Verdict {
    pub pass: bool,
    /// The figures, only when all runs of both versions are good.
    pub figures: Option<Figures>,
    /// Why there is no comparison.
    pub problems: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Figures {
    pub median_now_ms: f64,
    pub median_before_ms: f64,
    pub spread_before_ms: f64,
    pub limit_ms: f64,
}

/// The CPU ms of `RUNS` good runs, sorted; otherwise `None`, with the reasons in `problems`.
fn good_cpu(version: &str, runs: &[AppRun], expected_bytes: u64, problems: &mut Vec<String>) -> Option<Vec<f64>> {
    let found = problems.len();
    if runs.len() != RUNS {
        problems.push(format!("{version}: {} runs, {RUNS} needed", runs.len()));
    }
    let mut cpu = Vec::new();
    for (i, r) in runs.iter().enumerate() {
        let n = i + 1;
        if let Some(e) = &r.error {
            problems.push(format!("{version}, run {n}: {e}"));
        } else if r.bytes_on_disk != Some(expected_bytes) {
            problems.push(format!("{version}, run {n}: returned {:?} bytes, expected {expected_bytes}", r.bytes_on_disk));
        } else if let Some(ms) = r.cpu_ms {
            cpu.push(ms);
        } else {
            problems.push(format!("{version}, run {n}: no CPU time"));
        }
    }
    if problems.len() != found {
        return None;
    }
    cpu.sort_by(f64::total_cmp);
    Some(cpu)
}

/// Compares this version's runs (`now`) with 1.0.0's (`before`).
pub fn judge(now: &[AppRun], before: &[AppRun], expected_bytes: u64) -> Verdict {
    let mut problems = Vec::new();
    let now = good_cpu("this version", now, expected_bytes, &mut problems);
    let before = good_cpu("1.0.0", before, expected_bytes, &mut problems);
    let figures = now.zip(before).map(|(now, before)| {
        let median_before_ms = before[RUNS / 2];
        let spread_before_ms = before[RUNS - 2] - before[1];
        Figures {
            median_now_ms: now[RUNS / 2],
            median_before_ms,
            spread_before_ms,
            limit_ms: median_before_ms + spread_before_ms,
        }
    });
    let pass = figures.is_some_and(|f| f.median_now_ms <= f.limit_ms);
    Verdict { pass, figures, problems }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BYTES: u64 = 1234;

    fn runs(cpu: &[f64]) -> Vec<AppRun> {
        cpu.iter()
            .map(|&ms| AppRun { cpu_ms: Some(ms), wall_ms: Some(1.0), bytes_on_disk: Some(BYTES), error: None })
            .collect()
    }

    /// 1.0.0: median 300, middle three 290, 300, 320, so the spread is 30 and the limit 330.
    /// The outer two runs are far off and must not count.
    fn before() -> Vec<AppRun> {
        runs(&[900.0, 290.0, 320.0, 100.0, 300.0])
    }

    /// This version's runs with median `m` and outer runs that must not count.
    fn now(m: f64) -> Vec<AppRun> {
        runs(&[m, 1000.0, 10.0, m + 1.0, m - 1.0])
    }

    #[test]
    fn equal_passes() {
        let v = judge(&before(), &before(), BYTES);
        assert!(v.pass, "{v:?}");
        let f = v.figures.unwrap();
        assert_eq!((f.median_now_ms, f.median_before_ms, f.spread_before_ms, f.limit_ms), (300.0, 300.0, 30.0, 330.0));
    }

    #[test]
    fn just_inside_passes() {
        assert!(judge(&now(329.0), &before(), BYTES).pass);
        assert!(judge(&now(330.0), &before(), BYTES).pass, "on the limit is not above it");
    }

    #[test]
    fn just_outside_fails_with_its_figures() {
        let v = judge(&now(331.0), &before(), BYTES);
        assert!(!v.pass);
        assert_eq!(v.figures.unwrap().median_now_ms, 331.0);
        assert!(v.problems.is_empty());
    }

    fn no_comparison(now: &[AppRun], before: &[AppRun]) {
        let v = judge(now, before, BYTES);
        assert!(!v.pass, "{v:?}");
        assert!(v.figures.is_none(), "{v:?}");
        assert!(!v.problems.is_empty(), "{v:?}");
    }

    #[test]
    fn a_failed_run_fails() {
        let mut bad = now(100.0);
        bad[1].error = Some("no agent pipe".into());
        no_comparison(&bad, &before());
        no_comparison(&now(100.0), &bad);
    }

    #[test]
    fn a_run_with_other_bytes_fails() {
        let mut bad = now(100.0);
        bad[4].bytes_on_disk = Some(BYTES + 1);
        no_comparison(&bad, &before());
        no_comparison(&now(100.0), &bad);
        bad[4].bytes_on_disk = None;
        no_comparison(&bad, &before());
    }

    #[test]
    fn a_missing_run_fails() {
        let mut short = now(100.0);
        short.pop();
        no_comparison(&short, &before());
        no_comparison(&now(100.0), &short);
        no_comparison(&[], &[]);
    }
}
