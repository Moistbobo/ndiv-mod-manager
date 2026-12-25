//! A pauldron rack's page (0.7.10): its own card, what it fires and how it locks on.

use eframe::egui::{self, vec2};
use ndiv_mod_manager::equipment::{Document, POINT_DECIMALS};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{ProjectileKind, RACK_FIELDS};
use ndiv_mod_manager::text;

use super::projectile::number_row;
use super::{
    POINT_W, Palette, TWO_COLUMNS_FROM, card, game_shown, lock, note, projectile, row_end,
    row_label,
};

/// `mounted` is whether a ticked mod gives a machine rack mounts.
pub(super) fn cards(
    ui: &mut egui::Ui,
    doc: &mut Document,
    limits: Option<&Limits>,
    game_version: Option<&str>,
    mounted: bool,
) {
    let pal = Palette::of(ui);
    if let Some(v) = game_version.filter(|v| game::is_older(v, game::RACK_SINCE)) {
        note(ui, &text::old_racks(v, game::RACK_SINCE), pal.warn);
    }
    if !mounted {
        note(ui, text::no_rack_mounts(), pal.warn);
    }
    if ui.available_width() < TWO_COLUMNS_FROM {
        firing_cards(ui, doc, limits);
        lock_card(ui, doc, limits);
        return;
    }
    ui.columns(2, |columns| {
        firing_cards(&mut columns[0], doc, limits);
        lock_card(&mut columns[1], doc, limits);
    });
}

fn firing_cards(ui: &mut egui::Ui, doc: &mut Document, limits: Option<&Limits>) {
    card(ui, text::rack_card(), |ui| {
        for spec in RACK_FIELDS {
            let places = match spec.key {
                "salvo_gap" => 2,
                _ => 0,
            };
            number_row(ui, doc, spec, 1.0, places, limits);
        }
        launch_point_row(ui, doc, limits);
    });
    // The page names an old game once, above the cards.
    card(ui, text::projectile_card(), |ui| {
        projectile::rows(ui, doc, limits, None)
    });
}

fn lock_card(ui: &mut egui::Ui, doc: &mut Document, limits: Option<&Limits>) {
    if doc.projectile_kind() == Some(ProjectileKind::Missile) {
        card(ui, text::lock_card(), |ui| {
            lock::rows(ui, doc, limits, None)
        });
    }
}

/// The game's own launch point is the model's origin.
fn launch_point_row(ui: &mut egui::Ui, doc: &mut Document, limits: Option<&Limits>) {
    let range = limits.and_then(|l| l.muzzle.clone());
    let range = range.unwrap_or(-50.0..=50.0);
    ui.horizontal_wrapped(|ui| {
        row_label(ui, text::launch_point(), text::launch_point_help());
        let mut point = doc.muzzle().unwrap_or_default();
        let mut changed = false;
        for (axis, name) in point.iter_mut().zip(["x ", "y ", "z "]) {
            let drag = egui::DragValue::new(axis)
                .range(range.clone())
                .clamp_existing_to_range(false)
                .max_decimals(usize::from(POINT_DECIMALS))
                .speed(0.02)
                .prefix(name);
            changed |= ui
                .add_sized(vec2(POINT_W, 20.0), drag)
                .on_hover_text(text::launch_point_help())
                .changed();
        }
        if changed {
            doc.set_muzzle(Some(point));
        }
        if row_end(ui, doc, &["muzzle"], game_shown(doc, &["muzzle"])) {
            doc.reset(&["muzzle"]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::test_page::Page;
    use super::*;

    fn page(json: &str, old_game: Option<&'static str>, mounted: bool) -> Page {
        let doc = Document::parse_rack(json.as_bytes()).unwrap();
        Page::new(doc, move |ui, doc| cards(ui, doc, None, old_game, mounted))
    }

    #[test]
    fn a_rack_offers_missiles_and_rockets_and_locks_only_missiles() {
        let mut page = page("{}", None, true);
        for kind in ProjectileKind::ALL {
            let offered = page.doc.launcher().kinds().contains(&kind);
            assert_eq!(page.shows(kind.label()), offered, "{kind:?}");
        }
        assert!(page.shows(text::lock_card()));
        page.click(ProjectileKind::Explosive.label());
        assert_eq!(page.doc.projectile_kind(), Some(ProjectileKind::Explosive));
        assert!(!page.shows(text::lock_card()));
    }

    #[test]
    fn a_rack_no_machine_can_mount_is_warned_about() {
        assert!(page("{}", None, false).shows(text::no_rack_mounts()));
        assert!(!page("{}", None, true).shows(text::no_rack_mounts()));
    }

    #[test]
    fn an_old_game_is_named_once() {
        let mut old = page("{}", Some("0.7.9"), true);
        let note = text::old_racks("0.7.9", game::RACK_SINCE);
        assert!(old.shows(&note));
        let shown = old.frame(vec![]);
        let named = shown.iter().filter(|(words, _)| words.contains("0.7.9"));
        assert!(
            named.clone().all(|(words, _)| *words == note),
            "{:?}",
            named.collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_kind_a_rack_cannot_fire_is_named() {
        let mut page = page(r#"{"projectile":{"kind":"beam"}}"#, None, true);
        assert!(page.shows(&text::rack_cannot_fire("beam")));
        assert!(!page.shows(text::lock_card()));
    }
}
