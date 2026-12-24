//! The texts of rules: what they write between backticks (a command, a path) is drawn in the
//! monospace font, without the backticks.

use eframe::egui::{text::LayoutJob, Align, Color32, FontFamily, FontId, TextFormat};

/// `text` in `font`, the pieces between backticks in monospace. A backtick without its pair stays.
pub fn code(text: &str, font: FontId, colour: Color32) -> LayoutJob {
    let mono = FontId::new(font.size - 1.0, FontFamily::Monospace);
    let format = |font_id: &FontId| TextFormat { font_id: font_id.clone(), color: colour, valign: Align::Center, ..Default::default() };
    let parts: Vec<&str> = text.split('`').collect();
    let mut job = LayoutJob::default();
    let mut add = |piece: &str, font: &FontId| {
        if !piece.is_empty() {
            job.append(piece, 0.0, format(font));
        }
    };
    for (n, part) in parts.iter().enumerate() {
        match (n % 2, n + 1 == parts.len()) {
            (0, _) => add(part, &font),
            (_, false) => add(part, &mono),
            (_, true) => {
                add("`", &font);
                add(part, &font);
            }
        }
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_between_backticks_is_monospace_and_the_backticks_are_gone() {
        let job = code("run `pip cache purge` or `x", FontId::proportional(13.0), Color32::WHITE);
        assert_eq!(job.text, "run pip cache purge or `x");
        let mono: Vec<&str> = job
            .sections
            .iter()
            .filter(|s| s.format.font_id.family == FontFamily::Monospace)
            .map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0])
            .collect();
        assert_eq!(mono, ["pip cache purge"]);
    }
}
