//! The texts of rules: what they write between backticks (a command, a path) is drawn in the
//! monospace font, without the backticks. And the title of a page.

use eframe::egui::{self, accesskit::Role, text::LayoutJob, Align, Color32, FontFamily, FontId, Response, TextFormat, Ui};

use super::{Density, Palette, Text};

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

/// What a [`title`] may be told besides its text.
#[derive(Clone, Copy, Debug, Default)]
pub struct TitleOptions<'a> {
    /// The palette's text colour when none.
    pub colour: Option<Color32>,
    /// The whole text, where a short form is drawn.
    pub spoken: Option<&'a str>,
    /// Capped with an ellipsis.
    pub max_rows: Option<usize>,
}

/// A title as it is laid out `width` wide: what [`title`] draws and [`title_height`] measures. A
/// word wider than that breaks.
fn title_job(ui: &Ui, density: Density, text: &str, colour: Color32, width: f32, max_rows: Option<usize>) -> LayoutJob {
    let font = Text::Title.font(density);
    let mut job = code(text, font.clone(), colour);
    let width = width.max(1.0);
    let too_long = job
        .text
        .split(|c: char| c.is_whitespace() && c != '\u{a0}')
        .any(|word| ui.fonts_mut(|f| f.layout_no_wrap(word.to_owned(), font.clone(), Color32::PLACEHOLDER).size().x) > width);
    job.wrap.max_width = width;
    job.wrap.break_anywhere = too_long;
    if let Some(rows) = max_rows {
        job.wrap.max_rows = rows;
    }
    job
}

/// The title of a page or of a request: one heading, named by the whole of its text.
pub fn title(ui: &mut Ui, density: Density, text: &str, options: TitleOptions<'_>) -> Response {
    let colour = options.colour.unwrap_or_else(|| Palette::of(ui).text);
    let job = title_job(ui, density, text, colour, ui.available_width(), options.max_rows);
    let whole = options.spoken.map_or_else(|| job.text.clone(), str::to_string);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let response = ui.add(egui::Label::new(galley).show_tooltip_when_elided(false));
    // Not a second `widget_info`: it leaves the label's value, and on the frame of a click it is
    // passed over.
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Heading);
        node.set_label(whole.as_str());
        node.clear_value();
    });
    response
}

/// The height [`title`] takes `width` wide.
pub fn title_height(ui: &Ui, density: Density, text: &str, width: f32, max_rows: Option<usize>) -> f32 {
    let job = title_job(ui, density, text, Color32::PLACEHOLDER, width, max_rows);
    ui.fonts_mut(|f| f.layout_job(job)).size().y
}

/// Declares that `short` is drawn in this frame for `whole`, so that a test can ask a text cut
/// with an ellipsis to be reachable whole by one widget. Outside tests it does nothing.
pub fn shortened(ui: &Ui, short: &str, whole: &str) {
    #[cfg(test)]
    {
        let pass = ui.ctx().cumulative_pass_nr();
        ui.ctx().data_mut(|d| {
            let said = d.get_temp_mut_or_default::<Shortened>(shortened_id());
            if said.0 != pass {
                *said = (pass, Vec::new());
            }
            said.1.push((short.to_string(), whole.to_string()));
        });
    }
    #[cfg(not(test))]
    let _ = (ui, short, whole);
}

/// The pass, and each short form drawn in it with its whole.
#[cfg(test)]
type Shortened = (u64, Vec<(String, String)>);

#[cfg(test)]
fn shortened_id() -> egui::Id {
    egui::Id::unique("wdc-kit-shortened")
}

/// What was declared in the pass that `ui` is in.
#[cfg(test)]
pub(crate) fn declared(ui: &Ui) -> Vec<(String, String)> {
    let pass = ui.ctx().cumulative_pass_nr();
    let said = ui.ctx().data(|d| d.get_temp::<Shortened>(shortened_id())).unwrap_or_default();
    if said.0 == pass {
        said.1
    } else {
        Vec::new()
    }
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

    /// One frame of a title `width` wide, with `events`; its response's rect, the height
    /// measured for it, the node and the galley's rows and cut.
    fn drawn(
        ctx: &egui::Context,
        text: &str,
        width: f32,
        options: TitleOptions<'_>,
        events: Vec<egui::Event>,
    ) -> (egui::Rect, f32, egui::accesskit::Node, usize, bool) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))),
            events,
            ..Default::default()
        };
        let (mut rect, mut height, mut id) = (egui::Rect::NOTHING, 0.0, egui::Id::unique("none"));
        let out = ctx.run_ui(input, |ui| {
            ui.set_width(width);
            height = title_height(ui, Density::Regular, text, width, options.max_rows);
            let response = title(ui, Density::Regular, text, options);
            (rect, id) = (response.rect, response.id);
        });
        let update = out.platform_output.accesskit_update.clone().expect("accesskit");
        let mut shape = (0, false);
        for s in &out.shapes {
            if let egui::Shape::Text(t) = &s.shape {
                shape = (t.galley.rows.len(), t.galley.elided);
            }
        }
        out.drop_without_applying_deltas();
        let node = update.nodes.into_iter().find(|n| n.0 == id.accesskit_id()).expect("the node").1;
        (rect, height, node, shape.0, shape.1)
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.set_fonts(super::super::fonts::definitions());
        ctx.enable_accesskit();
        drawn(&ctx, "warm", 400.0, TitleOptions::default(), vec![]);
        ctx
    }

    #[test]
    fn a_title_is_one_heading_named_whole_with_no_value_also_on_a_clicks_frame() {
        let ctx = context();
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let (rect, ..) = drawn(&ctx, "Run `demo` now", 400.0, TitleOptions::default(), vec![]);
        let at = rect.center();
        for events in [vec![], vec![egui::Event::PointerMoved(at), button(at, true)], vec![button(at, false)]] {
            let (.., node, _, _) = drawn(&ctx, "Run `demo` now", 400.0, TitleOptions::default(), events);
            assert_eq!((node.role(), node.label(), node.value()), (Role::Heading, Some("Run demo now"), None));
        }
    }

    #[test]
    fn a_title_is_as_high_as_it_measures_breaks_a_long_word_and_caps_its_rows() {
        let ctx = context();
        let long = "demo-".repeat(3) + &"x".repeat(80);
        let (rect, height, _, rows, elided) = drawn(&ctx, &long, 200.0, TitleOptions::default(), vec![]);
        assert!(rect.width() <= 200.5 && rows > 2 && !elided, "{rect:?} {rows}");
        assert_eq!(rect.height(), height);
        let words = "one two three four five six seven eight nine ten eleven twelve";
        let options = TitleOptions { max_rows: Some(1), spoken: Some("the whole of it"), colour: None };
        let (rect, height, node, rows, elided) = drawn(&ctx, words, 200.0, options, vec![]);
        assert!(rows == 1 && elided && rect.height() == height, "{rect:?} {height} {rows}");
        assert_eq!(node.label(), Some("the whole of it"));
    }
}
