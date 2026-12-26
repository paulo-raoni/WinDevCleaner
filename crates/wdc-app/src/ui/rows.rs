//! What the System items, Programs and Agent screens are drawn with, so that the three look
//! alike: the column, the finding, the groups, the rows and what a row opens to.
//!
//! The states drawn are the final ones: nothing here moves yet.

use std::sync::Arc;

use eframe::egui::{
    self, accesskit::Role, pos2, text::LayoutJob, text::TextWrapping, vec2, Align, Color32, Layout, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, UiBuilder, WidgetInfo,
};

use super::super::kit::widgets::{self, Button};
use super::super::kit::{self, Density, Icon, Palette, Text};

/// The widest the column of a page gets.
const COLUMN: f32 = 860.0;
/// The room inside a row's left and right edges.
pub(in crate::ui) const PAD: f32 = 8.0;
/// Between the parts of a row.
const GAP: f32 = 12.0;
const CHEVRON: f32 = 12.0;
/// The share bar is drawn only in a column at least this wide.
const SHARE_FROM: f32 = 620.0;
/// The style of a page's finding. It becomes `Text::Title` once `ui/mod.rs` stops drawing the
/// page's title.
const FINDING: Text = Text::Figure;

/// Between the items of what a row opens to.
const BETWEEN: f32 = 6.0;

/// A row's height.
pub(in crate::ui) fn height(density: Density) -> f32 {
    density.pick(56.0, 44.0, 38.0)
}

/// Sets what follows the steps or a command 8 points from it.
pub(in crate::ui) fn apart(ui: &mut Ui) {
    ui.add_space(8.0 - BETWEEN);
}

/// The room the icon of a row takes: its plate, or in the smallest window the icon alone.
fn plate(density: Density) -> f32 {
    density.pick(36.0, 28.0, 16.0)
}

/// From a row's right edge to the right edge of its figure, and of a group's.
const fn figure_inset() -> f32 {
    PAD + CHEVRON + GAP
}

/// The width of the page's column, inside `ui`.
pub(in crate::ui) fn column_width(ui: &Ui) -> f32 {
    (ui.available_width() - kit::gutter()).min(COLUMN)
}

/// The page's column, against the page's left edge: under the title that `ui/mod.rs` draws; it
/// is centred once that title goes. At Regular `head` stays and `list` scrolls; in smaller
/// windows all of it is one scroll. The scroll bar stands beside the column, and its room is
/// always kept free, so that opening a row never shifts it. `offset` moves the list there; the offset drawn is returned.
pub(in crate::ui) fn column(
    ui: &mut Ui,
    density: Density,
    id: &'static str,
    offset: Option<f32>,
    head: impl FnOnce(&mut Ui),
    list: impl FnOnce(&mut Ui),
) -> f32 {
    let width = column_width(ui);
    let own = |ui: &mut Ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 0.0;
    };
    let mut head = Some(head);
    if density == Density::Regular {
        ui.scope(|ui| {
            own(ui);
            if let Some(head) = head.take() {
                head(ui);
            }
        });
    }
    let mut area = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]);
    let drawn = egui::Id::unique(("column-drawn", id));
    if let Some(offset) = wheel_beside(ui, drawn, offset).or(offset) {
        area = area.vertical_scroll_offset(offset);
    }
    let shown = ui.scope(|ui| {
        ui.set_max_width(width + kit::gutter());
        kit::scroll(ui, area, |ui| {
            ui.vertical(|ui| {
                own(ui);
                if let Some(head) = head.take() {
                    head(ui);
                }
                list(ui);
            });
        })
    });
    let out = shown.inner;
    let max = (out.content_size.y - out.inner_rect.height()).max(0.0);
    ui.data_mut(|d| d.insert_temp(drawn, Column { area: out.id, rect: shown.response.rect, max }));
    out.state.clamped_offset().y
}

/// The column's list, as last drawn.
#[derive(Clone, Copy)]
struct Column {
    area: egui::Id,
    /// With its scroll bar.
    rect: Rect,
    /// The farthest it scrolls.
    max: f32,
}

