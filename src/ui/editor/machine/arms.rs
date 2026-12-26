//! The machine page's card for the extra pylon arms and the aim profile of its own pylons.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use eframe::egui::{self, RichText};
use ndiv_mod_manager::equipment::{
    AUX_PYLONS, ArmKey, ArmMount, Document, ItemRef, MachineFcs, PYLON_FCS, Part, STANDARD_PROFILE,
    Side,
};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::text;

use super::super::{
    SliderRow, card, either_or, game_shown, note, reset_or_default, row_end, row_label,
};
use super::mounts::Boxes;
use crate::ui::Action;
use crate::ui::theme::Palette;

pub(in crate::ui) fn arm_range(limits: Option<&Limits>, key: ArmKey) -> RangeInclusive<f64> {
    limits
        .and_then(|l| l.arm(key).cloned())
        .unwrap_or_else(|| key.kit_range())
}

/// `can_adjust` is `None` for a machine without a body model, and else whether the kit has it.
pub(super) fn show(
    ui: &mut egui::Ui,
    item: &ItemRef,
    doc: &mut Document,
    limits: Option<&Limits>,
    profiles: &BTreeSet<String>,
    can_adjust: Option<bool>,
    actions: &mut Vec<Action>,
) {
    card(ui, text::arms_card(), |ui| {
        let path = [AUX_PYLONS];
        if doc.is_set(&path) {
            ui.horizontal_wrapped(|ui| {
                if row_end(ui, doc, &path, game_shown(doc, &path)) {
                    doc.reset(&path);
                }
            });
        }
        machine_fcs(ui, item, doc, profiles);
        for side in Side::ALL {
            ui.separator();
            arm(ui, doc, side, limits, profiles, can_adjust, actions);
        }
    });
}

fn machine_fcs(ui: &mut egui::Ui, item: &ItemRef, doc: &mut Document, profiles: &BTreeSet<String>) {
    let id = egui::Id::unique((item, "separate aim"));
    let fcs = doc.machine_fcs();
    let separate =
        matches!(fcs, MachineFcs::Split(_)) || ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let mut ids = match fcs {
        MachineFcs::Both(both) => [both.clone(), both],
        MachineFcs::Split(ids) => ids,
    };
    ui.horizontal_wrapped(|ui| {
        row_label(ui, text::machine_fcs(), text::machine_fcs_help());
        let labels = [text::same_sides(), text::separate_sides()];
        if let Some(separate) = either_or(ui, separate, labels) {
            ui.data_mut(|d| d.insert_temp(id, separate));
            if !separate {
                doc.set_machine_fcs(MachineFcs::Both(ids[0].clone()));
            }
        }
        let path = [PYLON_FCS];
        if row_end(ui, doc, &path, game_shown(doc, &path)) {
            doc.reset(&path);
        }
    });
    if separate {
        for (index, label) in [text::mount_left(), text::mount_right()]
            .into_iter()
            .enumerate()
        {
            if let Some(picked) = profile_row(ui, (id, index), label, &ids[index], profiles) {
                ids[index] = picked;
                ui.data_mut(|d| d.insert_temp(id, true));
                doc.set_machine_fcs(MachineFcs::Split(ids.clone()));
            }
        }
    } else if let Some(picked) = profile_row(ui, id, text::arm_fcs(), &ids[0], profiles) {
        doc.set_machine_fcs(MachineFcs::Both(picked));
    }
}

/// A picker of the standard profile and every mod's. An id that no file has stays picked, with
/// what the game does about it. Returns a newly picked one.
fn profile_row(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    current: &str,
    profiles: &BTreeSet<String>,
) -> Option<String> {
    let mut picked = None;
    ui.horizontal(|ui| {
        row_label(ui, label, text::arm_fcs_help());
        egui::ComboBox::from_id_salt(salt)
            .selected_text(current)
            .show_ui(ui, |ui| {
                let all =
                    std::iter::once(STANDARD_PROFILE).chain(profiles.iter().map(String::as_str));
                for id in all {
                    if ui.selectable_label(id == current, id).clicked() && id != current {
                        picked = Some(id.to_owned());
                    }
                }
            });
    });
    if current != STANDARD_PROFILE && !profiles.contains(current) {
        note(ui, &text::fcs_missing(current), Palette::of(ui).warn);
    }
    picked
}

