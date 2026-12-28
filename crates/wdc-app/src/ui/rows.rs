//! What the System items, Programs and Agent screens are drawn with, so that the three look
//! alike and like the list of a request (`list.rs`): the centred column, the finding, the groups,
//! the rows and what a row opens to.

use std::sync::Arc;

use eframe::egui::{
    self, accesskit::Role, pos2, text::LayoutJob, text::TextWrapping, vec2, Align, Color32, Layout, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, UiBuilder, WidgetInfo,
};

use super::super::approval::separator;
use super::super::kit::widgets::{self, cap_middle, focus_ring, Button};
use super::super::kit::{self, motion, Density, Icon, Palette, Text};

/// The widest the column of a page gets.
const COLUMN: f32 = 760.0;
/// The share bar is drawn only in a column at least this wide.
const SHARE_FROM: f32 = 620.0;
/// Between the items of what a row opens to.
const BETWEEN: f32 = 6.0;

/// The measures of a row, the same as the list's.
#[derive(Clone, Copy)]
pub(in crate::ui) struct Shape {
    /// The square behind the icon; none in the smallest window.
    pub tile: f32,
    pub icon: f32,
    pub gap: f32,
    pub chevron: f32,
    /// Above and below the row.
    pub pad: f32,
    corner: f32,
    /// Between the name and the line under it.
    between: f32,
}

pub(in crate::ui) fn shape(d: Density) -> Shape {
    Shape {
        tile: d.pick(48.0, 38.0, 0.0),
        icon: d.pick(22.0, 19.0, 16.0),
        gap: d.pick(12.0, 8.0, 6.0),
        chevron: d.pick(16.0, 14.0, 12.0),
        pad: d.pick(10.0, 7.0, 3.0),
        corner: d.pick(10.0, 8.0, 6.0),
        between: d.pick(5.0, 3.0, 1.0),
    }
}

impl Shape {
    /// From a row's left edge to its texts.
    pub fn text_x(&self) -> f32 {
        self.lead() + self.gap
    }

    /// The width of the tile, or of the icon alone.
    fn lead(&self) -> f32 {
        if self.tile > 0.0 {
            self.tile
        } else {
            self.icon
        }
    }

    /// From a row's right edge to the right edge of its figure, and of a group's.
    pub fn figure_inset(&self) -> f32 {
        self.chevron + self.gap
    }
}

/// The height of one line of `style`.
fn line_height(ui: &Ui, density: Density, style: Text) -> f32 {
    ui.fonts_mut(|f| f.row_height(&style.font(density)))
}

/// What a row's texts take beside its tile: every row of a screen is this high.
fn head_height(ui: &Ui, density: Density) -> f32 {
    let s = shape(density);
    (line_height(ui, density, Text::Name) + s.between + line_height(ui, density, Text::Line)).max(s.tile).ceil()
}

/// A row's height, without the hairline over it.
pub(in crate::ui) fn height(ui: &Ui, density: Density) -> f32 {
    head_height(ui, density) + 2.0 * shape(density).pad
}

/// Sets what follows the steps or a command 8 points from it.
pub(in crate::ui) fn apart(ui: &mut Ui) {
    ui.add_space(8.0 - BETWEEN);
}

/// The width of the page's column, inside `ui`.
pub(in crate::ui) fn column_width(ui: &Ui) -> f32 {
    (ui.available_width() - kit::gutter()).min(COLUMN)
}

/// The rows of one list as they are drawn: which of them take the keyboard and how they come in.
pub(in crate::ui) struct List {
    id: egui::Id,
    /// What the list shows of itself.
    view: Rect,
    /// The nearest row above the view, as last drawn and as of this frame.
    above_was: Option<egui::Id>,
    above: Option<egui::Id>,
    /// The first row below the view.
    below: Option<egui::Id>,
    /// The place of the next row.
    index: usize,
    /// The clock the rows come in on, and whether motion is allowed. None: they are just there.
    enter: Option<(egui::Id, bool)>,
}

impl Default for List {
    /// A list of rows drawn by themselves: all of it in view, and nothing moves.
    fn default() -> List {
        let nowhere = egui::Id::unique("rows-alone");
        List { id: nowhere, view: Rect::EVERYTHING, above_was: None, above: None, below: None, index: 0, enter: None }
    }
}

