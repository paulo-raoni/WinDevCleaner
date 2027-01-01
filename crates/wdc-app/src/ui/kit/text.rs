//! The texts of rules: what they write between backticks (a command, a path) is drawn in the
//! monospace font, without the backticks. And the title of a page.

use std::borrow::Cow;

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
    /// The text as it is, backticks and all: a name, not a rule's text.
    pub plain: bool,
    /// The smaller title of a request in a low window.
    pub low: bool,
}

/// A title as it is laid out `width` wide: what [`title`] draws and [`title_height`] measures. A
/// word wider than that breaks.
fn title_job(density: Density, text: &str, colour: Color32, width: f32, options: TitleOptions<'_>) -> LayoutJob {
    let font = if options.low { Text::Title } else { Text::Head }.font(density);
    let mut job = if options.plain {
        LayoutJob::single_section(text.to_string(), TextFormat { font_id: font, color: colour, valign: Align::Center, ..Default::default() })
    } else {
        code(text, font, colour)
    };
    job.wrap.max_width = width.max(1.0);
    if let Some(rows) = options.max_rows {
        job.wrap.max_rows = rows;
    }
    job
}

/// The title of a page or of a request: one heading, named by the whole of its text.
pub fn title(ui: &mut Ui, density: Density, text: &str, options: TitleOptions<'_>) -> Response {
    let colour = options.colour.unwrap_or_else(|| Palette::of(ui).text);
    let job = title_job(density, text, colour, ui.available_width(), options);
    let whole = options.spoken.map_or_else(|| job.text.clone(), str::to_string);
    let job_joins = job.text.contains('\u{a0}');
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    // What is drawn is a short form of `spoken`: cut, or another text.
    if let Some(spoken) = options.spoken.filter(|spoken| galley.elided || galley.job.text != *spoken) {
        shortened(ui, &galley.job.text, spoken);
    }
    let mut label = egui::Label::new(galley).show_tooltip_when_elided(false);
    // What is copied holds no character that only joins.
    if job_joins {
        label = label.selectable(false);
    }
    let response = ui.add(label);
    // Not a second `widget_info`: it leaves the label's value, and on the frame of a click it is
    // passed over.
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Heading);
        node.set_label(whole.as_str());
        node.clear_value();
    });
    response
}

/// `text` as it is to be wrapped in `width`: where a line would end between a size's figure and
/// its unit, the two are joined by a no-break space. Its name keeps the plain text.
pub fn whole_sizes<'a>(ui: &Ui, text: &'a str, font: FontId, width: f32) -> Cow<'a, str> {
    let galley = ui.painter().layout(text.to_string(), font, Color32::PLACEHOLDER, width);
    let unit = |word: &str| ["B", "KB", "MB", "GB", "TB"].contains(&word.trim_end_matches(['.', ',', ':', ';', ')']));
    let rows: Vec<String> = galley.rows.iter().map(|r| r.text()).collect();
    let parted = rows.windows(2).any(|w| {
        w[0].trim_end().ends_with(|c: char| c.is_ascii_digit()) && w[1].split_whitespace().next().is_some_and(unit)
    });
    if !parted {
        return Cow::Borrowed(text);
    }
    let mut out = String::new();
    for (n, word) in text.split(' ').enumerate() {
        if n > 0 {
            let joined = out.ends_with(|c: char| c.is_ascii_digit()) && unit(word);
            out.push(if joined { '\u{a0}' } else { ' ' });
        }
        out.push_str(word);
    }
    Cow::Owned(out)
}

/// The height [`title`] takes `width` wide.
pub fn title_height(ui: &Ui, density: Density, text: &str, width: f32, options: TitleOptions<'_>) -> f32 {
    let job = title_job(density, text, Color32::PLACEHOLDER, width, options);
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
    fn a_size_that_would_be_parted_is_kept_whole_and_another_text_is_left_alone() {
        let ctx = context();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = FontId::proportional(14.0);
            let text = "In amber, the quarantine: 3.40 GB";
            let width = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x;
            let narrow = width("In amber, the quarantine: 3.40 ") + 1.0;
            assert_eq!(whole_sizes(ui, text, font.clone(), narrow), "In amber, the quarantine: 3.40\u{a0}GB");
            assert!(matches!(whole_sizes(ui, text, font.clone(), width(text) + 1.0), Cow::Borrowed(_)));
        })
        .drop_without_applying_deltas();
    }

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
            height = title_height(ui, Density::Regular, text, width, options);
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
        let options = TitleOptions { max_rows: Some(1), spoken: Some("the whole of it"), ..Default::default() };
        let (rect, height, node, rows, elided) = drawn(&ctx, words, 200.0, options, vec![]);
        assert!(rows == 1 && elided && rect.height() == height, "{rect:?} {height} {rows}");
        assert_eq!(node.label(), Some("the whole of it"));
    }

    /// The texts a frame paints.
    fn painted(ctx: &egui::Context, text: &str, width: f32, options: TitleOptions<'_>) -> Vec<String> {
        let mut measured = 0.0;
        let mut taken = 0.0;
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(width);
            measured = title_height(ui, Density::Regular, text, width, options);
            taken = title(ui, Density::Regular, text, options).rect.height();
        });
        assert_eq!(taken, measured, "{text}");
        let texts = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        });
        let texts = texts.collect();
        out.drop_without_applying_deltas();
        texts
    }

    #[test]
    fn a_plain_title_keeps_its_backticks_drawn_spoken_and_measured() {
        let ctx = context();
        let name = "demo `x` folder";
        let plain = TitleOptions { plain: true, ..Default::default() };
        assert_eq!(painted(&ctx, name, 400.0, plain), [name]);
        let (.., node, _, _) = drawn(&ctx, name, 400.0, plain, vec![]);
        assert_eq!(node.label(), Some(name));
        // A width where the two backticks take one more row.
        let name = "`demo` `demo` `demo` `demo`";
        let (marked, height) = (0..400).find_map(|w| {
            let width = 100.0 + w as f32;
            let (_, marked, ..) = drawn(&ctx, name, width, TitleOptions::default(), vec![]);
            let (rect, height, ..) = drawn(&ctx, name, width, plain, vec![]);
            assert_eq!(rect.height(), height, "{width}");
            (height > marked).then_some((marked, height))
        }).expect("a width where they differ");
        assert!(height > marked);
    }
}
