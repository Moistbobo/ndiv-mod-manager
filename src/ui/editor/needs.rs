//! The Needs field: which other mods a mod asks the game to load with it.

use eframe::egui::{self, RichText, TextWrapMode};
use ndiv_mod_manager::manifest::ModManifest;
use ndiv_mod_manager::requires::{self, Refusal};
use ndiv_mod_manager::text;

use crate::ui::theme::Palette;

/// Draws `listed`, what `me` needs, into the row. Returns whether it changed.
pub(super) fn show(
    ui: &mut egui::Ui,
    me: &str,
    mods: &[&ModManifest],
    listed: &mut Vec<String>,
) -> bool {
    let pal = Palette::of(ui);
    ui.label(text::needs()).on_hover_text(text::needs_hover());
    let mut removed = None;
    for (n, id) in listed.iter().enumerate() {
        let name = match mods.iter().find(|m| m.id == *id) {
            Some(m) => RichText::new(format!("{}  ×", m.name)),
            None => RichText::new(format!("{id} ({})  ×", text::not_installed())).color(pal.warn),
        };
        let chip = egui::Button::new(name).wrap_mode(TextWrapMode::Extend);
        if ui.add(chip).on_hover_text(text::remove()).clicked() {
            removed = Some(n);
        }
    }
    let mut added = None;
    ui.menu_button(text::add_more(), |ui| {
        let mut others: Vec<&ModManifest> = mods
            .iter()
            .copied()
            .filter(|m| m.id != me && !listed.contains(&m.id))
            .collect();
        if others.is_empty() {
            ui.label(text::no_other_mods());
        }
        others.sort_by_key(|m| (m.name.to_lowercase(), &m.id));
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                for m in others {
                    let mut after = listed.clone();
                    after.push(m.id.clone());
                    let why_not = requires::refusal(mods, me, listed, &after).map(|r| match r {
                        Refusal::Loop => text::needs_loop().to_owned(),
                        Refusal::Full => text::needs_full(requires::MAX_REQUIRES),
                    });
                    let button = egui::Button::new(&m.name);
                    let response = ui.add_enabled(why_not.is_none(), button);
                    let response = response.on_hover_text(&m.id);
                    if response.clicked() {
                        added = Some(m.id.clone());
                        ui.close();
                    }
                    if let Some(why_not) = why_not {
                        response.on_disabled_hover_text(why_not);
                    }
                }
            });
    });
    let changed = removed.is_some() || added.is_some();
    if let Some(n) = removed {
        listed.remove(n);
    }
    listed.extend(added);
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Row {
        ctx: egui::Context,
        mods: Vec<ModManifest>,
        listed: Vec<String>,
    }

    impl Row {
        /// The row of `me`, beside `lib`, and `user`, which needs `me`.
        fn new(listed: &[&str]) -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mods = [
                ("me", "Mine", "[]"),
                ("lib", "Library", "[]"),
                ("user", "User", r#"["me"]"#),
            ]
            .map(|(id, name, requires)| {
                let json = format!(
                    r#"{{"id":"{id}","name":"{name}","version":"1","requires":{requires}}}"#
                );
                ModManifest::parse(json.as_bytes()).unwrap()
            });
            Self {
                ctx,
                mods: mods.into(),
                listed: listed.iter().map(|s| s.to_string()).collect(),
            }
        }

        /// Draws one frame and returns where each piece of text is.
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mods: Vec<&ModManifest> = self.mods.iter().collect();
            let mut out = self.ctx.run_ui(input, |ui| {
                ui.horizontal_wrapped(|ui| show(ui, "me", &mods, &mut self.listed));
            });
            out.textures_delta.clear();
            let update = out.platform_output.accesskit_update.unwrap();
            update
                .nodes
                .iter()
                .filter_map(|(_, node)| {
                    let words = node.label().or_else(|| node.value())?;
                    let at = node.bounds()?;
                    let middle =
                        egui::pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
                    Some((words.to_owned(), middle))
                })
                .collect()
        }

        fn click(&mut self, words: &str) {
            self.frame(vec![]);
            let found = self.frame(vec![]);
            let (_, pos) = found.iter().find(|(w, _)| w == words).expect(words);
            let button = |pressed| egui::Event::PointerButton {
                pos: *pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(vec![egui::Event::PointerMoved(*pos), button(true)]);
            self.frame(vec![button(false)]);
        }
    }

    #[test]
    fn a_mod_is_picked_from_the_menu() {
        let mut row = Row::new(&[]);
        row.click(text::add_more());
        row.click("Library");
        assert_eq!(row.listed, ["lib"]);
    }

    #[test]
    fn a_mod_that_already_needs_this_one_cannot_be_picked() {
        let mut row = Row::new(&[]);
        row.click(text::add_more());
        row.click("User");
        assert!(row.listed.is_empty());
    }

    #[test]
    fn a_chip_removes_its_mod_installed_or_not() {
        let mut row = Row::new(&["gone", "lib"]);
        row.click(&format!("gone ({})  ×", text::not_installed()));
        assert_eq!(row.listed, ["lib"]);
        row.click("Library  ×");
        assert!(row.listed.is_empty());
    }
}
