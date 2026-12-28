//! The sizes `wdc.exe` prints for people, in both languages: GB, MB and KB with the separators of
//! the language. Runs wherever the tests run: it only reads a fake user's folder.

use std::path::Path;
use std::process::Command;

use wdc_testkit::{fresh_dir, remove_tree};

/// Runs `wdc` over the fake user in `base` and returns what it printed for people.
fn wdc(base: &Path, lang: &str, args: &[&str]) -> String {
    let profile = base.join("u");
    let local = profile.join("AppData").join("Local");
    let out = Command::new(env!("CARGO_BIN_EXE_wdc"))
        .args(args)
        .args(["--lang", lang])
        .env("USERPROFILE", &profile)
        .env("APPDATA", profile.join("AppData").join("Roaming"))
        .env("LOCALAPPDATA", &local)
        .env("TEMP", local.join("Temp"))
        .env("WDC_DATA_DIR", base.join("data"))
        .output()
        .unwrap();
    assert!(out.status.success(), "wdc {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_human_output_writes_sizes_in_its_language() {
    for (lang, size, grew) in [("en", "1.50 MB", "+2.00 MB"), ("pt-BR", "1,50 MB", "+2,00 MB")] {
        let base = fresh_dir(&format!("units-cli-{lang}"));
        std::fs::create_dir_all(base.join("u").join("AppData").join("Local").join("Temp")).unwrap();
        let cache = base.join("u").join("AppData").join("Roaming").join("Code").join("CachedData");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("data.bin"), vec![7u8; 3 * 512 * 1024]).unwrap();
        let user = base.join("u").to_string_lossy().into_owned();
        let item = cache.to_string_lossy().into_owned();

        let mut printed = vec![wdc(&base, lang, &["scan", &user])];
        std::fs::write(base.join("u").join("more.bin"), vec![7u8; 2 * 1024 * 1024]).unwrap();
        wdc(&base, lang, &["scan", &user]);
        let diff = wdc(&base, lang, &["diff"]);
        assert!(diff.contains(grew), "{lang} diff: {diff}");
        printed.push(diff);
        printed.push(wdc(&base, lang, &["explain", &item]));
        printed.push(wdc(&base, lang, &["plan", &item]));
        for text in [&printed[0], &printed[2], &printed[3]] {
            assert!(text.contains(size), "{lang}: {text}");
        }
        for text in &printed {
            assert!(!["KiB", "MiB", "GiB", "TiB"].iter().any(|u| text.contains(u)), "{lang}: {text}");
            if lang == "pt-BR" {
                for unit in [" KB", " MB", " GB", " TB"] {
                    for (at, _) in text.match_indices(unit) {
                        let number = text[..at].rsplit(' ').next().unwrap_or_default();
                        assert!(!number.contains('.'), "a decimal point in Portuguese: {number}{unit} in {text}");
                    }
                }
            }
        }
        remove_tree(&base);
    }
}