/// The wheel on the page beside the list moves the list as it does over it: where the list goes,
/// from `offset` or from where it stands. The page is what `ui` is clipped to, without the strip
/// and the navigation.
fn wheel_beside(ui: &Ui, drawn: egui::Id, offset: Option<f32>) -> Option<f32> {
    let delta = ui.input(|i| i.smooth_scroll_delta().y);
    let column = ui.data(|d| d.get_temp::<Column>(drawn))?;
    let beside = ui.is_enabled() && ui.rect_contains_pointer(ui.clip_rect()) && !ui.rect_contains_pointer(column.rect);
    if delta == 0.0 || !beside {
        return None;
    }
    let from = offset.or_else(|| egui::scroll_area::State::load(ui.ctx(), column.area).map(|s| s.clamped_offset().y))?;
    ui.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
    Some((from - delta).clamp(0.0, column.max))
}

/// `job` breaking a word anywhere when one is wider than the room there is.
fn broken(ui: &Ui, mut job: LayoutJob, room: f32) -> LayoutJob {
    let font = job.sections.first().map(|s| s.format.font_id.clone()).unwrap_or_default();
    let too_long = job
        .text
        .split(|c: char| c.is_whitespace() && c != '\u{a0}')
        .any(|word| ui.fonts_mut(|f| f.layout_no_wrap(word.to_owned(), font.clone(), Color32::PLACEHOLDER).size().x) > room);
    job.wrap.break_anywhere = too_long;
    job
}

/// A wrapped text, what is between backticks in monospace.
pub(in crate::ui) fn para(ui: &mut Ui, density: Density, text: &str, colour: Color32) -> Response {
    let job = broken(ui, kit::text::code(text, Text::Body.font(density), colour), ui.available_width());
    ui.add(egui::Label::new(job).wrap())
}

/// What a page found: the finding, the line under it, a red line when something is wrong, and at
/// the right, level with the finding, a quiet button.
pub(in crate::ui) fn finding(
    ui: &mut Ui,
    density: Density,
    title: &str,
    lead: Option<&str>,
    error: Option<&str>,
    button: Option<(bool, Button<'_>)>,
) -> Option<Response> {
    let p = Palette::of(ui);
    let width = ui.available_width();
    let size = button.as_ref().map(|(_, b)| b.measure(ui, width / 2.0));
    let words = width - size.map_or(0.0, |s| s.x + GAP);
    let mut response = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.vertical(|ui| {
            ui.set_width(words);
            ui.spacing_mut().item_spacing.y = 2.0;
            let job = broken(ui, kit::text::code(title, FINDING.font(density), p.text), ui.available_width());
            ui.add(egui::Label::new(job).wrap());
            if let Some(lead) = lead {
                para(ui, density, lead, p.text_2);
            }
            if let Some(error) = error {
                ui.horizontal_top(|ui| {
                    let (slot, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                    Icon::Alert.paint(ui.painter(), slot.center(), 14.0, p.red);
                    ui.vertical(|ui| para(ui, density, error, p.red));
                });
            }
        });
        if let Some((enabled, mut button)) = button {
            button.size = size;
            response = Some(ui.add_enabled(enabled, button));
        }
    });
    ui.add_space(under_finding(density));
    response
}

fn under_finding(density: Density) -> f32 {
    density.pick(14.0, 8.0, 4.0)
}

/// All the height a finding without a button takes in a column `width` wide, before it is drawn.
pub(in crate::ui) fn finding_height(ui: &Ui, density: Density, width: f32, title: &str, lead: Option<&str>, error: Option<&str>) -> f32 {
    let tall = |text: &str, style: Text, room: f32| {
        let mut job = broken(ui, kit::text::code(text, style.font(density), Color32::PLACEHOLDER), room);
        job.wrap.max_width = room;
        ui.fonts_mut(|f| f.layout_job(job).size().y)
    };
    let mut height = tall(title, FINDING, width);
    if let Some(lead) = lead {
        height += 2.0 + tall(lead, Text::Body, width);
    }
    if let Some(error) = error {
        height += 2.0 + tall(error, Text::Body, width - 16.0 - GAP).max(18.0);
    }
    height + under_finding(density)
}

/// The figure of a row or of a group.
#[derive(Clone, Debug)]
pub(in crate::ui) struct Figure {
    pub text: String,
    /// What assistive technology reads: the text, or more where the text is a sign.
    pub said: String,
    /// Words and clocks are small and quiet; a size is strong.
    pub quiet: bool,
    /// A colour of its own.
    pub colour: Option<Color32>,
}

impl Figure {
    pub fn size(text: String) -> Figure {
        Figure { said: text.clone(), text, quiet: false, colour: None }
    }