impl List {
    fn begin(ui: &Ui, id: &'static str, enter: Option<(egui::Id, bool)>) -> List {
        let id = egui::Id::unique(("rows-above", id));
        let above_was = ui.data(|d| d.get_temp::<Option<egui::Id>>(id)).flatten();
        List { id, view: ui.clip_rect(), above_was, enter, ..List::default() }
    }

    fn end(self, ui: &Ui) {
        ui.data_mut(|d| d.insert_temp(self.id, self.above));
    }
}

/// The page's column, centred. At Regular `head` stays and `list` scrolls; in smaller windows all
/// of it is one scroll. The scroll bar stands beside the column, and its room is always kept free,
/// so that opening a row never shifts it. `offset` moves the list there; the offset drawn is
/// returned.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn column(
    ui: &mut Ui,
    density: Density,
    id: &'static str,
    offset: Option<f32>,
    enter: Option<(egui::Id, bool)>,
    head: impl FnOnce(&mut Ui),
    list: impl FnOnce(&mut Ui, &mut List),
) -> f32 {
    let (room, gutter) = (ui.available_width(), kit::gutter());
    let width = column_width(ui);
    // Where the margins do not hold the bar, the column and it take the room together.
    let outer = if (room - width) / 2.0 >= gutter { width } else { width + gutter };
    widgets::centred(ui, outer, |ui| {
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
            ui.set_max_width(width + gutter);
            kit::scroll(ui, area, |ui| {
                ui.vertical(|ui| {
                    own(ui);
                    if let Some(head) = head.take() {
                        head(ui);
                    }
                    let mut rows = List::begin(ui, id, enter);
                    list(ui, &mut rows);
                    rows.end(ui);
                });
            })
        });
        let out = shown.inner;
        let max = (out.content_size.y - out.inner_rect.height()).max(0.0);
        ui.data_mut(|d| d.insert_temp(drawn, Column { area: out.id, rect: shown.response.rect, max }));
        out.state.clamped_offset().y
    })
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

/// A wrapped text in `style`, what is between backticks in monospace.
pub(in crate::ui) fn para(ui: &mut Ui, density: Density, style: Text, text: &str, colour: Color32) -> Response {
    let job = broken(ui, kit::text::code(text, style.font(density), colour), ui.available_width());
    ui.add(egui::Label::new(job).wrap())
}

/// The finding's title, as `kit::text::title` draws it.
fn title_height(ui: &Ui, density: Density, title: &str, width: f32) -> f32 {
    kit::text::title_height(ui, density, title, width, Default::default())
}

/// Where the title and the button of a finding start, so that the middle of the button is level
/// with that of the title's first line.
fn level(ui: &Ui, density: Density, button: f32) -> (f32, f32) {
    let line = title_height(ui, density, "H", f32::INFINITY);
    (((button - line) / 2.0).max(0.0), ((line - button) / 2.0).max(0.0))
}

