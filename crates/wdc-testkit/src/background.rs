//! Judges a measured run's background mode from the samples taken outside it.
//!
//! The signal is Windows' own report that the program entered (I/O priority "very low", 0), and
//! "early" is measured in work done, not in time: the program may still be at normal priority
//! only while it has done no more I/O operations than a start alone costs, plus 1% of the run's.

/// What a run's samples show, and why it fails, if it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackgroundJudgement {
    /// I/O operations of a start alone (a run of `wdc --version`).
    pub base: u64,
    /// I/O operations of the whole run, read after its exit.
    pub total: u64,
    /// Operations done at the last sample that was not 0.
    pub last_not_background: Option<u64>,
    /// Operations done at the first sample that was 0.
    pub first_background: Option<u64>,
    /// Why the run was not in background mode as it must be; `None` when it was.
    pub failure: Option<String>,
}

/// `priorities[i]` is the I/O priority read right after the program had done `operations[i]`
/// I/O operations (read, write and other).
pub fn judge_background(operations: &[u64], priorities: &[u32], total: u64, base: u64) -> BackgroundJudgement {
    let samples = || operations.iter().copied().zip(priorities.iter().copied());
    let first_background = samples().position(|(_, p)| p == 0);
    let last_not_background = samples().rfind(|&(_, p)| p != 0).map(|(ops, _)| ops);
    let allowed = base + total / 100;
    let failure = if priorities.is_empty() {
        Some("no sample was taken".into())
    } else if operations.len() != priorities.len() {
        Some(format!("{} priorities for {} operation counts", priorities.len(), operations.len()))
    } else if total == 0 {
        Some("the run did no I/O, so nothing can be said of it".into())
    } else if let Some(first) = first_background {
        if priorities[first..].iter().any(|&p| p != 0) {
            Some("left background mode: a priority that is not 0 after the first 0".into())
        } else {
            last_not_background.filter(|&ops| ops > allowed).map(|ops| {
                format!("entered late: not in background mode after {ops} I/O operations, more than {allowed} ({base} to start, plus 1% of {total})")
            })
        }
    } else {
        Some("background priority was never seen".into())
    };
    BackgroundJudgement {
        base,
        total,
        last_not_background,
        first_background: first_background.and_then(|i| operations.get(i).copied()),
        failure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of 100,000 operations whose start costs 200: up to 1,200 may pass at normal priority.
    fn judge(samples: &[(u64, u32)]) -> BackgroundJudgement {
        let (operations, priorities): (Vec<u64>, Vec<u32>) = samples.iter().copied().unzip();
        judge_background(&operations, &priorities, 100_000, 200)
    }

    fn fails(samples: &[(u64, u32)], why: &str) {
        let j = judge(samples);
        assert!(j.failure.as_deref().is_some_and(|f| f.contains(why)), "{samples:?}: {j:?}");
    }

    #[test]
    fn a_run_with_no_sample_fails() {
        fails(&[], "no sample");
    }

    #[test]
    fn a_sample_without_its_operation_count_fails() {
        // Two priorities and one count: nothing says how much work the second one followed.
        let j = judge_background(&[100], &[0, 0], 100_000, 200);
        assert_eq!(j.failure.as_deref(), Some("2 priorities for 1 operation counts"), "{j:?}");
    }

    #[test]
    fn a_run_never_seen_in_background_mode_fails() {
        fails(&[(0, 2), (100, 2)], "never seen");
    }

    #[test]
    fn entering_late_fails() {
        fails(&[(0, 2), (1_201, 2), (1_300, 0)], "entered late");
    }

    #[test]
    fn leaving_background_mode_fails() {
        fails(&[(0, 2), (100, 0), (50_000, 0), (99_000, 2)], "left background mode");
        fails(&[(100, 0), (150, 2), (200, 0)], "left background mode");
    }

    #[test]
    fn a_run_that_did_no_io_fails() {
        assert!(judge_background(&[0], &[0], 0, 200).failure.is_some_and(|f| f.contains("no I/O")));
    }

    #[test]
    fn a_slow_start_passes_whatever_time_it_took() {
        // Thousands of samples at normal priority, none with more work done than a start costs.
        let mut samples = vec![(10, 2); 5_000];
        samples.extend([(1_200, 2), (1_300, 0), (100_000, 0)]);
        let j = judge(&samples);
        assert_eq!((j.failure, j.last_not_background, j.first_background), (None, Some(1_200), Some(1_300)));
    }

    #[test]
    fn an_early_start_passes() {
        let j = judge(&[(40, 0), (60_000, 0)]);
        assert_eq!((j.failure, j.last_not_background, j.first_background), (None, None, Some(40)));
    }
}
