//! The page of a patch of `data/beta_kinds.json`: a tab for each BETA class, with its health and
//! movement, attacks and armour.

use std::ops::RangeInclusive;

use eframe::egui::{self, Align, Layout, RichText, vec2};
use ndiv_mod_manager::equipment::{
    BETA_KINDS, BETA_PARTS, BETA_ROUNDS, BETA_SPECS, BetaCard, BetaRanges, BetaSpec, BetaUnit,
    Document,
};
use ndiv_mod_manager::text;

use super::{TWO_COLUMNS_FROM, VALUE_W, card, trimmed};
use crate::ui::theme::Palette;

const LABEL_W: f32 = 130.0;
/// The armour table's column of part names.
const PART_W: f32 = 90.0;

pub(super) fn cards(ui: &mut egui::Ui, doc: &mut Document, ranges: &BetaRanges) {
    let id = ui.make_persistent_id("beta_kind");
    let mut kind: &'static str = ui.data(|d| d.get_temp(id)).unwrap_or(BETA_KINDS[0].0);
    ui.horizontal_wrapped(|ui| {
        for (tab, name) in BETA_KINDS {
            if ui.selectable_label(kind == tab, name()).clicked() {
                kind = tab;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, kind));
    let class = Class { kind, ranges };
    // A number half typed on one tab must not land in the next one's class.
    ui.push_id(kind, |ui| {
        if ui.available_width() < TWO_COLUMNS_FROM {
            class.body_cards(ui, doc);
            class.armour_card(ui, doc);
            return;
        }
        ui.columns(2, |columns| {
            class.body_cards(&mut columns[0], doc);
            class.armour_card(&mut columns[1], doc);
        });
    });
}

/// The class of the open tab.
#[derive(Clone, Copy)]
struct Class<'a> {
    kind: &'static str,
    ranges: &'a BetaRanges,
}

impl Class<'_> {
    fn path<'p>(self, tail: &[&'p str]) -> Vec<&'p str> {
        let mut path = vec!["kinds", self.kind];
        path.extend_from_slice(tail);
        path
    }

    fn has(self, doc: &Document, tail: &[&str]) -> bool {
        let path = self.path(tail);
        doc.game_value(&path).is_some_and(|v| v.is_number())
    }

    fn specs(self, doc: &Document, card: BetaCard) -> Vec<&'static BetaSpec> {
        BETA_SPECS
            .iter()
            .filter(|spec| spec.card == card && self.has(doc, spec.path))
            .collect()
    }

    fn body_cards(self, ui: &mut egui::Ui, doc: &mut Document) {
        for (which, title) in [
            (BetaCard::Body, text::beta_body_card()),
            (BetaCard::Attack, text::beta_attack_card()),
        ] {
            let specs = self.specs(doc, which);
            if !specs.is_empty() {
                card(ui, title, |ui| self.rows(ui, doc, &specs));
            }
        }
    }

    fn armour_card(self, ui: &mut egui::Ui, doc: &mut Document) {
        let specs = self.specs(doc, BetaCard::Armour);
        let parts: Vec<_> = BETA_PARTS
            .iter()
            .filter(|(part, _)| {
                BETA_ROUNDS
                    .iter()
                    .any(|(round, _)| self.has(doc, &["armour", part, round]))
            })
            .collect();
        if specs.is_empty() && parts.is_empty() {
            return;
        }
        card(ui, text::armour_card(), |ui| {
            self.rows(ui, doc, &specs);
            if parts.is_empty() {
                return;
            }
            let spacing = ui.spacing().item_spacing.x;
            let width = ((ui.available_width() - PART_W - 2.0 * spacing) / 2.0).floor();
            ui.horizontal_top(|ui| {
                cell(ui, PART_W, |_| {});
                for (_, name) in BETA_ROUNDS {
                    cell(ui, width, |ui| {
                        let faint = Palette::of(ui).faint;
                        ui.label(RichText::new(name()).color(faint).size(12.0));
                    });
                }
            });
            for (part, name) in parts {
                ui.horizontal_top(|ui| {
                    cell(ui, PART_W, |ui| {
                        ui.label(name());
                    });
                    for (round, _) in BETA_ROUNDS {
                        let tail = ["armour", part, round];
                        cell(ui, width, |ui| {
                            if !self.has(doc, &tail) {
                                return;
                            }
                            ui.push_id((part, round), |ui| {
                                self.share(ui, doc, &tail);
                            });
                        });
                    }
                });
            }
        });
    }

    fn rows(self, ui: &mut egui::Ui, doc: &mut Document, specs: &[&BetaSpec]) {
        for spec in specs {
            ui.push_id(spec.path, |ui| {
                ui.horizontal_top(|ui| {
                    cell(ui, LABEL_W, |ui| {
                        ui.label((spec.label)()).on_hover_text((spec.help)());
                    });
                    ui.vertical(|ui| {
                        let number = self.number(doc, spec.path, spec.unit);
                        ui.horizontal(|ui| {
                            let room = ui.available_width() - VALUE_W;
                            number.slider(ui, doc, room);
                            number.value_box(ui, doc, (spec.help)());
                        });
                        ui.horizontal_wrapped(|ui| {
                            number.game_value(ui, doc);
                            number.reset(ui, doc);
                        });
                    });
                });
            });
        }
    }

    /// One cell of the armour table: the box over the game's value.
    fn share(self, ui: &mut egui::Ui, doc: &mut Document, tail: &[&str]) {
        let number = self.number(doc, tail, BetaUnit::Percent);
        ui.horizontal(|ui| {
            number.value_box(ui, doc, "");
            number.reset(ui, doc);
        });
        ui.horizontal_wrapped(|ui| number.game_value(ui, doc));
    }

    fn number<'p>(self, doc: &Document, tail: &[&'p str], unit: BetaUnit) -> Number<'p> {
        let path = self.path(tail);
        Number {
            range: self.ranges.get(&path.join(".")).cloned(),
            value: doc.beta_value(&path).unwrap_or_default(),
            path,
            unit,
        }
    }
}