/// What a page found: the page's one heading, the line under it, a red line when something is
/// wrong, and at the right, level with the heading, a button.
pub(in crate::ui) fn finding(
    ui: &mut Ui,
    density: Density,
    title: &str,
    lead: Option<&str>,
    error: Option<&str>,
    button: Option<(bool, Button<'_>)>,
) -> Option<Response> {
    let p = Palette::of(ui);
    let s = shape(density);
    let width = ui.available_width();
    let size = button.as_ref().map(|(_, b)| b.measure(ui, width / 2.0));
    let words = width - size.map_or(0.0, |b| b.x + s.gap);
    let (title_top, button_top) = size.map_or((0.0, 0.0), |b| level(ui, density, b.y));
    let mut response = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = s.gap;
        ui.vertical(|ui| {
            ui.set_width(words);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(title_top);
            // A no-break space only keeps words together: the heading is named without it.
            let spoken = title.contains('\u{a0}').then(|| title.replace('\u{a0}', " "));
            let options = kit::text::TitleOptions { spoken: spoken.as_deref(), ..Default::default() };
            kit::text::title(ui, density, title, options);
            if let Some(lead) = lead {
                ui.add_space(2.0);
                para(ui, density, Text::Lead, lead, p.text_2);
            }
            if let Some(error) = error {
                ui.add_space(2.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (slot, _) = ui.allocate_exact_size(vec2(16.0, line_height(ui, density, Text::Lead)), Sense::hover());
                    Icon::Alert.paint(ui.painter(), slot.center(), 14.0, p.red);
                    ui.vertical(|ui| para(ui, density, Text::Lead, error, p.red));
                });
            }
        });
        if let Some((enabled, mut button)) = button {
            button.size = size;
            ui.vertical(|ui| {
                ui.add_space(button_top);
                response = Some(ui.add_enabled(enabled, button));
            });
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
    let tall = |text: &str, room: f32| {
        let mut job = broken(ui, kit::text::code(text, Text::Lead.font(density), Color32::PLACEHOLDER), room);
        job.wrap.max_width = room;
        ui.fonts_mut(|f| f.layout_job(job).size().y)
    };
    let mut height = title_height(ui, density, title, width);
    if let Some(lead) = lead {
        height += 2.0 + tall(lead, width);
    }
    if let Some(error) = error {
        height += 2.0 + tall(error, width - 20.0).max(line_height(ui, density, Text::Lead));
    }
    height + under_finding(density)
}

/// The figure of a row or of a group.
#[derive(Clone, Debug)]
pub(in crate::ui) struct Figure {
    pub text: String,
    /// What assistive technology reads: the text, or more where the text is a sign.
    pub said: String,
    /// Words and clocks are quiet; a size is strong.
    pub quiet: bool,
}

impl Figure {
    pub fn size(text: String) -> Figure {
        Figure { said: text.clone(), text, quiet: false }
    }

    pub fn words(text: String) -> Figure {
        Figure { said: text.clone(), text, quiet: true }
    }

    fn style(&self) -> Text {
        if self.quiet {
            Text::Line
        } else {
            Text::Size
        }
    }

    fn width(&self, ui: &Ui, density: Density) -> f32 {
        ui.fonts_mut(|f| f.layout_no_wrap(self.text.clone(), self.style().font(density), Color32::PLACEHOLDER).size().x).ceil()
    }
}

/// The widest of a screen's figures: the share bars end beside it.
pub(in crate::ui) fn figure_width(ui: &Ui, density: Density, figures: &[Figure]) -> f32 {
    figures.iter().map(|f| f.width(ui, density)).fold(0.0, f32::max)
}

/// A real label for a figure, its right edge at the right edge of `rect`.
fn figure_label(ui: &mut Ui, id: egui::Id, rect: Rect, density: Density, figure: &Figure) {
    let p = Palette::of(ui);
    let builder = UiBuilder::new().id_salt(id).max_rect(rect).layout(Layout::right_to_left(Align::Min));
    let mut child = ui.new_child(builder);
    let text = figure.style().rich(density, figure.text.clone()).color(if figure.quiet { p.text_2 } else { p.text });
    let label = egui::Label::new(text).selectable(false).sense(Sense::hover()).wrap_mode(egui::TextWrapMode::Extend);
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

/// A group's head: its dot, its title and, at the rows' figure edge, its figure.
pub(in crate::ui) fn group(ui: &mut Ui, density: Density, (colour, outline): (Color32, bool), title: &str, figure: Option<&Figure>) {
    let p = Palette::of(ui);
    let s = shape(density);
    let (above, under) = (density.pick(14.0, 8.0, 4.0), density.pick(4.0, 2.0, 1.0));
    ui.add_space(above);
    let width = ui.available_width();
    let taken = figure.map_or(0.0, |f| f.width(ui, density) + s.gap);
    let title_width = (width - s.text_x() - s.figure_inset() - taken).max(40.0);
    let job = LayoutJob::simple(title.to_owned(), Text::Section.font(density), p.text, title_width);
    let mut height = ui.fonts_mut(|f| f.layout_job(job.clone()).size().y).ceil();
    if let Some(figure) = figure {
        height = height.max(line_height(ui, density, figure.style()).ceil());
    }
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    dot(ui, pos2(rect.left() + s.lead() / 2.0, rect.center().y), colour, outline);
    let at = Rect::from_min_size(pos2(rect.left() + s.text_x(), rect.top()), vec2(title_width, height));
    let mut child = ui.new_child(UiBuilder::new().id_salt(("group", title)).max_rect(at).layout(Layout::left_to_right(Align::Center)));
    child.add(egui::Label::new(job).wrap());
    if let Some(figure) = figure {
        let line = line_height(ui, density, figure.style());
        let at = Rect::from_min_max(pos2(rect.left(), rect.center().y - line / 2.0), pos2(rect.right() - s.figure_inset(), rect.bottom()));
        figure_label(ui, egui::Id::unique(("group-figure", title)), at, density, figure);
    }
    ui.add_space(under);
}

/// One row of the three screens.
pub(in crate::ui) struct Row<'a> {
    pub icon: Icon,
    pub colour: Color32,
    pub name: &'a str,
    /// The name as assistive technology reads it: whole, where `name` is a short form.
    pub said: &'a str,
    /// The line under the name; a row with neither it nor a status centres its name.
    pub line: &'a str,
    /// A word in a colour of its own before the line, as a label of its own.
    pub status: Option<(&'a str, Color32)>,
    pub figure: Option<Figure>,
    /// The part of the largest, for the bar, and the widest figure the bar ends beside.
    pub share: Option<(f32, f32)>,
    pub open: bool,
}

pub(in crate::ui) struct Shown {
    pub response: Response,
    /// The row was clicked, or pressed with the keyboard while in sight.
    pub toggled: bool,
    /// The row was closed when last drawn and is open now.
    opened: bool,
    /// The name or the line does not fit: what the row opens to begins with it whole.
    pub cut: bool,
    /// The line does not fit, whether or not the name does.
    pub line_cut: bool,
}

fn one_line(ui: &Ui, job: LayoutJob, width: f32) -> Arc<egui::Galley> {
    let mut job = job;
    job.wrap = TextWrapping::truncate_at_width(width.max(1.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

/// The line under a name: the status, transparent here because its label is drawn over it, so
/// that what follows stands where the label ends, and then the line.
fn line_job(row: &Row<'_>, font: egui::FontId, ink: Color32) -> LayoutJob {
    let format = |color| egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
    let mut job = LayoutJob::default();
    if let Some((status, _)) = row.status {
        job.append(status, 0.0, format(Color32::TRANSPARENT));
        if !row.line.is_empty() {
            job.append(" \u{b7} ", 0.0, format(ink));
        }
    }
    job.append(row.line, 0.0, format(ink));
    job
}

/// Whether the row that is drawn next is inside the clip.
pub(in crate::ui) fn next_in_view(ui: &Ui, density: Density) -> bool {
    let at = ui.cursor().min + vec2(0.0, 1.0);
    ui.is_rect_visible(Rect::from_min_size(at, vec2(ui.available_width(), height(ui, density))))
}

/// The row, under a hairline: the whole of it is one button that opens and closes. Out of the
/// clip it lays out no text but its figure, unless it is open: what it opens to depends on what
/// was cut.
pub(in crate::ui) fn row(ui: &mut Ui, list: &mut List, id: egui::Id, density: Density, row: Row<'_>) -> Shown {
    let p = Palette::of(ui);
    separator(ui, p.border);
    let index = list.index;
    list.index += 1;
    match list.enter.filter(|_| next_in_view(ui, density)) {
        Some((clock, allowed)) => motion::enter(ui, clock, index, allowed, |ui| drawn(ui, list, id, density, row)),
        None => drawn(ui, list, id, density, row),
    }
}

fn drawn(ui: &mut Ui, list: &mut List, id: egui::Id, density: Density, row: Row<'_>) -> Shown {
    let p = Palette::of(ui);
    let s = shape(density);
    let head = head_height(ui, density);
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), head + 2.0 * s.pad));
    let in_view = ui.is_rect_visible(rect);
    // The keyboard stops on the rows in view, on the one it is on and on the nearest one past
    // each edge, so that it can go on. Off screen a row is still a button for assistive
    // technology (`CLICK` alone: no Tab stop).
    if rect.bottom() <= list.view.top() {
        list.above = Some(id);
    } else if rect.top() >= list.view.bottom() {
        list.below.get_or_insert(id);
    }
    let reached = in_view || list.above_was == Some(id) || list.below == Some(id) || ui.memory(|m| m.has_focus(id));
    let response = ui.interact(rect, id, if reached { Sense::click() } else { Sense::CLICK });
    let open = row.open;
    let was = ui.data_mut(|d| {
        let was = d.get_temp::<bool>(id.with("open"));
        d.insert_temp(id.with("open"), open);
        was
    });

    let text_left = rect.left() + s.text_x();
    let figure_right = rect.right() - s.figure_inset();
    let figure_width = row.figure.as_ref().map_or(0.0, |f| f.width(ui, density));
    let share = row.share.filter(|_| rect.width() >= SHARE_FROM);
    let bar = share.map(|(part, widest)| {
        let width = density.pick(140.0, 100.0, 80.0);
        (part, Rect::from_min_size(pos2(figure_right - widest - s.gap - width, rect.center().y - 3.0), vec2(width, 6.0)))
    });
    let line_under = !row.line.is_empty() || row.status.is_some();
    let texts = (in_view || open).then(|| {
        let name_end = bar.map_or(figure_right - figure_width, |(_, b)| b.left());
        let name = LayoutJob::simple_singleline(row.name.to_owned(), Text::Name.font(density), p.text);
        let name = one_line(ui, name, name_end - s.gap - text_left);
        // The line may run under the figure, which stands level with the name.
        let line_end = bar.map_or(figure_right, |(_, b)| b.left() - s.gap);
        let line = line_under.then(|| one_line(ui, line_job(&row, Text::Line.font(density), p.text_2), line_end - text_left));
        (name, line)
    });
    let line_cut = texts.as_ref().is_some_and(|(_, line)| line.as_ref().is_some_and(|l| l.elided));
    let cut = line_cut || texts.as_ref().is_some_and(|(name, _)| name.elided);

    let mut said = row.said.to_string();
    if let Some(figure) = &row.figure {
        said = format!("{said}, {}", figure.said);
    }
    let parts: Vec<&str> = row.status.map(|(status, _)| status).into_iter().chain((!row.line.is_empty()).then_some(row.line)).collect();
    if !parts.is_empty() {
        said = format!("{said}. {}", parts.join(" \u{b7} "));
    }
    if texts.is_some() && row.name != row.said {
        kit::text::shortened(ui, row.name, row.said);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &said));
    ui.ctx().accesskit_node_builder(id, |n| n.set_expanded(open));
    // Reached with the keyboard, it comes into view.
    if response.gained_focus() {
        response.scroll_to_me(None);
    }

    let name_height = line_height(ui, density, Text::Name);
    let under = if line_under { s.between + line_height(ui, density, Text::Line) } else { 0.0 };
    let top = rect.top() + s.pad;
    let first = top + ((head - name_height - under) / 2.0).floor().max(0.0);
    let painter = ui.painter().clone();
    // The middle of the name's capitals: the figure and the chevron stand on it.
    let level = first + cap_middle(&painter, Text::Name.font(density));
    let line_top = first + name_height + s.between;

    if let Some((name, line)) = texts.filter(|_| in_view) {
        if response.contains_pointer() {
            painter.rect_filled(rect, s.corner, p.card);
        }
        if s.tile > 0.0 {
            let at = Rect::from_min_size(pos2(rect.left(), top + (head - s.tile) / 2.0), vec2(s.tile, s.tile));
            let edge = if p.high_contrast { Stroke::new(1.0, p.border) } else { Stroke::NONE };
            painter.rect(at, s.corner, p.raised, edge, StrokeKind::Inside);
            row.icon.paint(&painter, at.center(), s.icon, row.colour);
        } else {
            row.icon.paint(&painter, pos2(rect.left() + s.icon / 2.0, level), s.icon, row.colour);
        }
        painter.galley(pos2(text_left, first), name, p.text);
        if let Some(line) = line {
            let width = line.size().x;
            painter.galley(pos2(text_left, line_top), line, p.text_2);
            if let Some((status, colour)) = row.status {
                let at = Rect::from_min_size(pos2(text_left, line_top), vec2(width, under));
                let mut child = ui.new_child(UiBuilder::new().id_salt(id.with("status")).max_rect(at).layout(Layout::left_to_right(Align::Min)));
                let label = egui::Label::new(Text::Line.rich(density, status).color(colour)).selectable(false).sense(Sense::hover());
                child.add(label.truncate().show_tooltip_when_elided(false));
            }
        }
        if let Some((part, bar)) = bar {
            widgets::share_bar(&painter, &p, bar, part, p.segments[0], false);
        }
        let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
        mark.paint(&painter, pos2(rect.right() - s.chevron / 2.0, level), s.chevron, p.text_3);
        focus_ring(ui, &response);
    }
    // Always drawn, also out of sight: its text is what says the figure.
    if let Some(figure) = &row.figure {
        let y = level - cap_middle(&painter, figure.style().font(density));
        let at = Rect::from_min_max(pos2(figure_right - figure_width, y), pos2(figure_right, rect.bottom()));
        figure_label(ui, id.with("figure"), at, density, figure);
    }
    let toggled = toggled(ui, &response, id, rect);
    Shown { response, toggled, cut, line_cut, opened: open && was == Some(false) }
}

/// Whether this frame toggles the row of this response, as `list.rs` has it.
fn toggled(ui: &Ui, response: &Response, id: egui::Id, rect: Rect) -> bool {
    if !response.clicked() {
        return false;
    }
    let visible = ui.is_rect_visible(rect);
    // A click asked by assistive technology is no key press.
    let assisted = ui.input(|i| i.has_accesskit_action_request(id, egui::accesskit::Action::Click));
    // A held key toggles once, and a row nobody sees is not toggled by a key.
    let by_key = !assisted && !response.clicked_by(egui::PointerButton::Primary);
    let pressed_anew = ui.input(|i| {
        i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, repeat: false, .. }))
    });
    if by_key && !(visible && pressed_anew) {
        return false;
    }
    if assisted && !visible {
        ui.scroll_to_rect(rect, None);
    }
    true
}

