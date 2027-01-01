//! The machine page's card for the shoulder mounts that pauldron racks hang from.

use std::ops::RangeInclusive;

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::equipment::{
    Document, MOUNT_OFFSET_RANGE, MOUNT_ROT_RANGE, PAULDRON_MOUNTS, Side,
};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::text;

use super::super::{POINT_W, card, game_shown, note, row_end, row_label};
use crate::ui::Action;
use crate::ui::theme::Palette;

pub(in crate::ui) fn offset_range(limits: Option<&Limits>) -> RangeInclusive<f64> {
    limits
        .and_then(|l| l.mount_offset.clone())
        .unwrap_or(MOUNT_OFFSET_RANGE)
}

pub(in crate::ui) fn rot_range(limits: Option<&Limits>) -> RangeInclusive<f64> {
    limits
        .and_then(|l| l.mount_rot.clone())
        .unwrap_or(MOUNT_ROT_RANGE)
}

/// `can_adjust` is `None` for a machine without a body model, and else whether the kit has it.
pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    limits: Option<&Limits>,
    can_adjust: Option<bool>,
    actions: &mut Vec<Action>,
) {
    card(ui, text::mounts_card(), |ui| {
        let path = [PAULDRON_MOUNTS];
        if doc.is_set(&path) {
            ui.horizontal_wrapped(|ui| {
                if row_end(ui, doc, &path, game_shown(doc, &path)) {
                    doc.reset(&path);
                }
            });
        }
        for side in Side::ALL {
            shoulder(ui, doc, side, limits, can_adjust, actions);
        }
    });
}

fn shoulder(
    ui: &mut egui::Ui,
    doc: &mut Document,
    side: Side,
    limits: Option<&Limits>,
    can_adjust: Option<bool>,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let name = match side {
        Side::Left => text::mount_left(),
        Side::Right => text::mount_right(),
    };
    ui.label(RichText::new(name).color(pal.dim).strong().size(12.0));
    let mut on = doc.rack_mount(side).is_some();
    if ui
        .checkbox(&mut on, text::mount_switch())
        .on_hover_text(text::mount_switch_help())
        .changed()
    {
        doc.set_rack_mount_on(side, on);
    }
    let Some(mount) = doc.rack_mount(side) else {
        return;
    };
    let labels = (text::mount_offset(), text::mount_offset_help());
    let offset = Boxes {
        labels,
        range: offset_range(limits),
        decimals: 2,
        suffix: "",
    };
    if let Some(offset) = offset.show(ui, mount.offset, AXES) {
        doc.set_rack_offset(side, offset);
    }
    let rot = Boxes {
        labels: (text::pylon_rot(), text::mount_rot_help()),
        range: rot_range(limits),
        decimals: 1,
        suffix: "°",
    };
    if let Some(rot) = rot.show(ui, mount.rot, AXES) {
        doc.set_rack_rot(side, rot);
    }
    if doc.rack_mount_dropped(side) {
        note(ui, text::mount_dropped(), pal.warn);
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(text::mount_copy())
            .on_hover_text(text::mount_copy_help())
            .clicked()
        {
            doc.mirror_rack_mount(side);
        }
        if let Some(has_kit) = can_adjust
            && ui
                .add_enabled(has_kit, egui::Button::new(text::adjust_in_3d()))
                .on_hover_text(text::mount_adjust_help())
                .on_disabled_hover_text(text::mount_needs_kit())
                .clicked()
        {
            actions.push(Action::AdjustRackMount(side));
        }
    });
}

const AXES: [&str; 3] = ["x ", "y ", "z "];

/// A row of number boxes that share a range.
pub(super) struct Boxes {
    pub labels: (&'static str, &'static str),
    pub range: RangeInclusive<f64>,
    pub decimals: usize,
    pub suffix: &'static str,
}

impl Boxes {
    /// Returns the values when one was changed.
    pub fn show<const N: usize>(
        self,
        ui: &mut egui::Ui,
        values: [f64; N],
        prefixes: [&str; N],
    ) -> Option<[f64; N]> {
        ui.horizontal_wrapped(|ui| self.row(ui, values, prefixes))
            .inner
    }

    /// `show` inside a row of the caller's, which can add to its end.
    pub fn row<const N: usize>(
        self,
        ui: &mut egui::Ui,
        mut values: [f64; N],
        prefixes: [&str; N],
    ) -> Option<[f64; N]> {
        let (label, help) = self.labels;
        row_label(ui, label, help);
        let mut changed = false;
        for (value, prefix) in values.iter_mut().zip(prefixes) {
            let drag = egui::DragValue::new(value)
                .range(self.range.clone())
                .clamp_existing_to_range(false)
                .max_decimals(self.decimals)
                .speed(if self.decimals == 1 { 0.5 } else { 0.02 })
                .prefix(prefix)
                .suffix(self.suffix);
            let size = vec2(POINT_W, ui.spacing().interact_size.y);
            changed |= ui.add_sized(size, drag).on_hover_text(help).changed();
        }
        changed.then_some(values)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use eframe::egui::{Event, Key, Modifiers};

    use super::super::super::test_page::Page;
    use super::*;

    fn page(json: &str, can_adjust: Option<bool>) -> (Page, Rc<RefCell<Vec<Action>>>) {
        let actions = Rc::<RefCell<Vec<Action>>>::default();
        let seen = Rc::clone(&actions);
        let doc = Document::parse(json.as_bytes()).unwrap();
        let page = Page::new(doc, move |ui, doc| {
            show(ui, doc, None, can_adjust, &mut seen.borrow_mut());
        });
        (page, actions)
    }

    const LEFT: &str = r#"{"pauldron_mounts":[{"side":"left","offset":[-0.9,1.3,0.4]}]}"#;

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
    fn a_shoulder_is_switched_on_and_off() {
        let (mut page, _) = page("{}", Some(true));
        assert!(!page.shows(text::mount_copy()));
        page.click(text::mount_switch());
        assert!(page.doc.rack_mount(Side::Left).is_some());
        assert!(page.doc.rack_mount(Side::Right).is_none());
        page.click(text::mount_switch());
        assert_eq!(page.doc, Document::parse(b"{}").unwrap());
    }

    #[test]
    fn a_typed_number_is_held_in_range() {
        let (mut page, _) = page(LEFT, None);
        page.click("x");
        for event in [
            Event::Text("99".into()),
            key(Key::Enter, true),
            key(Key::Enter, false),
        ] {
            page.frame(vec![event]);
        }
        let mount = page.doc.rack_mount(Side::Left).unwrap();
        assert_eq!(mount.offset, [10.0, 1.3, 0.4]);
    }

    #[test]
    fn a_mount_the_game_drops_is_warned_about() {
        let far = r#"{"pauldron_mounts":[{"side":"left","offset":[11,0,0]}]}"#;
        assert!(page(far, None).0.shows(text::mount_dropped()));
        assert!(!page(LEFT, None).0.shows(text::mount_dropped()));
    }

    #[test]
    fn adjusting_in_3d_is_for_the_f4_and_needs_the_kit() {
        assert!(!page(LEFT, None).0.shows(text::adjust_in_3d()));
        for has_kit in [false, true] {
            let (mut page, actions) = page(LEFT, Some(has_kit));
            page.click(text::adjust_in_3d());
            assert_eq!(
                matches!(
                    actions.borrow().as_slice(),
                    [Action::AdjustRackMount(Side::Left)]
                ),
                has_kit
            );
        }
    }
}