/// One number of the class, in the file's unit.
struct Number<'p> {
    path: Vec<&'p str>,
    unit: BetaUnit,
    value: f64,
    range: Option<RangeInclusive<f64>>,
}

impl Number<'_> {
    fn affixes(&self) -> (&'static str, &'static str) {
        match self.unit {
            BetaUnit::Plain => ("", ""),
            BetaUnit::Speed => ("", " m/s"),
            BetaUnit::TurnRate => ("", " °/s"),
            BetaUnit::Seconds => ("", " s"),
            BetaUnit::Times => ("× ", ""),
            BetaUnit::Percent => ("", " %"),
        }
    }

    fn decimals(&self) -> usize {
        match self.unit {
            BetaUnit::Percent => 2,
            _ => 4,
        }
    }

    fn worded(&self, value: f64) -> String {
        let (prefix, suffix) = self.affixes();
        let number = trimmed(value * self.unit.scale(), self.decimals());
        format!("{prefix}{number}{suffix}")
    }

    fn shown_range(&self) -> Option<RangeInclusive<f64>> {
        let scale = self.unit.scale();
        self.range
            .as_ref()
            .map(|r| r.start() * scale..=r.end() * scale)
    }

    fn slider(&self, ui: &mut egui::Ui, doc: &mut Document, width: f32) {
        let (Some(range), Some(file)) = (self.shown_range(), &self.range) else {
            return;
        };
        let mut shown = self.value * self.unit.scale();
        ui.spacing_mut().slider_width = (width - 2.0 * ui.spacing().item_spacing.x).max(60.0);
        let wide = *file.end() > 100.0 * file.start().max(1.0);
        let slider = egui::Slider::new(&mut shown, range)
            .show_value(false)
            .trailing_fill(true)
            .logarithmic(wide)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(self.decimals());
        if ui.add(slider).changed() {
            doc.set_beta(&self.path, shown / self.unit.scale());
        }
    }

    fn value_box(&self, ui: &mut egui::Ui, doc: &mut Document, help: &str) {
        let mut shown = self.value * self.unit.scale();
        let (prefix, suffix) = self.affixes();
        let speed = (shown.abs() * 0.01).max(0.01);
        let drag = egui::DragValue::new(&mut shown)
            .range(self.shown_range().unwrap_or(0.0..=f64::MAX))
            .clamp_existing_to_range(false)
            .max_decimals(self.decimals())
            .speed(speed)
            .prefix(prefix)
            .suffix(suffix);
        let mut response = ui.add_sized(vec2(VALUE_W, 20.0), drag);
        if !help.is_empty() {
            response = response.on_hover_text(help);
        }
        if response.changed() {
            doc.set_beta(&self.path, shown / self.unit.scale());
        }
    }

    /// The game's value, and what the game uses when the patch's is out of range.
    fn game_value(&self, ui: &mut egui::Ui, doc: &Document) {
        let pal = Palette::of(ui);
        if let Some(games) = doc.game_value(&self.path).and_then(|v| v.as_f64()) {
            let words = text::game_value(&self.worded(games));
            ui.label(RichText::new(words).color(pal.faint).size(12.0));
        }
        if let Some(range) = &self.range {
            let used = self.value.clamp(*range.start(), *range.end());
            if used != self.value {
                let words = text::uses(&self.worded(used));
                ui.label(RichText::new(words).color(pal.warn).size(12.0));
            }
        }
    }

    fn reset(&self, ui: &mut egui::Ui, doc: &mut Document) {
        if doc.is_set(&self.path)
            && ui
                .small_button(text::reset())
                .on_hover_text(text::reset_hover())
                .clicked()
        {
            doc.reset(&self.path);
        }
    }
}

