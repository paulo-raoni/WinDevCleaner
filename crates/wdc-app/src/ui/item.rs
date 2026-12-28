//! The head of a row as the list of a request draws it (`list.rs`, whose measures are copied
//! here), the fold under a page, and the empty page: for the screens whose open state the caller
//! holds.

use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, pos2, vec2, Color32, Rect, Sense, Stroke, StrokeKind, WidgetInfo};

use super::decide::keep_focus;
use super::kit::text::{code, TitleOptions};
use super::kit::widgets::{cap_middle, focus_ring, Button, Kind};
use super::kit::{self, Density, Icon, Palette, Text};
use super::list::toggled;

/// What a row's head says.
pub(super) struct Head {
    pub icon: Icon,
    pub name: String,
    /// The end of the path that tells the item from the others of its name.
    pub end: Option<String>,
    /// The one short sentence; a rule's words may write commands between backticks.
    pub line: Option<String>,
    /// The line is a path: monospace, as it is written, and named by whoever draws it.
    pub line_is_path: bool,
    pub size: Option<String>,
    /// The 7 days as steps beside the sentence: how many are over.
    pub steps: Option<u64>,
    /// A path that stays in sight under the sentence.
    pub path: Option<String>,
    /// `Some` draws the chevron, pointing by whether the row is open.
    pub chevron: Option<bool>,
    /// Room is kept at the right for a chevron, also where the row has none.
    pub column: bool,
    /// The width of the column left of the chevron, for a row's button; 0 where no row has one.
    pub aside: f32,
}

/// Where the pieces of a row are, from its width.
#[derive(Clone, Copy)]
pub(super) struct Measures {
    pub tile: f32,
    icon: f32,
    pub gap: f32,
    pub chevron: f32,
    pub pad: f32,
    /// From a row's left edge to its texts.
    pub text_x: f32,
}

impl Measures {
    pub(super) fn of(d: Density) -> Measures {
        let tile = d.pick(48.0, 38.0, 0.0);
        let icon = d.pick(22.0, 19.0, 16.0);
        let gap = d.pick(12.0, 8.0, 6.0);
        let text_x = if tile > 0.0 { tile } else { icon } + gap;
        Measures { tile, icon, gap, chevron: d.pick(16.0, 14.0, 12.0), pad: d.pick(10.0, 7.0, 3.0), text_x }
    }
}

/// A head laid out for one width.
pub(super) struct Laid {
    d: Density,
    m: Measures,
    icon: Icon,
    names: Vec<Arc<egui::Galley>>,
    line: Option<Arc<egui::Galley>>,
    size: Option<Arc<egui::Galley>>,
    steps: Option<u64>,
    path: Option<Arc<egui::Galley>>,
    chevron: Option<bool>,
    column: f32,
    aside: f32,
    /// The height of the head alone, without the padding and the path.
    pub head: f32,
    /// The height of the whole row.
    pub height: f32,
    /// What assistive technology is told: name, sentence, size and the path in sight.
    pub said: String,
}

/// The width of the 7 steps.
fn steps_width(d: Density) -> f32 {
    d.pick(116.0, 90.0, 56.0)
}

