//! Strictly two-dimensional focus movement (plan §4.1; the Rust form of
//! launcher/ui/src/core/navigation.ts): pressing a direction chooses the
//! nearest item whose centre lies in that direction. Items that line up with
//! the current one (overlap it across the movement axis) win outright; only
//! when none lies ahead does focus go to an item that does not line up (so
//! Right in a row of buttons of different widths stays on the row). If there
//! is none at all, focus stays.

/// An item's rectangle in window coordinates (logical pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect { x, y, width, height }
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// How much a sideways offset counts against a candidate, relative to distance.
const ALIGNMENT_WEIGHT: f32 = 2.0;
/// A candidate must lie at least this far ahead (logical pixels).
const MIN_AHEAD: f32 = 1.0;

/// The index of the item to focus after pressing `direction` on `current`.
pub fn next_index(boxes: &[Rect], current: usize, direction: Direction) -> usize {
    let Some(from) = boxes.get(current) else { return current };
    let (fx, fy) = from.center();
    let mut best = current;
    let mut best_score = f32::INFINITY;
    let mut best_aligned = false;
    for (index, rect) in boxes.iter().enumerate() {
        if index == current {
            continue;
        }
        let (cx, cy) = rect.center();
        let (dx, dy) = (cx - fx, cy - fy);
        let (ahead, sideways) = match direction {
            Direction::Right => (dx, dy),
            Direction::Left => (-dx, dy),
            Direction::Down => (dy, dx),
            Direction::Up => (-dy, dx),
        };
        if ahead <= MIN_AHEAD {
            continue;
        }
        // Items that overlap the current one across the movement axis count as aligned.
        let overlaps = match direction {
            Direction::Left | Direction::Right => rect.y < from.y + from.height && rect.y + rect.height > from.y,
            Direction::Up | Direction::Down => rect.x < from.x + from.width && rect.x + rect.width > from.x,
        };
        if best_aligned && !overlaps {
            continue;
        }
        let score = ahead + if overlaps { 0.0 } else { sideways.abs() * ALIGNMENT_WEIGHT };
        if (overlaps && !best_aligned) || score < best_score {
            best_score = score;
            best = index;
            best_aligned = overlaps;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rows: two narrow buttons, then a narrow and a very wide one
    /// (scripts/shell-contract.mjs checkNavigation).
    fn boxes() -> Vec<Rect> {
        vec![
            Rect::new(0.0, 0.0, 100.0, 80.0),
            Rect::new(120.0, 0.0, 100.0, 80.0),
            Rect::new(0.0, 100.0, 100.0, 80.0),
            Rect::new(120.0, 100.0, 900.0, 80.0),
        ]
    }

    #[test]
    fn right_from_the_narrow_button_stays_on_its_row() {
        assert_eq!(next_index(&boxes(), 2, Direction::Right), 3);
    }

    #[test]
    fn right_on_the_first_row_stays_on_it() {
        assert_eq!(next_index(&boxes(), 0, Direction::Right), 1);
    }

    #[test]
    fn left_from_the_wide_button_stays_on_its_row() {
        assert_eq!(next_index(&boxes(), 3, Direction::Left), 2);
    }

    #[test]
    fn down_reaches_the_next_row() {
        assert_eq!(next_index(&boxes(), 0, Direction::Down), 2);
    }

    #[test]
    fn nothing_ahead_keeps_the_focus() {
        assert_eq!(next_index(&boxes(), 0, Direction::Up), 0);
        assert_eq!(next_index(&boxes(), 0, Direction::Left), 0);
        assert_eq!(next_index(&[], 0, Direction::Down), 0);
    }

    #[test]
    fn an_item_that_does_not_line_up_is_used_when_none_does() {
        // A button above and to the right, not overlapping in x.
        let b = vec![Rect::new(0.0, 100.0, 100.0, 50.0), Rect::new(300.0, 0.0, 100.0, 50.0)];
        assert_eq!(next_index(&b, 0, Direction::Up), 1);
    }

    // Mutation testing (docs/testing/mutants.md): the edges of each rule.

    #[test]
    fn a_rectangle_holds_its_left_and_top_edges_but_not_its_right_and_bottom() {
        let r = Rect::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(r.center(), (25.0, 40.0));
        assert!(r.contains(10.0, 20.0));
        assert!(r.contains(39.9, 59.9));
        assert!(!r.contains(40.0, 30.0));
        assert!(!r.contains(20.0, 60.0));
        assert!(!r.contains(9.9, 30.0));
        assert!(!r.contains(20.0, 19.9));
    }

    #[test]
    fn the_nearest_item_in_line_wins_whatever_the_order() {
        let from = Rect::new(0.0, 0.0, 100.0, 100.0);
        let far = Rect::new(600.0, 0.0, 100.0, 100.0);
        let near = Rect::new(200.0, 0.0, 100.0, 100.0);
        assert_eq!(next_index(&[from, far, near], 0, Direction::Right), 2);
        assert_eq!(next_index(&[from, near, far], 0, Direction::Right), 1);
        // A tie goes to the first in tree order.
        let level = Rect::new(200.0, 50.0, 100.0, 100.0);
        assert_eq!(next_index(&[from, near, level], 0, Direction::Right), 1);
        assert_eq!(next_index(&[from, level, near], 0, Direction::Right), 1);
    }

    #[test]
    fn touching_edges_do_not_line_up() {
        // Rows: items just above and just below the current one, nearer than
        // the one in line far away.
        let from = Rect::new(0.0, 0.0, 100.0, 100.0);
        let below = Rect::new(200.0, 100.0, 100.0, 100.0);
        let above = Rect::new(200.0, -100.0, 100.0, 100.0);
        let far = Rect::new(600.0, 0.0, 100.0, 100.0);
        assert_eq!(next_index(&[from, below, far], 0, Direction::Right), 2);
        assert_eq!(next_index(&[from, above, far], 0, Direction::Right), 2);
        // Columns: items just left and just right of it.
        let right = Rect::new(100.0, 200.0, 100.0, 100.0);
        let left = Rect::new(-100.0, 200.0, 100.0, 100.0);
        let far = Rect::new(0.0, 600.0, 100.0, 100.0);
        assert_eq!(next_index(&[from, right, far], 0, Direction::Down), 2);
        assert_eq!(next_index(&[from, left, far], 0, Direction::Down), 2);
    }

    #[test]
    fn out_of_line_items_weigh_the_sideways_offset_double() {
        // Neither lines up: A is 100 ahead and 200 aside (score 500), B 350
        // ahead and 50 aside (450).
        let from = Rect::new(0.0, 0.0, 100.0, 20.0);
        let a = Rect::new(100.0, 200.0, 100.0, 20.0);
        let b = Rect::new(350.0, 50.0, 100.0, 20.0);
        assert_eq!(next_index(&[from, a, b], 0, Direction::Right), 2);
        // Left and Up mirror Right and Down.
        let from = Rect::new(1000.0, 1000.0, 100.0, 100.0);
        let left = Rect::new(700.0, 1000.0, 100.0, 100.0);
        let up = Rect::new(1000.0, 700.0, 100.0, 100.0);
        assert_eq!(next_index(&[from, up, left], 0, Direction::Left), 2);
        assert_eq!(next_index(&[from, left, up], 0, Direction::Up), 2);
        // An item barely ahead (1 px) is not ahead.
        let level = Rect::new(1001.0, 1000.0, 100.0, 100.0);
        assert_eq!(next_index(&[from, level], 0, Direction::Right), 0);
    }
}