fn arm(
    ui: &mut egui::Ui,
    doc: &mut Document,
    side: Side,
    limits: Option<&Limits>,
    profiles: &BTreeSet<String>,
    can_adjust: Option<bool>,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let (name, add) = match side {
        Side::Left => (text::arm_left(), text::add_left_arm()),
        Side::Right => (text::arm_right(), text::add_right_arm()),
    };
    let Some(mount) = doc.arm(side) else {
        if ui.button(add).clicked() {
            doc.set_arm_on(side, true);
        }
        return;
    };
    let removed = ui
        .horizontal(|ui| {
            ui.label(RichText::new(name).color(pal.dim).strong().size(12.0));
            ui.button(text::remove_arm()).clicked()
        })
        .inner;
    if removed {
        doc.set_arm_on(side, false);
        return;
    }
    ui.push_id(name, |ui| {
        place(ui, doc, side, &mount, limits, can_adjust, actions);
        lengths(ui, doc, side, &mount, limits);
        arcs(ui, doc, side, &mount, limits);
        if let Some(picked) = profile_row(ui, "aim", text::arm_fcs(), &mount.fcs, profiles) {
            doc.set_arm_fcs(side, &picked);
        }
    });
    if doc.arm_dropped(side) {
        note(ui, text::arm_dropped(), pal.warn);
    }
}

fn place(
    ui: &mut egui::Ui,
    doc: &mut Document,
    side: Side,
    mount: &ArmMount,
    limits: Option<&Limits>,
    can_adjust: Option<bool>,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        row_label(ui, text::arm_part(), text::arm_part_help());
        let labels = [text::part_torso(), text::part_hips()];
        if let Some(hips) = either_or(ui, mount.part == Part::Hips, labels) {
            doc.set_arm_part(side, Part::ALL[usize::from(hips)]);
        }
    });
    let offset = Boxes {
        labels: (text::arm_offset(), text::arm_offset_help()),
        range: arm_range(limits, ArmKey::Offset),
        decimals: 2,
        suffix: "",
    };
    if let Some(offset) = offset.show(ui, mount.offset, ["x ", "y ", "z "]) {
        doc.set_arm_offset(side, offset);
    }
    let rot = Boxes {
        labels: (text::pylon_rot(), text::arm_rot_help()),
        range: arm_range(limits, ArmKey::Rot),
        decimals: 1,
        suffix: "°",
    };
    if let Some(rot) = rot.show(ui, mount.rot, ["x ", "y ", "z "]) {
        doc.set_arm_rot(side, rot);
    }
    if let Some(has_kit) = can_adjust
        && ui
            .add_enabled(has_kit, egui::Button::new(text::adjust_in_3d()))
            .on_hover_text(text::arm_adjust_help())
            .on_disabled_hover_text(text::mount_needs_kit())
            .clicked()
    {
        actions.push(Action::AdjustArm(side));
    }
}

fn lengths(
    ui: &mut egui::Ui,
    doc: &mut Document,
    side: Side,
    mount: &ArmMount,
    limits: Option<&Limits>,
) {
    let reach = SliderRow {
        label: text::arm_reach(),
        help: text::arm_reach_help(),
        range: arm_range(limits, ArmKey::Reach),
        decimals: 2,
        suffix: " m",
    };
    let set = doc.arm_has(side, ArmKey::Reach);
    let (typed, reset) = reach.show(ui, mount.reach, set);
    if let Some(reach) = typed {
        doc.set_arm_reach(side, reach);
    }
    if reset {
        doc.reset_arm(side, ArmKey::Reach);
    }
    let stow = SliderRow {
        label: text::arm_stow(),
        help: text::arm_stow_help(),
        range: arm_range(limits, ArmKey::Stow),
        decimals: 1,
        suffix: "°",
    };
    let set = doc.arm_has(side, ArmKey::Stow);
    let (typed, reset) = stow.show(ui, mount.stow_deg, set);
    if let Some(degrees) = typed {
        doc.set_arm_stow(side, degrees);
    }
    if reset {
        doc.reset_arm(side, ArmKey::Stow);
    }
}

