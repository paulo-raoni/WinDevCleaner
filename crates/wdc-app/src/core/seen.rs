//! Which items of a list the person has had on screen. The interface reports, frame by frame,
//! where each row was drawn and what of the window showed it; nothing here draws.

use eframe::egui::{Rect, Vec2};

use wdc_core::i18n::Lang;

/// How far a row may stick out sideways and still count as inside the visible rectangle.
const SIDE: f32 = 1.0;
/// Rounding allowed between two shown parts of a row, and at its ends.
const ROUNDING: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default)]
struct Row {
    size: Vec2,
    /// The part of the height shown so far, from the row's top. One interval.
    from: f32,
    to: f32,
    seen: bool,
}

/// The rows of a list of items, and which of them have been on screen whole. All of them are
/// kept; [`Seen::unseen`] may count only the first ones of each item.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    items: Vec<Vec<Row>>,
    /// How many rows of each item [`Seen::unseen`] counts: an item not named counts all.
    counted: Vec<usize>,
    /// The language the rows were last drawn in.
    words: Option<Lang>,
}

impl Seen {
    /// One entry per item: how many rows it has.
    pub fn new(rows: impl IntoIterator<Item = usize>) -> Seen {
        Seen { items: rows.into_iter().map(|n| vec![Row::default(); n]).collect(), counted: Vec::new(), words: None }
    }

    /// The same rows, of which [`Seen::unseen`] counts only the first `rows` of each item.
    pub fn counting(self, rows: usize) -> Seen {
        let counted = vec![rows; self.items.len()];
        Seen { counted, ..self }
    }

