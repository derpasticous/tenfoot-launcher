//! The hidden admin combination (plan §4.13b): a sequence of actions pressed
//! at home, each within [`MAX_GAP`] of the last, opens the admin menu (which
//! asks for the 4-digit code).

use launcher_core::protocol::Action;

use crate::state::Millis;

/// Longest pause between two presses of the combination.
pub const MAX_GAP: Millis = 1_500;

#[derive(Clone, Debug, Default)]
pub struct AdminSequence {
    sequence: Vec<Action>,
    recent: Vec<(Action, Millis)>,
}

impl AdminSequence {
    pub fn new(sequence: Vec<Action>) -> AdminSequence {
        AdminSequence { sequence, recent: Vec::new() }
    }

    /// True when this press completes the combination.
    pub fn press(&mut self, action: Action, now: Millis) -> bool {
        if self.sequence.is_empty() {
            return false;
        }
        if self.recent.last().is_some_and(|&(_, t)| now.saturating_sub(t) > MAX_GAP) {
            self.recent.clear();
        }
        self.recent.push((action, now));
        let extra = self.recent.len().saturating_sub(self.sequence.len());
        self.recent.drain(..extra);
        let done = self.recent.iter().map(|&(a, _)| a).eq(self.sequence.iter().copied());
        if done {
            self.recent.clear();
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::{Down, Left, Right, Up};

    fn konami() -> AdminSequence {
        AdminSequence::new(vec![Up, Up, Down, Down, Left, Right, Left, Right])
    }

    fn feed(s: &mut AdminSequence, presses: &[Action], start: Millis, gap: Millis) -> Vec<bool> {
        presses.iter().enumerate().map(|(i, &a)| s.press(a, start + i as Millis * gap)).collect()
    }

    #[test]
    fn completes_only_on_the_last_press() {
        let mut s = konami();
        let got = feed(&mut s, &[Up, Up, Down, Down, Left, Right, Left, Right], 0, 300);
        assert_eq!(got.iter().filter(|&&d| d).count(), 1);
        assert!(got[7]);
    }

    #[test]
    fn extra_presses_before_it_do_not_matter() {
        let mut s = konami();
        let got = feed(&mut s, &[Up, Up, Up, Down, Down, Left, Right, Left, Right], 0, 300);
        assert!(got[8]);
    }

    #[test]
    fn a_long_pause_or_a_wrong_press_starts_again() {
        let mut s = konami();
        assert!(!feed(&mut s, &[Up, Up, Down, Down], 0, 300).contains(&true));
        assert!(!feed(&mut s, &[Left, Right, Left, Right], 5_000, 300).contains(&true));
        assert!(!feed(&mut s, &[Up, Up, Down, Down, Left, Left, Left, Right], 10_000, 300).contains(&true));
        assert!(!AdminSequence::default().press(Up, 0));
    }
}