    pub fn words(text: String) -> Figure {
        Figure { said: text.clone(), text, quiet: true, colour: None }
    }

    fn rich(&self, density: Density, p: &Palette) -> egui::RichText {
        let (style, colour) = if self.quiet { (Text::Small, p.text_2) } else { (Text::Strong, p.text) };
        style.rich(density, self.text.clone()).color(self.colour.unwrap_or(colour))
    }

    fn font(&self, density: Density) -> egui::FontId {
        if self.quiet { Text::Small } else { Text::Strong }.font(density)
    }
}

/// The width of the figures' column of a screen: the widest it needs, and no more than a third
/// of a narrow window.
pub(in crate::ui) fn figure_width(ui: &Ui, density: Density, figures: &[Figure]) -> f32 {
    let widest = figures
        .iter()
        .map(|f| ui.fonts_mut(|fonts| fonts.layout_no_wrap(f.text.clone(), f.font(density), Color32::PLACEHOLDER).size().x))
        .fold(0.0, f32::max);
    widest.ceil().clamp(40.0, 150.0)
}

/// A real label for a figure, its right edge at the right edge of `rect`.
fn figure_label(ui: &mut Ui, id: egui::Id, rect: Rect, density: Density, figure: &Figure) {
    let p = Palette::of(ui);
    let builder = UiBuilder::new().id_salt(id).max_rect(rect).layout(Layout::right_to_left(Align::Center));
    let mut child = ui.new_child(builder);
    let label = egui::Label::new(figure.rich(density, &p)).selectable(false).sense(Sense::hover()).wrap_mode(egui::TextWrapMode::Extend);
    let response = child.add(label);
    if figure.said != figure.text {
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &figure.said));
    }
}

/// The dot of a group, or of a part of a bar: filled, or in high contrast an outline for what
/// is drawn as one.
pub(in crate::ui) fn dot(ui: &Ui, centre: egui::Pos2, colour: Color32, outline: bool) {
    let p = Palette::of(ui);
    if outline && p.high_contrast {
        ui.painter().circle_stroke(centre, 4.0, Stroke::new(1.5, colour));
    } else {
        ui.painter().circle_filled(centre, 4.5, colour);
    }
}

/// The room above a group's head and under it.
fn around(density: Density) -> (f32, f32) {
    (density.pick(14.0, 8.0, 4.0), density.pick(4.0, 2.0, 1.0))
}

/// The title of a group's head as laid out in a column `width` wide: its job, the width it has
/// and the height of the head's line.
fn head_title(ui: &Ui, density: Density, width: f32, title: &str, figure: Option<&Figure>) -> (LayoutJob, f32, f32) {
    let taken = figure.map_or(0.0, |f| {
        ui.fonts_mut(|fonts| fonts.layout_no_wrap(f.text.clone(), f.font(density), Color32::PLACEHOLDER).size().x) + GAP
    });
    let left = PAD + plate(density) + GAP;
    let title_width = (width - left - figure_inset() - taken).max(40.0);
    let job = LayoutJob::simple(title.to_owned(), Text::Heading.font(density), Palette::of(ui).text, title_width);
    let height = ui.fonts_mut(|f| f.layout_job(job.clone()).size().y).ceil().max(20.0);
    (job, title_width, height)
}

/// All the height a group's head takes, before it is drawn.
pub(in crate::ui) fn group_height(ui: &Ui, density: Density, width: f32, title: &str, figure: Option<&Figure>) -> f32 {
    let (above, under) = around(density);
    above + head_title(ui, density, width, title, figure).2 + under
}

/// A group's head: its dot, its title and, at the rows' right edge, its figure.
pub(in crate::ui) fn group(ui: &mut Ui, density: Density, (colour, outline): (Color32, bool), title: &str, figure: Option<&Figure>) {
    let p = Palette::of(ui);
    let (above, under) = around(density);
    ui.add_space(above);
    let width = ui.available_width();
    let (job, title_width, height) = head_title(ui, density, width, title, figure);
    let left = PAD + plate(density) + GAP;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    dot(ui, pos2(rect.left() + PAD + plate(density) / 2.0, rect.center().y), colour, outline);
    let at = Rect::from_min_size(pos2(rect.left() + left, rect.top()), vec2(title_width, height));
    let mut child = ui.new_child(UiBuilder::new().id_salt(("group", title)).max_rect(at).layout(Layout::left_to_right(Align::Center)));
    child.add(egui::Label::new(job).wrap());
    if let Some(figure) = figure {
        let at = Rect::from_min_max(pos2(rect.left(), rect.top()), pos2(rect.right() - figure_inset(), rect.bottom()));
        figure_label(ui, egui::Id::unique(("group-figure", title)), at, density, figure);
    }
    ui.add_space(under);
    ui.painter().hline(rect.x_range(), ui.cursor().top(), Stroke::new(1.0, p.border));
}