/// The turret's arcs, each a lowest and a highest angle.
fn arcs(
    ui: &mut egui::Ui,
    doc: &mut Document,
    side: Side,
    mount: &ArmMount,
    limits: Option<&Limits>,
) {
    let warn = Palette::of(ui).warn;
    for key in [ArmKey::Yaw, ArmKey::Pitch] {
        let (label, help, values, crossed) = match key {
            ArmKey::Yaw => (
                text::arm_turn(),
                text::arm_turn_help(),
                mount.yaw,
                text::arm_turn_crossed(),
            ),
            _ => (
                text::arm_tilt(),
                text::arm_tilt_help(),
                mount.pitch,
                text::arm_tilt_crossed(),
            ),
        };
        ui.horizontal_wrapped(|ui| {
            let boxes = Boxes {
                labels: (label, help),
                range: arm_range(limits, key),
                decimals: 1,
                suffix: "°",
            };
            let set = doc.arm_has(side, key);
            if let Some(angles) = boxes.row(ui, values, ["", ""]) {
                match key {
                    ArmKey::Yaw => doc.set_arm_yaw(side, angles),
                    _ => doc.set_arm_pitch(side, angles),
                }
            }
            if reset_or_default(ui, set) {
                doc.reset_arm(side, key);
            }
        });
        if values[0] > values[1] {
            note(ui, crossed, warn);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use eframe::egui::{Event, Key, Modifiers};
    use ndiv_mod_manager::equipment::Kind;

    use super::super::super::test_page::Page;
    use super::*;

    fn page(
        json: &str,
        profiles: &[&str],
        can_adjust: Option<bool>,
    ) -> (Page, Rc<RefCell<Vec<Action>>>) {
        let actions = Rc::<RefCell<Vec<Action>>>::default();
        let seen = Rc::clone(&actions);
        let profiles: BTreeSet<String> = profiles.iter().map(|id| (*id).to_owned()).collect();
        let item = ItemRef {
            mod_id: "m".into(),
            kind: Kind::Machine,
            rel: "data/tsf_stats/f4.json".into(),
        };
        let doc = Document::parse(json.as_bytes()).unwrap();
        let page = Page::new(doc, move |ui, doc| {
            let mut actions = seen.borrow_mut();
            show(ui, &item, doc, None, &profiles, can_adjust, &mut actions);
        });
        (page, actions)
    }

    const LEFT: &str = r#"{"aux_pylons":[{"side":"left","offset":[-2,1.2,1.6]}]}"#;

    fn key(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn an_arm_is_added_and_removed() {
        let (mut page, _) = page("{}", &[], None);
        assert!(!page.shows(text::arm_reach()));
        page.click(text::add_left_arm());
        assert!(page.doc.arm(Side::Left).is_some());
        assert!(page.doc.arm(Side::Right).is_none());
        assert!(page.shows(text::arm_reach()));
        page.click(text::remove_arm());
        assert_eq!(page.doc, Document::parse(b"{}").unwrap());
    }

    #[test]
    fn a_profile_of_a_mod_can_be_picked_for_the_machine_and_for_an_arm() {
        let (mut page, _) = page(LEFT, &["mk2_fcs"], None);
        // The machine's picker is above the arm's.
        page.click(STANDARD_PROFILE);
        page.click("mk2_fcs");
        assert_eq!(page.doc.machine_fcs(), MachineFcs::Both("mk2_fcs".into()));
        page.click_lowest(STANDARD_PROFILE);
        page.click_lowest("mk2_fcs");
        assert_eq!(page.doc.arm(Side::Left).unwrap().fcs, "mk2_fcs");
        assert!(!page.shows(&text::fcs_missing("mk2_fcs")));
    }

    #[test]
    fn a_profile_no_file_has_is_warned_about() {
        let json = r#"{"aux_pylons":[{"side":"left","fcs":"old_aim"}]}"#;
        assert!(page(json, &[], None).0.shows(&text::fcs_missing("old_aim")));
        assert!(page(json, &[], None).0.shows("old_aim"));
        let has = page(json, &["old_aim"], None)
            .0
            .shows(&text::fcs_missing("old_aim"));
        assert!(!has);
        let split = r#"{"pylon_fcs":["standard","gone"]}"#;
        assert!(page(split, &[], None).0.shows(&text::fcs_missing("gone")));
    }

    #[test]
    fn a_typed_number_is_held_in_range() {
        let (mut page, _) = page(LEFT, &[], None);
        page.click("x");
        for event in [
            Event::Text("99".into()),
            key(Key::Enter, true),
            key(Key::Enter, false),
        ] {
            page.frame(vec![event]);
        }
        assert_eq!(page.doc.arm(Side::Left).unwrap().offset, [10.0, 1.2, 1.6]);
    }

    #[test]
    fn what_the_game_would_not_use_is_warned_about() {
        let far = r#"{"aux_pylons":[{"side":"left","offset":[11,0,0],"yaw":[10,-10]}]}"#;
        let mut far = page(far, &[], None).0;
        assert!(far.shows(text::arm_dropped()));
        assert!(far.shows(text::arm_turn_crossed()));
        assert!(!far.shows(text::arm_tilt_crossed()));
        let mut fine = page(LEFT, &[], None).0;
        assert!(!fine.shows(text::arm_dropped()));
        assert!(!fine.shows(text::arm_turn_crossed()));
    }

    #[test]
    fn adjusting_in_3d_is_for_the_f4_and_needs_the_kit() {
        assert!(!page(LEFT, &[], None).0.shows(text::adjust_in_3d()));
        for has_kit in [false, true] {
            let (mut page, actions) = page(LEFT, &[], Some(has_kit));
            page.click(text::adjust_in_3d());
            assert_eq!(
                matches!(actions.borrow().as_slice(), [Action::AdjustArm(Side::Left)]),
                has_kit
            );
        }
    }
}
