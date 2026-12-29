//! Message catalogue: every user-facing message in English and Brazilian Portuguese.
//!
//! One file per screen, plus `cli` and `engine`, so that work on one screen touches one file.
//! Each file is one `messages!` call, so an entry without both texts does not compile. A [`Msg`]
//! refers to a static entry and is named as an associated constant (`Msg::AppScan`); the same key
//! in two files does not compile. The list in `files!` declares the files and builds [`Msg::ALL`].
//! The fields of `Msg` are private, so no message can be made outside this module; inside it, write
//! messages only through the macro.
//!
//! Placeholders are written `{name}` and filled by [`Lang::fmt`]. JSON output for agents does not
//! go through this catalogue; it stays English and stable (plan, section 9 item 2).

/// Interface language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    PtBr,
}

impl Lang {
    /// Parses a `--lang` value: `en`, `pt-BR` (also `pt`, `pt_br`), case-insensitive.
    pub fn parse(s: &str) -> Option<Lang> {
        match s.to_ascii_lowercase().replace('_', "-").as_str() {
            "en" | "en-us" | "en-gb" | "english" => Some(Lang::En),
            "pt" | "pt-br" | "portugues" | "português" => Some(Lang::PtBr),
            _ => None,
        }
    }

    /// The language tag shown to humans and accepted by `--lang`.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::PtBr => "pt-BR",
        }
    }

    /// Follows the Windows display language: Portuguese uses pt-BR, everything else English.
    pub fn detect() -> Lang {
        if let Ok(v) = std::env::var("WDC_LANG") {
            if let Some(l) = Lang::parse(&v) {
                return l;
            }
        }
        #[cfg(windows)]
        {
            if crate::win::ui_language_is_portuguese() {
                return Lang::PtBr;
            }
            Lang::En
        }
        #[cfg(not(windows))]
        {
            let env = std::env::var("LANG").unwrap_or_default().to_ascii_lowercase();
            if env.starts_with("pt") {
                Lang::PtBr
            } else {
                Lang::En
            }
        }
    }

    /// The text of a message in this language.
    pub fn t(self, msg: Msg) -> &'static str {
        msg.text(self)
    }

    /// The text of a message with its `{name}` placeholders filled in.
    pub fn fmt(self, msg: Msg, args: &[(&str, &str)]) -> String {
        let mut out = msg.text(self).to_string();
        for (name, value) in args {
            out = out.replace(&format!("{{{name}}}"), value);
        }
        out
    }
}

/// A user-facing message.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Msg(&'static Entry);

#[derive(PartialEq, Eq, Hash)]
struct Entry {
    key: &'static str,
    en: &'static str,
    pt: &'static str,
}

impl Msg {
    /// The text of this message in `lang`.
    pub fn text(self, lang: Lang) -> &'static str {
        match lang {
            Lang::En => self.0.en,
            Lang::PtBr => self.0.pt,
        }
    }
}

/// Prints the key, such as `AppScan`.
impl std::fmt::Debug for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.key)
    }
}

/// The messages of one file: each key becomes `Msg::Key`, and `MESSAGES` lists them.
macro_rules! messages {
    ($($key:ident => $en:literal, $pt:literal;)*) => {
        #[allow(non_upper_case_globals)]
        impl $crate::i18n::Msg {
            $(pub const $key: $crate::i18n::Msg =
                $crate::i18n::Msg(&$crate::i18n::Entry { key: stringify!($key), en: $en, pt: $pt });)*
        }

        pub(super) const MESSAGES: &[$crate::i18n::Msg] = &[$($crate::i18n::Msg::$key),*];
    };
}

/// Declares the catalogue's files and joins their lists into `Msg::ALL`.
macro_rules! files {
    ($($file:ident),* $(,)?) => {
        $(mod $file;)*

        impl Msg {
            /// Every message, for completeness tests.
            pub const ALL: &'static [Msg] = &join::<{ 0 $(+ $file::MESSAGES.len())* }>(&[$($file::MESSAGES),*]);
        }
    };
}

const fn join<const N: usize>(lists: &[&[Msg]]) -> [Msg; N] {
    let mut out = [lists[0][0]; N];
    let (mut n, mut i) = (0, 0);
    while i < lists.len() {
        let mut j = 0;
        while j < lists[i].len() {
            out[n] = lists[i][j];
            n += 1;
            j += 1;
        }
        i += 1;
    }
    out
}

files!(cli, engine, frame, space, growth, explain, plan, approval, quarantine, system, programs, agent, notice, items, settings, tips, assistant);

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = s;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            match after.find('}') {
                Some(end) => {
                    out.push(after[..end].to_string());
                    rest = &after[end + 1..];
                }
                None => break,
            }
        }
        out.sort();
        out.dedup();
        out
    }

    #[test]
    fn every_message_has_both_languages_with_the_same_placeholders() {
        for &m in Msg::ALL {
            let en = m.text(Lang::En);
            let pt = m.text(Lang::PtBr);
            assert!(!en.trim().is_empty(), "{m:?} has no English text");
            assert!(!pt.trim().is_empty(), "{m:?} has no pt-BR text");
            assert_eq!(placeholders(en), placeholders(pt), "{m:?} placeholders differ");
        }
    }

    #[test]
    fn all_lists_each_message_once() {
        let mut seen = std::collections::HashSet::new();
        for &m in Msg::ALL {
            assert!(seen.insert(m.0.key), "{m:?} is in Msg::ALL more than once");
        }
    }

    #[test]
    fn fills_placeholders() {
        let s = Lang::PtBr.fmt(Msg::AppAgentConnected, &[("client", "Claude Code")]);
        assert_eq!(s, "Agente conectado: Claude Code");
    }

    #[test]
    fn parses_lang() {
        assert_eq!(Lang::parse("pt-BR"), Some(Lang::PtBr));
        assert_eq!(Lang::parse("PT_br"), Some(Lang::PtBr));
        assert_eq!(Lang::parse("en"), Some(Lang::En));
        assert_eq!(Lang::parse("fr"), None);
    }
}