    /// The same rows, of which [`Seen::unseen`] counts the first `rows[i]` of item `i`.
    pub fn counting_each(self, rows: Vec<usize>) -> Seen {
        Seen { counted: rows, ..self }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// How many items have a counted row that was not shown whole yet.
    pub fn unseen(&self) -> usize {
        let counted = |n: usize| self.counted.get(n).copied().unwrap_or(usize::MAX);
        self.items.iter().enumerate().filter(|(n, rows)| !rows.iter().take(counted(*n)).all(|r| r.seen)).count()
    }

    /// Whether every row of every item was shown whole.
    pub fn all(&self) -> bool {
        self.items.iter().flatten().all(|r| r.seen)
    }

    /// The rows reported from now on are written in `lang`. In a new language a row is other
    /// text: what was shown of it in part is forgotten. A seen row stays seen.
    pub fn drawn_in(&mut self, lang: Lang) {
        if self.words.replace(lang).is_some_and(|before| before != lang) {
            self.items.iter_mut().flatten().filter(|r| !r.seen).for_each(|r| *r = Row::default());
        }
    }

    /// Row `row` of item `item` was drawn at `rect`, with `visible` the part of the window that
    /// showed the list. A seen row stays seen.
    #[allow(unused_mut, unused_assignments)]
    pub fn report(&mut self, item: usize, row: usize, rect: Rect, visible: Rect) {
        let Some(r) = self.items.get_mut(item).and_then(|rows| rows.get_mut(row)) else { return };
        if r.seen {
            return;
        }
        let size = rect.size();
        if (size - r.size).abs().max_elem() > ROUNDING {
            *r = Row { size, ..Row::default() };
        }
        let inside = rect.left() >= visible.left() - SIDE && rect.right() <= visible.right() + SIDE;
        let from = visible.top().max(rect.top()) - rect.top();
        let to = visible.bottom().min(rect.bottom()) - rect.top();
        if !inside || to <= from {
            return;
        }
        if r.to > r.from && from <= r.to + ROUNDING && to >= r.from - ROUNDING {
            r.from = r.from.min(from);
            r.to = r.to.max(to);
        } else {
            r.from = from;
            r.to = to;
        }
        let mut seen = true;
        // GUARD-BEGIN(approval-seen)
        seen = r.from <= ROUNDING && r.to >= size.y - ROUNDING;
        // GUARD-END(approval-seen)
        r.seen = seen;
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2};
    use wdc_testkit::guard_assert;

    use super::*;

    fn area() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0))
    }

    fn row(x: f32, y: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(150.0, height))
    }

    #[test]
    #[allow(unused_mut)]
    fn a_row_counts_only_once_its_whole_height_was_shown() {
        let mut s = Seen::new([1]);
        s.report(0, 0, row(0.0, 90.0, 20.0), area());
        let half = s.unseen();
        guard_assert!("approval-seen", half == 1, "a row shown in part counts as seen");
        s.report(0, 0, row(0.0, 40.0, 20.0), area());
        assert_eq!(s.unseen(), 0);
        // It stays seen when it leaves the screen or changes size.
        s.report(0, 0, row(0.0, 500.0, 40.0), area());
        assert_eq!(s.unseen(), 0);
    }

    #[test]
    fn a_tall_row_is_covered_by_parts_that_touch() {
        let mut s = Seen::new([1]);
        s.report(0, 0, row(0.0, 0.0, 250.0), area());
        s.report(0, 0, row(0.0, -90.0, 250.0), area());
        assert_eq!(s.unseen(), 1);
        s.report(0, 0, row(0.0, -150.0, 250.0), area());
        assert_eq!(s.unseen(), 0);
    }

    #[test]
    fn parts_that_do_not_touch_and_a_new_size_start_again() {
        let mut s = Seen::new([1]);
        // The top, then the bottom, the middle never.
        s.report(0, 0, row(0.0, 0.0, 250.0), area());
        s.report(0, 0, row(0.0, -150.0, 250.0), area());
        assert_eq!(s.unseen(), 1);
        // The first half, then the second half of the row at another size.
        let mut s = Seen::new([1]);
        s.report(0, 0, row(0.0, 0.0, 150.0), area());
        s.report(0, 0, row(0.0, -90.0, 180.0), area());
        assert_eq!(s.unseen(), 1);
    }

    #[test]
    fn a_change_of_language_forgets_what_was_shown_in_part() {
        let mut s = Seen::new([1, 1]);
        s.drawn_in(Lang::En);
        // One row whole, and the top of another.
        s.report(0, 0, row(0.0, 0.0, 20.0), area());
        s.report(1, 0, row(0.0, 0.0, 150.0), area());
        // The same language again: what was shown is kept.
        s.drawn_in(Lang::En);
        let mut kept = s.clone();
        kept.report(1, 0, row(0.0, -50.0, 150.0), area());
        assert_eq!(kept.unseen(), 0);
        // Another one: the bottom alone does not complete the row, at the same size.
        s.drawn_in(Lang::PtBr);
        s.report(1, 0, row(0.0, -50.0, 150.0), area());
        assert_eq!(s.unseen(), 1, "the part shown in the other language counts");
        s.report(1, 0, row(0.0, 0.0, 150.0), area());
        assert_eq!(s.unseen(), 0, "and the row seen whole stayed seen");
    }

    #[test]
    fn one_row_alone_cut_sideways_is_not_seen() {
        // Out at the right, then out at the left: whole in height both times.
        for x in [60.0, -2.0] {
            let mut s = Seen::new([1]);
            s.report(0, 0, row(x, 0.0, 20.0), area());
            assert_eq!(s.unseen(), 1, "{x}");
        }
        let mut s = Seen::new([1]);
        s.report(0, 0, row(0.0, 0.0, 20.0), area());
        assert_eq!(s.unseen(), 0);
    }

    #[test]
    fn a_row_cut_sideways_is_not_seen_and_every_row_of_an_item_is_needed() {
        let mut s = Seen::new([2, 1]);
        s.report(0, 0, row(60.0, 0.0, 20.0), area());
        assert_eq!(s.unseen(), 2);
        s.report(0, 0, row(50.9, 0.0, 20.0), area());
        assert_eq!(s.unseen(), 2, "the second row is missing");
        s.report(0, 1, row(0.0, 20.0, 20.0), area());
        assert_eq!(s.unseen(), 1);
        s.report(7, 0, row(0.0, 0.0, 20.0), area());
        s.report(1, 3, row(0.0, 0.0, 20.0), area());
        assert_eq!(s.unseen(), 1, "rows that do not exist are ignored");
    }
}
