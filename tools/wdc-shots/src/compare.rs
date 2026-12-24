//! compare A B [LEVELS]: every image of folder A against the same name in folder B.
//! The clock of the activity panel is masked (the only intended difference between two runs);
//! LEVELS of 255 (1 unless given) are tolerated. Exit code 1 when an image differs by more than
//! that or in size, when the folders do not hold the same image names, or when one has none.
use image::RgbImage;
use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: compare A B [LEVELS]";
/// Width of the window in points; an image's scale is its width divided by this.
const WIDTH_POINTS: f32 = 1120.0;
/// Where the activity panel draws its clock, in points, in the approval images.
const CLOCK_X: Range<f32> = 745.0..815.0;
const CLOCK_Y: Range<f32> = 110.0..126.0;

#[derive(Debug, PartialEq)]
enum Verdict {
    Identical,
    /// Some pixels differ, none by more than the tolerated levels.
    Within {
        pixels: u32,
        max: u8,
    },
    Different {
        pixels: u32,
        max: u8,
    },
    SizeMismatch,
}

fn compare(name: &str, a: &RgbImage, b: &RgbImage, levels: u8) -> Verdict {
    if a.dimensions() != b.dimensions() {
        return Verdict::SizeMismatch;
    }
    let scale = a.width() as f32 / WIDTH_POINTS;
    let has_clock = name.starts_with("approval");
    let clock = |x: u32, y: u32| {
        has_clock && CLOCK_X.contains(&(x as f32 / scale)) && CLOCK_Y.contains(&(y as f32 / scale))
    };
    let (mut pixels, mut max) = (0, 0);
    for ((x, y, p), q) in a.enumerate_pixels().zip(b.pixels()) {
        let d = (0..3).fold(0, |m, i| p.0[i].abs_diff(q.0[i]).max(m));
        if d > 0 && !clock(x, y) {
            pixels += 1;
            max = max.max(d);
        }
    }
    if max == 0 {
        Verdict::Identical
    } else if max <= levels {
        Verdict::Within { pixels, max }
    } else {
        Verdict::Different { pixels, max }
    }
}

/// The names of the images of a folder; an error when it cannot be read or has none.
fn images(dir: &Path) -> Result<BTreeSet<String>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(dir).map_err(fail)? {
        let name = entry.map_err(fail)?.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".png") {
            names.insert(name.into_owned());
        }
    }
    if names.is_empty() {
        return Err(format!("{}: no image", dir.display()));
    }
    Ok(names)
}

/// The image names both folders hold; an error unless they hold exactly the same ones.
fn same_images(a: &Path, b: &Path) -> Result<BTreeSet<String>, String> {
    let (x, y) = (images(a)?, images(b)?);
    if x != y {
        let only = |p: &BTreeSet<String>, q: &BTreeSet<String>| {
            let names: Vec<&str> = p.difference(q).map(String::as_str).collect();
            if names.is_empty() {
                "none".to_string()
            } else {
                names.join(", ")
            }
        };
        return Err(format!(
            "different file names; only in {}: {}; only in {}: {}",
            a.display(),
            only(&x, &y),
            b.display(),
            only(&y, &x)
        ));
    }
    Ok(x)
}