pub(super) fn lay(ui: &egui::Ui, d: Density, head: Head, width: f32) -> Laid {
    let p = Palette::of(ui);
    let m = Measures::of(d);
    let lay = |text: String, font: Text, colour, width: f32| ui.painter().layout(text, font.font(d), colour, width.max(1.0));
    let column = if head.column { m.gap + m.chevron } else { 0.0 };
    let aside = if head.aside > 0.0 { head.aside + m.gap } else { 0.0 };
    let size = head.size.clone().map(|s| ui.painter().layout_no_wrap(s, Text::Size.font(d), p.text));
    let size_width = size.as_ref().map_or(0.0, |s| s.size().x + m.gap);
    let text_width = (width - m.text_x - size_width - aside - column).max(40.0);
    // A name is never cut: what tells two items apart wraps whole.
    let mut names = Vec::new();
    match &head.end {
        Some(end) if d == Density::Regular => names.push(lay(format!("{}: {end}", head.name), Text::Name, p.text, text_width)),
        Some(end) => {
            names.push(lay(format!("{}:", head.name), Text::Name, p.text, text_width));
            names.push(lay(end.clone(), Text::Name, p.text, text_width));
        }
        None => names.push(lay(head.name.clone(), Text::Name, p.text, text_width)),
    }
    // The sentence may run under the size, which stands level with the name.
    let steps = head.steps.map_or(0.0, |_| steps_width(d) + m.gap);
    let line_width = (width - m.text_x - aside - column - steps).max(40.0);
    let line = head.line.as_ref().map(|line| {
        if head.line_is_path {
            lay(line.clone(), Text::OpenPath, p.text_2, line_width)
        } else if line.contains('`') {
            let mut job = code(line, Text::Line.font(d), p.text_2);
            job.wrap.max_width = line_width;
            ui.painter().layout_job(job)
        } else {
            lay(line.clone(), Text::Line, p.text_2, line_width)
        }
    });
    let path = head.path.as_ref().map(|path| lay(path.clone(), Text::OpenPath, p.text_2, width - m.text_x));
    let between = line.as_ref().map_or(0.0, |l| l.size().y + d.pick(5.0, 3.0, 1.0));
    let texts = names.iter().map(|g| g.size().y).sum::<f32>() + between;
    let button = if head.aside > 0.0 { d.pick(28.0, 24.0, 22.0) } else { 0.0 };
    let high = texts.max(m.tile).max(button).ceil();
    let under = path.as_ref().map_or(0.0, |g| g.size().y.ceil() + 4.0);
    let mut said = head.name.clone();
    if let Some(end) = &head.end {
        said = format!("{said}: {end}");
    }
    if let Some(line) = head.line.as_ref().filter(|_| !head.line_is_path) {
        said = format!("{said}, {}", line.replace('`', "").trim_end_matches('.'));
    }
    if let Some(size) = &head.size {
        said = format!("{said}, {size}");
    }
    if let Some(path) = &head.path {
        said = format!("{said}, {path}");
    }
    Laid {
        d,
        m,
        icon: head.icon,
        names,
        line,
        size,
        steps: head.steps,
        path,
        chevron: head.chevron,
        column,
        aside: head.aside,
        head: high,
        height: m.pad + high + under + m.pad,
        said,
    }
}

impl Laid {
    /// Where the right edge of a size is, from the row's right edge.
    fn size_in(&self) -> f32 {
        self.column + if self.aside > 0.0 { self.aside + self.m.gap } else { 0.0 }
    }

    /// The head's rectangle in the row's `rect`: from its tile to its last line.
    pub(super) fn header(&self, rect: Rect) -> Rect {
        Rect::from_min_size(pos2(rect.left(), rect.top() + self.m.pad), vec2(rect.width(), self.head))
    }

    /// Where the tile is, where the window has tiles.
    pub(super) fn tile(&self, rect: Rect) -> Option<Rect> {
        (self.m.tile > 0.0).then(|| Rect::from_min_size(pos2(rect.left(), rect.top() + self.m.pad), vec2(self.m.tile, self.m.tile)))
    }

    fn names_height(&self) -> f32 {
        self.names.iter().map(|g| g.size().y).sum()
    }

    fn between(&self) -> f32 {
        self.d.pick(5.0, 3.0, 1.0)
    }

    /// The top of the texts: where they are lower than the tile, they stand in its middle.
    fn first(&self, rect: Rect) -> f32 {
        let texts = self.names_height() + self.line.as_ref().map_or(0.0, |l| l.size().y + self.between());
        rect.top() + self.m.pad + ((self.head - texts) / 2.0).floor().max(0.0)
    }

    /// The row's centre line: the middle of the capitals of the name.
    fn level(&self, painter: &egui::Painter, rect: Rect) -> f32 {
        self.first(rect) + cap_middle(painter, Text::Name.font(self.d))
    }

    /// Where the line under the name is, where there is one.
    pub(super) fn line_at(&self, rect: Rect) -> Option<Rect> {
        let top = self.first(rect) + self.names_height() + self.between();
        self.line.as_ref().map(|l| Rect::from_min_size(pos2(rect.left() + self.m.text_x, top), l.size()))
    }