/// A column of a fixed width, so that a row of them lines up and long words wrap inside it.
fn cell(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        add(ui);
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::{Value, json};

    use super::super::test_page::Page;
    use super::*;

    const KIT: &str = include_str!("../../equipment/beta_kit.json");

    fn kit() -> serde_json::Map<String, Value> {
        serde_json::from_str(KIT).unwrap()
    }

    fn page(patch: Value) -> Page {
        let doc = Document::patched(Arc::new(kit()), patch.to_string().as_bytes()).unwrap();
        let ranges = BetaRanges::from([
            ("kinds.tank.hp".to_owned(), 0.5..=5000.0),
            ("kinds.tank.armour.front.rifle".to_owned(), 0.0..=4.0),
        ]);
        Page::new(doc, move |ui, doc| cards(ui, doc, &ranges))
    }

    fn texts(page: &mut Page) -> Vec<String> {
        page.frame(vec![]);
        page.frame(vec![]).into_iter().map(|(w, _)| w).collect()
    }

    fn saved(page: &Page) -> Value {
        serde_json::from_slice(&page.doc.to_bytes()).unwrap()
    }

    fn has_box(page: &mut Page, shown: f64) -> bool {
        page.numbers().iter().any(|(n, _)| *n == shown)
    }

    /// Clicks the highest box that holds `shown` and types `typed` into it.
    fn type_over(page: &mut Page, shown: f64, typed: &str) {
        let (_, at) = page
            .numbers()
            .into_iter()
            .filter(|(n, _)| *n == shown)
            .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .expect("a box with the number");
        page.click_at(at);
        page.frame(vec![]);
        page.frame(vec![egui::Event::Text(typed.into())]);
        for pressed in [true, false] {
            page.frame(vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        page.frame(vec![]);
    }

    #[test]
    fn a_tab_shows_only_the_settings_its_class_has() {
        let mut page = page(json!({}));
        for (kind, name) in BETA_KINDS {
            page.click(name());
            let shown = page.labels();
            let has = |words: &str| shown.iter().any(|w| w == words);
            let class = &kit()["kinds"][kind];
            for spec in BETA_SPECS {
                let in_kit = spec.path.iter().try_fold(class, |v, key| v.get(key));
                if in_kit.is_some() {
                    assert!(has((spec.label)()), "{kind} {:?}", spec.path);
                } else {
                    assert!(!has((spec.label)()), "{kind} {:?}", spec.path);
                }
            }
            for (part, label) in BETA_PARTS {
                let in_kit = class["armour"].get(part).is_some();
                assert_eq!(has(label()), in_kit, "{kind} {part}");
            }
            let has_parts = !matches!(kind, "fort" | "heavy_laser");
            assert_eq!(has(text::beta_light_rounds()), has_parts, "{kind}");
            let has_attacks = !matches!(kind, "laser" | "heavy_laser");
            assert_eq!(has(text::beta_attack_card()), has_attacks, "{kind}");

            let numbers = BETA_SPECS
                .iter()
                .filter(|s| s.path.iter().try_fold(class, |v, k| v.get(k)).is_some())
                .count();
            let cells = BETA_PARTS
                .iter()
                .filter(|(part, _)| class["armour"].get(part).is_some())
                .count()
                * 2;
            let games = shown.iter().filter(|w| w.starts_with("game: ")).count();
            assert_eq!(games, numbers + cells, "{kind}");
        }
        assert_eq!(saved(&page), json!({}));
    }

    #[test]
    fn the_games_value_is_shown_in_the_rows_unit() {
        let mut page = page(json!({}));
        let shown = texts(&mut page);
        for words in [
            "game: 7",
            "game: 17.5 m/s",
            "game: × 1.35",
            "game: 123.45 %",
        ] {
            assert!(shown.iter().any(|w| w == words), "{words} in {shown:?}");
        }
        assert!(page.shows((BETA_SPECS[0].label)()));
        assert!(!page.shows(text::reset()));
    }

    #[test]
    fn a_change_saves_only_itself_and_the_games_value_takes_it_back() {
        let mut page = page(json!({}));
        type_over(&mut page, 7.0, "4");
        assert_eq!(saved(&page), json!({"kinds": {"tank": {"hp": 4.0}}}));
        type_over(&mut page, 4.0, "7");
        assert_eq!(saved(&page), json!({}));
        type_over(&mut page, 7.0, "4");
        page.click(text::reset());
        assert_eq!(saved(&page), json!({}));
    }

    #[test]
    fn a_percentage_is_saved_as_a_fraction_of_its_class() {
        let mut page = page(json!({}));
        page.click(text::class_destroyer());
        type_over(&mut page, 175.0, "125");
        assert_eq!(
            saved(&page),
            json!({"kinds": {"destroyer": {"armour": {"back": {"heavy": 1.25}}}}})
        );
    }

    #[test]
    fn a_value_the_game_leaves_out_shows_the_games() {
        for patch in [
            json!({}),
            json!({"kinds": {"tank": {"hp": null}}}),
            json!({"kinds": {"tank": {"hp": "lots"}}}),
            json!({"kinds": {"tank": null}}),
        ] {
            let mut page = page(patch.clone());
            assert!(has_box(&mut page, 7.0), "{patch}");
            assert_eq!(saved(&page), patch);
        }
    }

    #[test]
    fn a_value_out_of_range_is_kept_and_the_used_one_is_named() {
        let patch =
            json!({"kinds": {"tank": {"hp": 9000.0, "armour": {"front": {"rifle": 20.0}}}}});
        let mut page = page(patch.clone());
        let shown = texts(&mut page);
        for words in ["uses 5000", "uses 400 %"] {
            assert!(shown.iter().any(|w| w == words), "{words} in {shown:?}");
        }
        assert!(has_box(&mut page, 9000.0) && has_box(&mut page, 2000.0));
        assert_eq!(saved(&page), patch);
    }

    #[test]
    fn drawing_every_tab_keeps_what_is_not_edited() {
        let patch = json!({
            "mine": [1],
            "kinds": {
                "laser": {"fire": {"damage": 3}, "hp": 5.0},
                "fort": {"attack": {"slam": 12.0, "later": true}},
                "new_class": {"hp": 1},
            },
        });
        let mut page = page(patch.clone());
        for (_, name) in BETA_KINDS {
            page.click(name());
            texts(&mut page);
        }
        assert_eq!(saved(&page), patch);
    }
}

/// The real window, drawn without one, on a kit and mods in a temporary folder.
#[cfg(test)]
mod window_tests {
    use eframe::egui::{self, Pos2, Rect, Shape, epaint::TextShape, pos2, vec2};
    use ndiv_mod_manager::config::AppPaths;
    use ndiv_mod_manager::equipment::{
        BETA_FILE, BETA_KINDS, BETA_PARTS, BETA_ROUNDS, BETA_SPECS, ItemRef, Kind,
    };
    use ndiv_mod_manager::{game, text};
    use serde_json::{Value, json};

    use crate::ui::{Action, fonts, theme};
    use crate::{App, Tab};

    const PATCH: &str = "patches/m/data/beta_kinds.json";

    struct Window {
        app: App,
        ctx: egui::Context,
        width: f32,
        _dir: tempfile::TempDir,
    }

    struct Drawn {
        words: String,
        rect: Rect,
        clip: Rect,
        rows: Vec<String>,
    }

    fn write(path: &std::path::Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn reference() -> Value {
        let tails = BETA_SPECS
            .iter()
            .map(|s| s.path.join("."))
            .chain(BETA_PARTS.iter().flat_map(|(part, _)| {
                BETA_ROUNDS
                    .iter()
                    .map(move |(round, _)| format!("armour.{part}.{round}"))
            }));
        let tails: Vec<String> = tails.collect();
        let keys: Vec<Value> = BETA_KINDS
            .iter()
            .flat_map(|(kind, _)| {
                tails.iter().map(
                    move |tail| json!({"key": format!("kinds.{kind}.{tail}"), "min": 0, "max": 10}),
                )
            })
            .collect();
        json!({"format": 1, "files": [{"path": BETA_FILE, "title": "BETA", "keys": keys}]})
    }

    impl Window {
        /// Mod `m` has the patch and mod `n` has none. `kit` is whether the kit has the file.
        fn new(width: f32, patch: &str, kit: bool) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let tmp = dir.path();
            let paths = AppPaths::in_dir(tmp);
            write(&tmp.join("game/NDIV.exe"), "");
            if kit {
                let files = game::modding_kit_files(&tmp.join("game"));
                write(
                    &files.join(BETA_FILE),
                    include_str!("../../equipment/beta_kit.json"),
                );
                let reference_at = game::modding_kit_reference(&tmp.join("game"));
                write(&reference_at, &reference().to_string());
            }
            for id in ["m", "n"] {
                let json = format!(r#"{{"id":"{id}","name":"Mod {id}","version":"1"}}"#);
                write(&paths.store.join(id).join("mod.json"), &json);
            }
            write(&paths.store.join("m").join(PATCH), patch);
            let mut app = App::new(paths, tmp);
            text::set_lang(text::Lang::En);
            app.session.config.game_dir = Some(tmp.join("game"));
            app.mods = app.session.store.scan().unwrap().mods;
            app.tab = Tab::Editor;
            app.open_editor();
            let item = ItemRef {
                mod_id: "m".into(),
                kind: Kind::Beta,
                rel: PATCH.into(),
            };
            let backups = app.session.backups();
            app.editor.select(item, &app.mods, &backups);
            let ctx = egui::Context::default();
            fonts::install(&ctx, text::Lang::En);
            theme::install(&ctx);
            theme::apply(&ctx, app.session.config.theme);
            Self {
                app,
                ctx,
                width,
                _dir: dir,
            }
        }

        fn run(&mut self, events: Vec<egui::Event>) -> (Vec<Drawn>, Vec<Action>) {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(self.width, 3000.0));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut actions = Vec::new();
            let mut out = self.ctx.run_ui(input, |ui| {
                actions = crate::ui::draw(&mut self.app, ui);
            });
            out.textures_delta.clear();
            let mut drawn = Vec::new();
            for clipped in &out.shapes {
                collect(&clipped.shape, clipped.clip_rect, &mut drawn);
            }
            (drawn, actions)
        }

        fn drawn(&mut self) -> Vec<Drawn> {
            for _ in 0..3 {
                self.run(vec![]);
            }
            self.run(vec![]).0
        }

        /// The text on the item's page, which is right of the list.
        fn page(&mut self) -> Vec<Drawn> {
            let drawn = self.drawn();
            drawn
                .into_iter()
                .filter(|d| d.clip.left() > 250.0)
                .collect()
        }

        fn click(&mut self, pos: Pos2) -> Vec<Action> {
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.run(vec![egui::Event::PointerMoved(pos)]);
            self.run(vec![button(true)]);
            self.run(vec![button(false)]).1
        }

        fn click_text(&mut self, words: &str) -> Vec<Action> {
            let drawn = self.drawn();
            let found = drawn.iter().find(|d| d.words == words).expect(words);
            self.click(found.rect.center())
        }
    }

    fn collect(shape: &Shape, clip: Rect, out: &mut Vec<Drawn>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
            Shape::Text(TextShape { pos, galley, .. }) if !galley.text().is_empty() => {
                out.push(Drawn {
                    words: galley.text().to_owned(),
                    // The glyphs' own bounds: a wrapped row's galley starts at the row.
                    rect: galley.mesh_bounds.translate(pos.to_vec2()),
                    clip,
                    rows: galley.rows.iter().map(|row| row.text()).collect(),
                });
            }
            _ => {}
        }
    }

    fn find<'a>(page: &'a [Drawn], words: &str) -> &'a Drawn {
        page.iter().find(|d| d.words == words).expect(words)
    }

    /// What is wrong with the layout of the open tab.
    fn faults(page: &[Drawn], parts: &[&str], right: f32) -> Vec<String> {
        let mut faults = Vec::new();
        for d in page {
            for pair in d.rows.windows(2) {
                if !pair[0].ends_with(' ') && !pair[1].starts_with(' ') {
                    faults.push(format!("a word of {:?} is split", d.words));
                }
            }
            let inside = d.rect.left() >= d.clip.left() - 0.5
                && d.rect.right() <= d.clip.right().min(right) + 0.5;
            if !inside {
                faults.push(format!(
                    "{:?} is cut off: {} in {}",
                    d.words, d.rect, d.clip
                ));
            }
        }
        for (i, a) in page.iter().enumerate() {
            for b in &page[i + 1..] {
                if a.rect.shrink(1.0).intersects(b.rect.shrink(1.0)) {
                    faults.push(format!("{:?} overlaps {:?}", a.words, b.words));
                }
            }
        }
        let headers = BETA_ROUNDS.map(|(_, name)| name());
        for words in parts.iter().chain(&headers) {
            if find(page, words).rows.len() != 1 {
                faults.push(format!("{words:?} wraps"));
            }
        }
        let [light, heavy] = headers.map(|h| find(page, h).rect.left());
        for part in parts {
            let top = find(page, part).rect.top();
            let games: Vec<&Drawn> = page
                .iter()
                .filter(|d| d.words.starts_with("game: ") && d.words.ends_with('%'))
                .filter(|d| d.rect.top() > top && d.rect.top() < top + 40.0)
                .collect();
            let beside = games.len() == 2
                && games[0].rect.top() == games[1].rect.top()
                && (games[0].rect.left() - light).abs() < 2.0
                && (games[1].rect.left() - heavy).abs() < 2.0;
            if !beside {
                let at: Vec<Pos2> = games.iter().map(|d| d.rect.min).collect();
                faults.push(format!(
                    "the cells of {part:?} are not side by side: {at:?}"
                ));
            }
        }
        faults
    }

    #[test]
    fn the_real_page_lays_out_at_the_smallest_and_the_default_width() {
        // Changed and out of range values add Reset and "uses" to their rows.
        let patch = json!({"kinds": {
            "tank": {"hp": 9000, "attack": {"ram_dmg": 5},
                "armour": {"front": {"rifle": 20, "heavy": 0.5}}},
            "destroyer": {"armour": {"crest": {"rifle": 20, "heavy": 12.3456}, "soak": 5}},
        }});
        for (width, columns) in [(1060.0, 1), (1280.0, 2)] {
            let mut window = Window::new(width, &patch.to_string(), true);
            for (tab, parts) in [
                (text::class_tank(), &["front", "flank", "back", "legs"][..]),
                (
                    text::class_destroyer(),
                    &["crest", "flank", "back", "legs", "belly"],
                ),
            ] {
                window.click_text(tab);
                let page = window.page();
                let parts: Vec<&str> = BETA_PARTS
                    .iter()
                    .filter(|(part, _)| parts.contains(part))
                    .map(|(_, name)| name())
                    .collect();
                let found = faults(&page, &parts, width);
                assert!(found.is_empty(), "{width} {tab}: {found:#?}");

                let body = find(&page, text::beta_body_card()).rect;
                let armour = find(&page, text::armour_card()).rect;
                let side_by_side = (body.top() - armour.top()).abs() < 4.0;
                assert_eq!(side_by_side, columns == 2, "{width} {tab}");
            }
        }
    }

    #[test]
    fn a_patch_has_a_form_only_with_the_kits_file() {
        let health = BETA_SPECS[0].label;
        for (kit, patch, formed) in [
            (true, "{}", true),
            (false, "{}", false),
            (true, r#"{"kinds":{"__merge_by_id":[]}}"#, false),
        ] {
            let mut window = Window::new(1280.0, patch, kit);
            let page = window.page();
            let shows = |words: &str| page.iter().any(|d| d.words == words);
            assert_eq!(shows(health()), formed, "{kit} {patch}");
            assert_eq!(shows(text::beta_multiplayer()), formed);
            assert_eq!(shows(text::multiplayer()), !formed);
        }
    }

    #[test]
    fn an_old_game_is_named_above_the_form() {
        let mut window = Window::new(1280.0, "{}", true);
        window.app.game_version = Some("0.7.9".into());
        let notice = text::old_game_files("0.7.9", game::PATCHES_SINCE);
        assert!(window.page().iter().any(|d| d.words == notice));
    }

    #[test]
    fn the_add_menu_offers_the_classes_only_to_a_mod_without_them() {
        let mut window = Window::new(1280.0, "{}", true);
        let drawn = window.drawn();
        let mut adds: Vec<Pos2> = drawn
            .iter()
            .filter(|d| d.words == text::add_more() && d.rect.left() < 300.0)
            .map(|d| d.rect.center())
            .collect();
        adds.sort_by(|a, b| a.y.total_cmp(&b.y));
        assert_eq!(adds.len(), 2);

        window.click(adds[0]);
        let offered = |d: &Drawn| d.words == text::beta_classes() && d.rect.left() < 250.0;
        let listed = window.drawn().iter().filter(|d| offered(d)).count();
        assert_eq!(listed, 2, "the item in the list, and a menu entry");
        let drawn = window.drawn();
        let greyed = drawn.iter().rfind(|d| offered(d)).unwrap();
        let actions = window.click(greyed.rect.center());
        assert!(
            !actions.iter().any(|a| matches!(a, Action::AddPatch(..))),
            "the entry is greyed out"
        );

        window.click(pos2(600.0, 2000.0));
        window.click(adds[1]);
        let drawn = window.drawn();
        let entry = drawn.iter().rfind(|d| d.words == text::beta_classes());
        let actions = window.click(entry.expect("a menu entry").rect.center());
        let added = actions
            .iter()
            .any(|a| matches!(a, Action::AddPatch(id, target) if id == "n" && target == BETA_FILE));
        assert!(added);
    }
}