/// One row of the three screens.
pub(in crate::ui) struct Row<'a> {
    pub icon: Icon,
    pub colour: Color32,
    pub name: &'a str,
    /// The name as assistive technology reads it: whole, where `name` is a short form.
    pub said: &'a str,
    pub line: &'a str,
    pub figure: Option<Figure>,
    /// The width of the screen's column of figures.
    pub figure_width: f32,
    /// The part of the largest, for the bar.
    pub share: Option<f32>,
    pub open: bool,
}

pub(in crate::ui) struct Shown {
    pub response: Response,
    /// The row was closed when last drawn and is open now.
    opened: bool,
    /// The name or the line does not fit: what the row opens to begins with it whole.
    pub cut: bool,
}

fn one_line(ui: &Ui, text: &str, font: egui::FontId, colour: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = TextWrapping::truncate_at_width(width.max(1.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Whether the row that is drawn next is inside the clip.
pub(in crate::ui) fn next_in_view(ui: &Ui, density: Density) -> bool {
    ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height(density))))
}

/// The row: the whole of it is one button that opens and closes. Out of the clip it lays out no
/// text but its figure, unless it is open: what it opens to depends on what was cut.
pub(in crate::ui) fn row(ui: &mut Ui, id: egui::Id, density: Density, row: Row<'_>) -> Shown {
    let p = Palette::of(ui);
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), height(density)));
    let response = ui.interact(rect, id, Sense::click());
    let open = row.open;
    let was = ui.data_mut(|d| {
        let was = d.get_temp::<bool>(id.with("open"));
        d.insert_temp(id.with("open"), open);
        was
    });
    let in_view = ui.is_rect_visible(rect);

    let text_left = rect.left() + PAD + plate(density) + GAP;
    let figure_right = rect.right() - figure_inset();
    let figure_left = figure_right - row.figure_width;
    let share = row.share.filter(|_| rect.width() >= SHARE_FROM).map(|part| {
        let width = density.pick(140.0, 100.0, 80.0);
        (part, Rect::from_min_size(pos2(figure_left - GAP - width, rect.center().y - 3.0), vec2(width, 6.0)))
    });
    let texts = (in_view || open).then(|| {
        let room = share.map_or(figure_left, |(_, bar)| bar.left()) - GAP - text_left;
        let name = one_line(ui, row.name, Text::Strong.font(density), p.text, room);
        let line = (!row.line.is_empty()).then(|| one_line(ui, row.line, Text::Small.font(density), p.text_2, room));
        (name, line)
    });
    let cut = texts.as_ref().is_some_and(|(name, line)| name.elided || line.as_ref().is_some_and(|l| l.elided));

    // Whole; with the short form too where that one is cut on screen.
    let mut said = row.said.to_string();
    if texts.as_ref().is_some_and(|(name, _)| name.elided) && row.said != row.name {
        said = format!("{said}. {}", row.name);
    }
    if let Some(figure) = &row.figure {
        said = format!("{said}, {}", figure.said);
    }
    if !row.line.is_empty() {
        said = format!("{said}. {}", row.line);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &said));
    ui.ctx().accesskit_node_builder(id, |n| n.set_expanded(open));
    // Reached with the keyboard, it comes into view.
    if response.gained_focus() {
        response.scroll_to_me(None);
    }

    if let Some((name, line)) = texts.filter(|_| in_view) {
        let painter = ui.painter().clone();
        if response.contains_pointer() {
            let edge = if p.high_contrast { Stroke::new(1.0, p.border) } else { Stroke::NONE };
            painter.rect(rect, 8.0, p.card, edge, StrokeKind::Inside);
        }
        let icon_at = pos2(rect.left() + PAD + plate(density) / 2.0, rect.center().y);
        if density != Density::Tiny {
            let edge = if p.high_contrast { Stroke::new(1.0, p.border) } else { Stroke::NONE };
            painter.rect(Rect::from_center_size(icon_at, vec2(plate(density), plate(density))), 8.0, p.raised, edge, StrokeKind::Inside);
        }
        row.icon.paint(&painter, icon_at, density.pick(18.0, 15.0, 16.0), row.colour);
        let tall = name.size().y + line.as_ref().map_or(0.0, |l| l.size().y);
        let top = rect.center().y - tall / 2.0;
        let below = top + name.size().y;
        painter.galley(pos2(text_left, top), name, p.text);
        if let Some(line) = line {
            painter.galley(pos2(text_left, below), line, p.text_2);
        }
        if let Some((part, bar)) = share {
            let edge = if p.high_contrast { Stroke::new(1.0, p.border) } else { Stroke::NONE };
            painter.rect(bar, 3.0, p.track, edge, StrokeKind::Inside);
            let filled = (bar.width() * part.clamp(0.0, 1.0)).max(4.0);
            painter.rect_filled(Rect::from_min_size(bar.min, vec2(filled, bar.height())), 3.0, p.segments[0]);
        }
        chevron(&painter, pos2(rect.right() - PAD - CHEVRON / 2.0, rect.center().y), row.open, p.text_2);
        painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
        // Inside the row, so that the edge of the list never cuts it.
        let mut inside = response.clone();
        inside.rect = rect.shrink(4.0);
        widgets::focus_ring(ui, &inside);
    }
    // Always drawn, also out of sight: its text is what says the figure.
    if let Some(figure) = &row.figure {
        let at = Rect::from_min_max(pos2(figure_left, rect.top()), pos2(figure_right, rect.bottom()));
        figure_label(ui, id.with("figure"), at, density, figure);
    }
    Shown { response, cut, opened: open && was == Some(false) }
}

