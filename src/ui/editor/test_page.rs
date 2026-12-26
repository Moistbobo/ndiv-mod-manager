//! Draws part of an item's page without a window, to find and click its text.

use eframe::egui;
use ndiv_mod_manager::equipment::Document;

type Draw = Box<dyn FnMut(&mut egui::Ui, &mut Document)>;

pub(super) struct Page {
    ctx: egui::Context,
    pub(super) doc: Document,
    draw: Draw,
}

impl Page {
    pub(super) fn new(
        doc: Document,
        draw: impl FnMut(&mut egui::Ui, &mut Document) + 'static,
    ) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Self {
            ctx,
            doc,
            draw: Box::new(draw),
        }
    }

    fn run(&mut self, events: Vec<egui::Event>) -> egui::accesskit::TreeUpdate {
        let input = egui::RawInput {
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(700.0, 3000.0),
            )),
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input, |ui| (self.draw)(ui, &mut self.doc));
        out.textures_delta.clear();
        out.platform_output.accesskit_update.unwrap()
    }

    /// Each piece of text on the page, and where it is.
    pub(super) fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        self.run(events)
            .nodes
            .iter()
            // A label's text runs repeat its words.
            .filter(|(_, node)| node.role() != egui::accesskit::Role::TextRun)
            .filter_map(|(_, node)| {
                let words = node.label().or_else(|| node.value())?;
                let at = node.bounds()?;
                let middle = egui::pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
                Some((words.to_owned(), middle))
            })
            .collect()
    }

    pub(super) fn shows(&mut self, words: &str) -> bool {
        self.frame(vec![]).iter().any(|(w, _)| w == words)
    }

    /// The words of each label, once, without the text runs that egui adds for selecting them.
    pub(super) fn labels(&mut self) -> Vec<String> {
        self.run(vec![]);
        self.run(vec![])
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == egui::accesskit::Role::Label)
            .filter_map(|(_, node)| Some(node.label().or_else(|| node.value())?.to_owned()))
            .collect()
    }

    /// The number in each number box, and where the box is.
    pub(super) fn numbers(&mut self) -> Vec<(f64, egui::Pos2)> {
        self.run(vec![]);
        self.run(vec![])
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == egui::accesskit::Role::SpinButton)
            .filter_map(|(_, node)| {
                let at = node.bounds()?;
                let middle = egui::pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
                Some((node.numeric_value()?, middle))
            })
            .collect()
    }

    /// The text of each choice that is highlighted.
    pub(super) fn chosen(&mut self) -> Vec<String> {
        self.run(vec![])
            .nodes
            .iter()
            .filter(|(_, node)| node.toggled() == Some(egui::accesskit::Toggled::True))
            .filter_map(|(_, node)| Some(node.label().or_else(|| node.value())?.to_owned()))
            .filter(|words| !words.is_empty())
            .collect()
    }

    pub(super) fn click(&mut self, words: &str) {
        self.press(words, false);
    }

    /// Of several with the same words, clicks the lowest.
    pub(super) fn click_lowest(&mut self, words: &str) {
        self.press(words, true);
    }

    fn press(&mut self, words: &str, lowest: bool) {
        self.frame(vec![]);
        let found = self.frame(vec![]);
        // The nodes come in no set order, so the one is picked by where it is.
        let same = found.iter().filter(|(w, _)| w == words);
        let by_height =
            |a: &&(String, egui::Pos2), b: &&(String, egui::Pos2)| a.1.y.total_cmp(&b.1.y);
        let (_, pos) = if lowest {
            same.max_by(by_height)
        } else {
            same.min_by(by_height)
        }
        .expect(words);
        self.click_at(*pos);
    }

    pub(super) fn click_at(&mut self, pos: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        self.frame(vec![button(false)]);
    }
}
