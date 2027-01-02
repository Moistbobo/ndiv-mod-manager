//! Which rows of a list are selected, by the usual rules for click, Shift+click and Ctrl+click.

use std::collections::{BTreeSet, HashSet};

#[derive(Debug, Default)]
pub struct Selection {
    keys: BTreeSet<String>,
    /// Where a Shift+click range starts.
    anchor: Option<String>,
}

impl Selection {
    pub fn contains(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn keys(&self) -> Vec<String> {
        self.keys.iter().cloned().collect()
    }

    /// A left click on `key`. `order` is the rows on screen, top to bottom.
    pub fn click(&mut self, key: &str, order: &[String], shift: bool, ctrl: bool) {
        let at = |k: &str| order.iter().position(|o| o == k);
        let from = self.anchor.as_deref().and_then(at);
        if shift && let (Some(a), Some(b)) = (from, at(key)) {
            if !ctrl {
                self.keys.clear();
            }
            self.keys.extend(order[a.min(b)..=a.max(b)].iter().cloned());
            return;
        }
        if !ctrl {
            self.keys.clear();
            self.keys.insert(key.to_owned());
        } else if !self.keys.remove(key) {
            self.keys.insert(key.to_owned());
        }
        self.anchor = Some(key.to_owned());
    }

    /// A right click: a row outside the selection replaces it. Returns whether it did.
    pub fn context(&mut self, key: &str) -> bool {
        if self.contains(key) {
            return false;
        }
        self.click(key, &[], false, false);
        true
    }

    pub fn all(&mut self, order: &[String]) {
        self.keys = order.iter().cloned().collect();
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.anchor = None;
    }

    /// Drops rows that are no longer shown, so nothing unseen is acted on.
    pub fn retain(&mut self, order: &[String]) {
        if self.keys.is_empty() {
            return;
        }
        let order: HashSet<&str> = order.iter().map(String::as_str).collect();
        self.keys.retain(|k| order.contains(k.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::Selection;

    fn rows() -> Vec<String> {
        ["a", "b", "c", "d", "e"].map(String::from).to_vec()
    }

    #[test]
    fn click_shift_and_ctrl() {
        let order = rows();
        let mut s = Selection::default();
        s.click("b", &order, false, false);
        s.click("d", &order, true, false);
        assert_eq!(s.keys(), ["b", "c", "d"]);
        // A second range starts from the same row, and can go upwards.
        s.click("a", &order, true, false);
        assert_eq!(s.keys(), ["a", "b"]);
        s.click("d", &order, false, true);
        assert_eq!(s.keys(), ["a", "b", "d"]);
        s.click("a", &order, false, true);
        assert_eq!(s.keys(), ["b", "d"]);
        s.click("e", &order, false, false);
        assert_eq!(s.keys(), ["e"]);
    }

    #[test]
    fn right_click_keeps_a_selection_it_is_part_of() {
        let order = rows();
        let mut s = Selection::default();
        s.all(&order[..3]);
        assert!(!s.context("b"));
        assert_eq!(s.len(), 3);
        assert!(s.context("e"));
        assert_eq!(s.keys(), ["e"]);
    }

    #[test]
    fn hidden_rows_leave_the_selection() {
        let order = rows();
        let mut s = Selection::default();
        s.all(&order);
        s.retain(&order[1..3]);
        assert_eq!(s.keys(), ["b", "c"]);
        s.clear();
        assert!(s.is_empty());
    }
}