    /// The head down to the name and the size, over the line under them.
    pub(super) fn name_and_size(&self, painter: &egui::Painter, rect: Rect) -> Rect {
        let name = self.first(rect) + self.names_height();
        let size = self.size.as_ref().map_or(name, |s| self.level(painter, rect) - cap_middle(painter, Text::Size.font(self.d)) + s.size().y);
        Rect::from_min_max(self.header(rect).min, pos2(rect.right(), name.max(size)))
    }

    /// Where a button of this size stands: on the name's centre line, left of the chevron, and at
    /// the same place in every row.
    pub(super) fn button_at(&self, painter: &egui::Painter, rect: Rect, size: egui::Vec2) -> Rect {
        let top = (self.level(painter, rect) - size.y / 2.0).round();
        Rect::from_min_size(pos2(rect.right() - self.column - size.x, top), size)
    }

    /// Paints the row into `rect`; `response` gives its hover and focus.
    pub(super) fn paint(self, ui: &egui::Ui, rect: Rect, response: Option<&egui::Response>) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let p = Palette::of(ui);
        let (d, m) = (self.d, self.m);
        if response.is_some_and(|r| r.hovered()) {
            ui.painter().rect_filled(rect, d.pick(10.0, 8.0, 6.0), p.card);
        }
        let painter = ui.painter();
        let top = rect.top() + m.pad;
        let between = self.between();
        let first = self.first(rect);
        let level = self.level(painter, rect);
        if let Some(at) = self.tile(rect) {
            painter.rect_filled(at, d.pick(10.0, 8.0, 6.0), p.raised);
            self.icon.paint(painter, at.center(), m.icon, p.amber);
        } else {
            self.icon.paint(painter, pos2(rect.left() + m.icon / 2.0, level), m.icon, p.amber);
        }
        let put = |at: egui::Pos2, galley: Arc<egui::Galley>, colour: Color32| {
            if painter.clip_rect().intersects(Rect::from_min_size(at, galley.size())) {
                painter.galley(at, galley, colour);
            }
        };
        let right = rect.right() - self.size_in();
        let mut y = first;
        for galley in self.names {
            let height = galley.size().y;
            put(pos2(rect.left() + m.text_x, y), galley, p.text);
            y += height;
        }
        if let Some(line) = self.line {
            let at = pos2(rect.left() + m.text_x, y + between);
            let (wide, high) = (line.size().x, line.rows.first().map_or(0.0, |r| r.rect().height()));
            put(at, line, p.text_2);
            if let Some(filled) = self.steps {
                steps(ui, &p, pos2(at.x + wide + m.gap, at.y + ((high - 6.0) / 2.0).round()), steps_width(d), filled);
            }
        }
        if let Some(size) = self.size {
            put(pos2(right - size.size().x, level - cap_middle(painter, Text::Size.font(d))), size, p.text);
        }
        if let Some(path) = self.path {
            put(pos2(rect.left() + m.text_x, top + self.head + 4.0), path, p.text_2);
        }
        if let Some(open) = self.chevron {
            let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
            mark.paint(painter, pos2(rect.right() - m.chevron / 2.0, level), m.chevron, p.text_3);
        }
        if let Some(response) = response {
            focus_ring(ui, response);
        }
    }
}

/// The 7 days as 7 steps, the ones that are over filled.
fn steps(ui: &egui::Ui, p: &Palette, at: egui::Pos2, width: f32, filled: u64) {
    const APART: f32 = 2.0;
    let step = (width - 6.0 * APART) / 7.0;
    for n in 0..7_u64 {
        let rect = Rect::from_min_size(pos2(at.x + n as f32 * (step + APART), at.y), vec2(step, 6.0));
        if n < filled {
            ui.painter().rect_filled(rect, 3.0, p.amber);
        } else if p.high_contrast {
            ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, p.text), StrokeKind::Inside);
        } else {
            ui.painter().rect_filled(rect, 3.0, p.track);
        }
    }
}

/// A row that opens and closes: one Tab stop, also off screen, and a button that says whether it
/// is open.
pub(super) fn target(ui: &egui::Ui, id: egui::Id, rect: Rect, open: bool, said: &str) -> egui::Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, said));
    ui.ctx().accesskit_node_builder(id, |node| node.set_expanded(open));
    // Reached with the keyboard, it comes into view whole.
    if response.gained_focus() {
        ui.scroll_to_rect(rect.expand(4.0), None);
    }
    // As the rows of a list: Up and Down never take the focus off it. Tab does.
    keep_focus(ui, &response);
    response
}