/// Pointing right, or down when open.
fn chevron(painter: &egui::Painter, at: egui::Pos2, open: bool, colour: Color32) {
    let points = if open { [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)] } else { [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)] };
    let stroke = Stroke::new(1.5, colour);
    painter.line_segment([at + points[0], at + points[1]], stroke);
    painter.line_segment([at + points[1], at + points[2]], stroke);
}

/// What an open row shows, its left edge on the row's text edge. On the frame the row opens it
/// comes into view, the row with it, or the row at the top when both do not fit.
pub(in crate::ui) fn details(ui: &mut Ui, density: Density, row: &Shown, inside: impl FnOnce(&mut Ui)) {
    let p = Palette::of(ui);
    let left = if density == Density::Tiny { PAD } else { PAD + plate(density) + GAP };
    let margin = egui::Margin { left: left as i8, right: PAD as i8, top: 6, bottom: 12 };
    let shown = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = BETWEEN;
        inside(ui);
    });
    let rect = shown.response.rect;
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
    if row.opened {
        let row = row.response.rect;
        let both = row.union(rect);
        let view = ui.clip_rect();
        if both.height() > view.height() || row.top() < view.top() {
            ui.scroll_to_rect(row, Some(Align::TOP));
        } else {
            ui.scroll_to_rect(both, None);
        }
    }
}

/// Numbered steps, their texts in one hanging column.
pub(in crate::ui) fn steps(ui: &mut Ui, density: Density, texts: &[&str]) {
    let p = Palette::of(ui);
    for (n, text) in texts.iter().enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            widgets::column(ui, 20.0, Layout::top_down(Align::Min), |ui| {
                ui.label(Text::Body.rich(density, format!("{}.", n + 1)).color(p.text_2));
            });
            ui.vertical(|ui| para(ui, density, text, p.text_2));
        });
    }
}

/// A small label above a monospace text that can be selected and copied.
pub(in crate::ui) fn value(ui: &mut Ui, density: Density, label: &str, text: &str) {
    let p = Palette::of(ui);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add(egui::Label::new(Text::Small.rich(density, label).color(p.text_3)).wrap());
        mono(ui, density, text);
    });
}

/// A monospace text that can be selected and copied.
pub(in crate::ui) fn mono(ui: &mut Ui, density: Density, text: &str) {
    let p = Palette::of(ui);
    let job = broken(ui, LayoutJob::simple(text.to_owned(), Text::Mono.font(density), p.text, ui.available_width()), ui.available_width());
    ui.add(egui::Label::new(job).selectable(true).wrap());
}