/// What an open row shows, standing in at the row's text edge. On the frame the row opens it
/// comes into view, the row with it, or the row at the top when both do not fit.
pub(in crate::ui) fn details(ui: &mut Ui, density: Density, row: &Shown, inside: impl FnOnce(&mut Ui)) {
    let s = shape(density);
    let margin = egui::Margin { left: s.text_x() as i8, right: s.figure_inset() as i8, top: 0, bottom: (s.pad + 4.0) as i8 };
    let shown = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = BETWEEN;
        inside(ui);
    });
    if row.opened {
        let rect = shown.response.rect;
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
                ui.label(Text::Line.rich(density, format!("{}.", n + 1)).color(p.text_2));
            });
            ui.vertical(|ui| para(ui, density, Text::Line, text, p.text_2));
        });
    }
}

/// A path or a command, which can be selected and copied.
pub(in crate::ui) fn mono(ui: &mut Ui, density: Density, text: &str) {
    let p = Palette::of(ui);
    let job = broken(ui, LayoutJob::simple(text.to_owned(), Text::OpenPath.font(density), p.text_2, ui.available_width()), ui.available_width());
    ui.add(egui::Label::new(job).selectable(true).wrap());
}

/// A path with its size at the right.
pub(in crate::ui) fn sized_path(ui: &mut Ui, density: Density, path: &str, size: &str) {
    let p = Palette::of(ui);
    let gap = shape(density).gap;
    let size = Text::OpenStrong.rich(density, size).color(p.text);
    let wide = ui.fonts_mut(|f| f.layout_no_wrap(size.text().to_owned(), Text::OpenStrong.font(density), Color32::PLACEHOLDER).size().x).ceil();
    let room = (ui.available_width() - wide - gap).max(1.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        widgets::column(ui, room, Layout::top_down(Align::Min), |ui| mono(ui, density, path));
        ui.add(egui::Label::new(size).wrap_mode(egui::TextWrapMode::Extend));
    });
}