/// The row under a page, under a hairline, that opens what is said of the whole. Returns whether
/// it was asked to open or close. `always`: it takes the Tab focus also off screen, and comes
/// into view with it; else only on screen, so that tabbing past it never scrolls the list to its
/// end.
pub(super) fn fold(ui: &mut egui::Ui, d: Density, id: egui::Id, label: &str, open: bool, always: bool) -> bool {
    let p = Palette::of(ui);
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    super::approval::separator(ui, p.border);
    let galley = ui.painter().layout_no_wrap(label.to_string(), Text::Section.font(d), p.text);
    let height = (galley.size().y + 2.0 * d.pick(10.0, 6.0, 3.0)).ceil();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.spacing_mut().item_spacing.y = spacing;
    let response = if always {
        target(ui, id, rect, open, label)
    } else {
        let reached = ui.is_rect_visible(rect) || ui.memory(|m| m.has_focus(id));
        let response = ui.interact(rect, id, if reached { Sense::click() } else { Sense::CLICK });
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        ui.ctx().accesskit_node_builder(id, |node| node.set_expanded(open));
        response
    };
    // Up and Down scroll the page: they never take the focus off this row. Tab does.
    keep_focus(ui, &response);
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(rect, d.pick(10.0, 8.0, 6.0), p.card);
        }
        let top = (rect.center().y - galley.size().y / 2.0).round();
        let level = top + cap_middle(ui.painter(), Text::Section.font(d));
        ui.painter().galley(pos2(rect.left(), top), galley, p.text);
        let chevron = Measures::of(d).chevron;
        let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
        mark.paint(ui.painter(), pos2(rect.right() - chevron / 2.0, level), chevron, p.text_3);
        focus_ring(ui, &response);
    }
    toggled(ui, &response, id, rect)
}

/// What an empty page says.
pub(super) struct Empty<'a> {
    pub icon: Icon,
    pub title: &'a str,
    pub line: &'a str,
    pub button: (Icon, &'a str),
}

/// An icon tile, a title, one sentence and a button, with what `extra` draws under them, together
/// in the middle of `area` both ways. `height` is what they took when last drawn. Returns whether
/// the button was pressed.
pub(super) fn empty(ui: &mut egui::Ui, d: Density, area: Rect, height: &mut f32, says: Empty<'_>, extra: impl FnOnce(&mut egui::Ui)) -> bool {
    let p = Palette::of(ui);
    let width = area.width().min(560.0);
    let top = area.top() + ((area.height() - *height) / 2.0).max(0.0).floor();
    let at = Rect::from_min_size(pos2(area.left() + ((area.width() - width) / 2.0).floor(), top), vec2(width, area.height()));
    let layout = egui::Layout::top_down(egui::Align::Center);
    let mut pressed = false;
    let shown = ui.scope_builder(egui::UiBuilder::new().max_rect(at).layout(layout), |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, d.pick(12.0, 6.0, 4.0));
        let side = d.pick(72.0, 52.0, 30.0);
        let (tile, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        ui.painter().rect_filled(tile, d.pick(16.0, 12.0, 8.0), p.raised);
        says.icon.paint(ui.painter(), tile.center(), side / 2.0, p.amber);
        kit::text::title(ui, d, says.title, TitleOptions::default());
        ui.add(egui::Label::new(Text::Lead.rich(d, says.line).color(p.text_2)).wrap().halign(egui::Align::Center));
        let button = Button { large: true, ..Button::new(Kind::Primary, says.button.0, says.button.1, d) };
        let button = ui.add(button);
        // Reached with the keyboard, it comes into view whole.
        if button.gained_focus() {
            ui.scroll_to_rect(button.rect.expand(4.0), None);
        }
        // Up and Down scroll the page: they never take the focus off it. Tab does.
        keep_focus(ui, &button);
        pressed = button.clicked();
        extra(ui);
    });
    let taken = shown.response.rect.height();
    if (taken - *height).abs() > 0.5 {
        *height = taken;
        ui.ctx().request_repaint();
    }
    ui.allocate_rect(shown.response.rect, Sense::hover());
    pressed
}
