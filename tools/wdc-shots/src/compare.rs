//! Compares two folders of images: the same names, the same sizes, the same four channels in
//! every pixel. No tolerance.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

use image::{Rgba, RgbaImage};

const MARK: Rgba<u8> = Rgba([0xff, 0x00, 0xff, 0xff]);

/// What differs between two folders; empty when they are identical.
pub struct Outcome {
    pub images: usize,
    pub differences: Vec<String>,
}

fn names(dir: &Path) -> Result<BTreeSet<String>, String> {
    let mut out = BTreeSet::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let name = entry.map_err(|e| format!("{}: {e}", dir.display()))?.file_name().to_string_lossy().into_owned();
        if name.ends_with(".png") {
            out.insert(name);
        }
    }
    if out.is_empty() {
        return Err(format!("{} holds no image", dir.display()));
    }
    Ok(out)
}

fn open(path: &Path) -> Result<RgbaImage, String> {
    Ok(image::open(path).map_err(|e| format!("{}: {e}", path.display()))?.to_rgba8())
}

/// Compares `before` with `after`; with `diff`, writes there an image of each different pair
/// with the different pixels marked. `Err` when the two could not be compared.
pub fn compare(before: &Path, after: &Path, diff: Option<&Path>) -> Result<Outcome, String> {
    let (a, b) = (names(before)?, names(after)?);
    let mut differences = Vec::new();
    for name in a.symmetric_difference(&b) {
        let side = if a.contains(name) { "before" } else { "after" };
        differences.push(format!("{name}: only in {side}"));
    }
    for name in a.intersection(&b) {
        let (x, mut y) = (open(&before.join(name))?, open(&after.join(name))?);
        if x.dimensions() != y.dimensions() {
            differences.push(format!("{name}: size {:?} before, {:?} after", x.dimensions(), y.dimensions()));
            continue;
        }
        let (mut count, mut min, mut max) = (0u64, (u32::MAX, u32::MAX), (0, 0));
        for (px, py, p) in x.enumerate_pixels() {
            if p != y.get_pixel(px, py) {
                count += 1;
                min = (min.0.min(px), min.1.min(py));
                max = (max.0.max(px), max.1.max(py));
                y.put_pixel(px, py, MARK);
            }
        }
        if count == 0 {
            continue;
        }
        differences.push(format!("{name}: {count} pixel(s) differ, inside x {}..={}, y {}..={}", min.0, max.0, min.1, max.1));
        if let Some(dir) = diff {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            y.save(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(Outcome { images: a.union(&b).count(), differences })
}

/// Exit codes: 0 identical, 1 differences (a missing file is one), 2 could not compare.
fn code(result: &Result<Outcome, String>) -> u8 {
    match result {
        Ok(o) if o.differences.is_empty() => 0,
        Ok(_) => 1,
        Err(_) => 2,
    }
}

/// The `compare` subcommand: prints what differs and returns the exit code.
pub fn command(before: &Path, after: &Path, diff: Option<&Path>) -> ExitCode {
    let result = compare(before, after, diff);
    match &result {
        Ok(o) => {
            for line in &o.differences {
                println!("{line}");
            }
            println!("{} images, {} different", o.images, o.differences.len());
        }
        Err(why) => eprintln!("could not compare: {why}"),
    }
    ExitCode::from(code(&result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Two folders with one small image each, removed when dropped.
    struct Folders(PathBuf);

    impl Folders {
        fn new(test: &str) -> Folders {
            let root = std::env::temp_dir().join(format!("wdc-shots-compare-{}-{test}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for side in ["a", "b"] {
                std::fs::create_dir_all(root.join(side)).unwrap();
                RgbaImage::from_pixel(8, 6, Rgba([10, 20, 30, 255])).save(root.join(side).join("x.png")).unwrap();
            }
            Folders(root)
        }
        fn run(&self) -> Result<Outcome, String> {
            compare(&self.0.join("a"), &self.0.join("b"), None)
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn identical_folders_give_0() {
        let f = Folders::new("same");
        assert_eq!(code(&f.run()), 0);
    }

    #[test]
    fn one_pixel_changed_by_one_level_gives_1_and_names_it() {
        let f = Folders::new("pixel");
        let path = f.0.join("b").join("x.png");
        let mut img = open(&path).unwrap();
        img.put_pixel(3, 2, Rgba([10, 21, 30, 255]));
        img.save(&path).unwrap();
        let result = f.run();
        assert_eq!(code(&result), 1);
        assert_eq!(result.unwrap().differences, ["x.png: 1 pixel(s) differ, inside x 3..=3, y 2..=2"]);
    }

    #[test]
    fn a_missing_file_gives_1() {
        let f = Folders::new("missing");
        std::fs::copy(f.0.join("a").join("x.png"), f.0.join("a").join("y.png")).unwrap();
        let result = f.run();
        assert_eq!(code(&result), 1);
        assert_eq!(result.unwrap().differences, ["y.png: only in before"]);
    }

    #[test]
    fn an_empty_folder_gives_2() {
        let f = Folders::new("empty");
        std::fs::remove_file(f.0.join("b").join("x.png")).unwrap();
        assert_eq!(code(&f.run()), 2);
    }
}
