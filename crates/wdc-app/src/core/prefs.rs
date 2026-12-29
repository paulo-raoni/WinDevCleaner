//! What the person chooses in Settings, kept between starts in `settings.json` in the app's data
//! folder. A choice not made is `null` and follows Windows.

use std::io::Write;
use std::path::Path;

use eframe::egui::{Theme, ThemePreference};
use serde_json::{json, Value};
use wdc_core::i18n::Lang;

use super::AppCore;

/// The file's name in the data folder, and the name it is written under before it takes that one.
pub(crate) const FILE: &str = "settings.json";
pub(crate) const TEMPORARY: &str = "settings.json.tmp";
const VERSION: u64 = 1;

/// The settings as the file holds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub language: Option<Lang>,
    pub theme: Option<Theme>,
    pub animate_tips: bool,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { language: None, theme: None, animate_tips: true }
    }
}

impl Prefs {
    /// What the file in `dir` holds. A file that is missing, cannot be read or is of another
    /// version gives the defaults; a field that is missing or wrong gives its own. Nothing is
    /// written.
    pub(crate) fn read(dir: &Path) -> Prefs {
        let mut prefs = Prefs::default();
        let Some(file) = std::fs::read(dir.join(FILE)).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()) else {
            return prefs;
        };
        if file["version"].as_u64() != Some(VERSION) {
            return prefs;
        }
        prefs.language = [Lang::En, Lang::PtBr].into_iter().find(|l| file["language"].as_str() == Some(l.tag()));
        prefs.theme = [Theme::Light, Theme::Dark].into_iter().find(|t| file["theme"].as_str() == Some(theme_tag(*t)));
        prefs.animate_tips = file["animate_tips"].as_bool().unwrap_or(prefs.animate_tips);
        prefs
    }

    /// Writes the whole file: to a temporary one in `dir`, which then takes the old one's place.
    pub(crate) fn write(&self, dir: &Path) -> std::io::Result<()> {
        let text = json!({
            "version": VERSION,
            "language": self.language.map(Lang::tag),
            "theme": self.theme.map(theme_tag),
            "animate_tips": self.animate_tips,
        })
        .to_string();
        std::fs::create_dir_all(dir)?;
        let temporary = dir.join(TEMPORARY);
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, dir.join(FILE))
    }
}

fn theme_tag(theme: Theme) -> &'static str {
    match theme {
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}

#[derive(Default)]
pub(crate) struct State {
    kept: Prefs,
    /// The latest write failed: the choices last while the app is open.
    failed: bool,
}

impl AppCore {
    /// What the person chose. `animate_tips` is what the tips are to obey.
    pub fn prefs(&self) -> Prefs {
        self.prefs.lock().unwrap().kept
    }

    pub(crate) fn prefs_not_saved(&self) -> bool {
        self.prefs.lock().unwrap().failed
    }

    /// Takes what the file held when the app opened, and its theme. The language is chosen
    /// before, with `--lang` over it.
    pub(crate) fn adopt_prefs(&self, kept: Prefs) {
        self.prefs.lock().unwrap().kept = kept;
        if let Some(theme) = kept.theme {
            self.ctx.set_theme(theme);
        }
    }

    pub fn choose_language(&self, lang: Lang) {
        *self.lang.lock().unwrap() = lang;
        self.keep(|p| p.language = Some(lang));
    }

    /// None follows Windows, also when it changes while the app is open.
    pub fn choose_theme(&self, theme: Option<Theme>) {
        self.ctx.set_theme(theme.map_or(ThemePreference::System, ThemePreference::from));
        self.keep(|p| p.theme = theme);
    }

    pub fn set_animate_tips(&self, on: bool) {
        self.keep(|p| p.animate_tips = on);
    }

    /// Changes one thing the file holds and writes it, where that changes it or the last write
    /// failed. The other fields stay as they were read, whatever is in use.
    fn keep(&self, change: impl FnOnce(&mut Prefs)) {
        {
            let mut state = self.prefs.lock().unwrap();
            let mut next = state.kept;
            change(&mut next);
            if next != state.kept || state.failed {
                state.kept = next;
                state.failed = next.write(&self.data_dir).is_err();
            }
        }
        self.ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(name: &str, text: &str) -> Prefs {
        let dir = wdc_testkit::fresh_dir(name);
        std::fs::write(dir.join(FILE), text).unwrap();
        let read = Prefs::read(&dir);
        // Reading never writes: the file stays as it was found.
        assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), text, "{name}");
        wdc_testkit::remove_tree(&dir);
        read
    }

    fn written(dir: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join(FILE)).unwrap()).unwrap()
    }

    #[test]
    fn what_is_written_is_read_back_whole_with_no_temporary_file_left() {
        let dir = wdc_testkit::fresh_dir("prefs-round");
        for prefs in [
            Prefs::default(),
            Prefs { language: Some(Lang::PtBr), theme: Some(Theme::Light), animate_tips: false },
            Prefs { language: Some(Lang::En), theme: Some(Theme::Dark), animate_tips: true },
        ] {
            prefs.write(&dir).unwrap();
            assert_eq!(Prefs::read(&dir), prefs);
            assert!(!dir.join(TEMPORARY).exists());
        }
        assert_eq!(written(&dir), json!({ "version": 1, "language": "en", "theme": "dark", "animate_tips": true }));
        Prefs::default().write(&dir).unwrap();
        assert_eq!(written(&dir), json!({ "version": 1, "language": null, "theme": null, "animate_tips": true }));
        wdc_testkit::remove_tree(&dir);
    }

    #[test]
    fn a_missing_broken_or_unknown_file_gives_the_defaults() {
        let dir = wdc_testkit::fresh_dir("prefs-missing");
        assert_eq!(Prefs::read(&dir), Prefs::default());
        assert!(!dir.join(FILE).exists());
        wdc_testkit::remove_tree(&dir);
        for (name, text) in [
            ("prefs-empty", ""),
            ("prefs-broken", "{\"version\":1,"),
            ("prefs-array", "[1]"),
            ("prefs-later", r#"{"version":2,"language":"pt-BR","theme":"dark","animate_tips":false}"#),
            ("prefs-none", r#"{"language":"pt-BR"}"#),
        ] {
            assert_eq!(holding(name, text), Prefs::default(), "{name}");
        }
    }

    #[test]
    fn a_partly_wrong_file_gives_what_is_right_in_it() {
        let read = holding("prefs-part", r#"{"version":1,"language":"fr","theme":"light","animate_tips":"no","other":1}"#);
        assert_eq!(read, Prefs { theme: Some(Theme::Light), ..Prefs::default() });
        let read = holding("prefs-part-2", r#"{"version":1,"language":"pt-BR","theme":7,"animate_tips":false}"#);
        assert_eq!(read, Prefs { language: Some(Lang::PtBr), theme: None, animate_tips: false });
    }

    #[test]
    fn a_write_that_fails_is_an_error_and_leaves_the_old_file() {
        let dir = wdc_testkit::fresh_dir("prefs-fail");
        let old = Prefs { language: Some(Lang::En), ..Prefs::default() };
        old.write(&dir).unwrap();
        std::fs::create_dir(dir.join(TEMPORARY)).unwrap();
        assert!(Prefs::default().write(&dir).is_err());
        assert_eq!(Prefs::read(&dir), old);
        wdc_testkit::remove_tree(&dir);
    }
}