/// Compares the two folders, printing each image that differs. True when none is beyond LEVELS.
fn run(a: &Path, b: &Path, levels: u8) -> Result<bool, String> {
    let (mut exact, mut near, mut bad) = (0, 0, 0);
    for name in same_images(a, b)? {
        let open = |d: &Path| {
            let path = d.join(&name);
            image::open(&path)
                .map(|i| i.to_rgb8())
                .map_err(|e| format!("{}: {e}", path.display()))
        };
        match compare(&name, &open(a)?, &open(b)?, levels) {
            Verdict::Identical => exact += 1,
            Verdict::Within { pixels, max } => {
                near += 1;
                println!("{name}: {pixels} px outside the clock, at most {max} of 255");
            }
            Verdict::Different { pixels, max } => {
                bad += 1;
                println!("{name}: {pixels} px outside the clock, at most {max} of 255");
            }
            Verdict::SizeMismatch => {
                bad += 1;
                println!("{name}: the sizes differ");
            }
        }
    }
    println!(
        "identical outside the clock: {exact}; within {levels} level(s): {near}; different: {bad}"
    );
    Ok(bad == 0)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (a, b, levels) = match args.as_slice() {
        [a, b] => (a, b, Ok(1)),
        [a, b, levels] => (a, b, levels.parse::<u8>()),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let Ok(levels) = levels else {
        eprintln!("LEVELS is a number from 0 to 255; {USAGE}");
        return ExitCode::from(2);
    };
    match run(Path::new(a), Path::new(b), levels) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    use std::path::PathBuf;

    const GREY: u8 = 100;

    fn blank(scale: u32) -> RgbImage {
        RgbImage::from_pixel(1120 * scale, 720 * scale, Rgb([GREY; 3]))
    }

    /// A blank image with one channel of one pixel raised by `by`.
    fn changed(scale: u32, x: u32, y: u32, by: u8) -> RgbImage {
        let mut img = blank(scale);
        img.put_pixel(x, y, Rgb([GREY, GREY, GREY + by]));
        img
    }

    fn verdict(name: &str, b: &RgbImage) -> Verdict {
        compare(name, &blank(1), b, 1)
    }

    const ONE_APART: Verdict = Verdict::Within { pixels: 1, max: 1 };
    const TWO_APART: Verdict = Verdict::Different { pixels: 1, max: 2 };

    #[test]
    fn identical_images() {
        assert_eq!(verdict("space.png", &blank(1)), Verdict::Identical);
    }

    #[test]
    fn one_level_apart_is_within_the_default() {
        assert_eq!(verdict("space.png", &changed(1, 10, 10, 1)), ONE_APART);
    }

    #[test]
    fn two_levels_apart_is_different_unless_two_are_tolerated() {
        let b = changed(1, 10, 10, 2);
        assert_eq!(verdict("space.png", &b), TWO_APART);
        assert_eq!(
            compare("space.png", &blank(1), &b, 2),
            Verdict::Within { pixels: 1, max: 2 }
        );
    }

    #[test]
    fn the_clock_is_masked_in_an_approval_image() {
        let b = changed(1, 780, 118, 2);
        assert_eq!(verdict("approval-en-dark-100.png", &b), Verdict::Identical);
    }

    #[test]
    fn the_same_difference_counts_in_another_state() {
        let b = changed(1, 780, 118, 2);
        assert_eq!(verdict("plan-en-dark-100.png", &b), TWO_APART);
    }

    #[test]
    fn the_boundary_pixels_of_the_mask() {
        let at = |x, y| verdict("approval.png", &changed(1, x, y, 2));
        for (x, y) in [(745, 110), (814, 110), (745, 125), (814, 125)] {
            assert_eq!(at(x, y), Verdict::Identical, "inside at {x},{y}");
        }
        for (x, y) in [(744, 118), (815, 118), (780, 109), (780, 126)] {
            assert_eq!(at(x, y), TWO_APART, "outside at {x},{y}");
        }
    }

    #[test]
    fn the_mask_follows_the_scale() {
        let at = |x, y| compare("approval.png", &blank(2), &changed(2, x, y, 2), 1);
        assert_eq!(at(1490, 220), Verdict::Identical);
        assert_eq!(at(1629, 251), Verdict::Identical);
        assert_eq!(at(1489, 220), TWO_APART);
        assert_eq!(at(1630, 251), TWO_APART);
    }

    #[test]
    fn different_sizes() {
        assert_eq!(verdict("space.png", &blank(2)), Verdict::SizeMismatch);
    }

    #[test]
    fn the_same_width_with_another_height() {
        let b = RgbImage::from_pixel(1120, 721, Rgb([GREY; 3]));
        assert_eq!(verdict("space.png", &b), Verdict::SizeMismatch);
    }

    #[test]
    fn a_small_difference_after_a_large_one_keeps_the_largest() {
        let mut b = changed(1, 10, 10, 50);
        b.put_pixel(20, 20, Rgb([GREY, GREY, GREY + 1]));
        assert_eq!(
            verdict("space.png", &b),
            Verdict::Different { pixels: 2, max: 50 }
        );
    }

    #[test]
    fn a_difference_only_in_red_or_only_in_green() {
        for channel in [0, 1] {
            let mut px = [GREY; 3];
            px[channel] += 2;
            let mut b = blank(1);
            b.put_pixel(10, 10, Rgb(px));
            assert_eq!(verdict("space.png", &b), TWO_APART, "channel {channel}");
        }
    }

    /// A folder of its own for one test, removed when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str, files: &[(&str, &RgbImage)]) -> Folder {
            let dir =
                std::env::temp_dir().join(format!("wdc-compare-{}-{test}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            for (name, img) in files {
                img.save(dir.join(name)).unwrap();
            }
            Folder(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn small() -> RgbImage {
        RgbImage::from_pixel(4, 4, Rgb([GREY; 3]))
    }

    #[test]
    fn folders_with_the_same_images_pass() {
        let (img, other) = (small(), RgbImage::from_pixel(4, 4, Rgb([0; 3])));
        let a = Folder::new("same-a", &[("x.png", &img)]);
        let b = Folder::new("same-b", &[("x.png", &img)]);
        let c = Folder::new("same-c", &[("x.png", &other)]);
        assert_eq!(run(&a.0, &b.0, 1), Ok(true));
        assert_eq!(run(&a.0, &c.0, 1), Ok(false));
    }

    #[test]
    fn a_name_in_only_one_folder_fails() {
        let img = small();
        let a = Folder::new("names-a", &[("x.png", &img)]);
        let b = Folder::new("names-b", &[("x.png", &img), ("y.png", &img)]);
        for (p, q) in [(&a, &b), (&b, &a)] {
            let e = run(&p.0, &q.0, 1).unwrap_err();
            assert!(
                e.contains("different file names") && e.contains("y.png"),
                "{e}"
            );
        }
    }

    #[test]
    fn a_folder_with_no_image_fails() {
        let a = Folder::new("empty-a", &[]);
        let b = Folder::new("empty-b", &[]);
        let e = run(&a.0, &b.0, 1).unwrap_err();
        assert!(e.ends_with("no image"), "{e}");
    }

    #[test]
    fn a_folder_that_is_not_there_fails() {
        let a = Folder::new("gone-a", &[("x.png", &small())]);
        assert!(run(&a.0, &a.0.join("nothing"), 1).is_err());
    }

    #[test]
    fn images_of_different_sizes_fail() {
        let a = Folder::new("size-a", &[("x.png", &small())]);
        let b = Folder::new(
            "size-b",
            &[("x.png", &RgbImage::from_pixel(5, 4, Rgb([GREY; 3])))],
        );
        assert_eq!(run(&a.0, &b.0, 1), Ok(false));
    }

    #[test]
    fn a_broken_image_fails_without_a_panic() {
        let a = Folder::new("broken-a", &[("x.png", &small())]);
        let b = Folder::new("broken-b", &[]);
        std::fs::write(b.0.join("x.png"), "not a png").unwrap();
        assert!(run(&a.0, &b.0, 1).is_err());
    }
}
