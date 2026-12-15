//! The profile row above the mod list, and the dialog that names or deletes a profile.

use eframe::egui::{self, Align, Layout, RichText, Stroke, vec2};
use ndiv_mod_manager::profiles::MAX_NAME;

use super::Action;
use super::theme::Palette;
use super::widgets::{self, caps_label};
use crate::{App, ProfileDialog};

pub fn row(app: &App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        caps_label(ui, "PROFILE");
        let Some(profiles) = &app.profiles else {
            let pal = Palette::of(ui);
            ui.label(RichText::new("profiles.json could not be read").color(pal.danger));
            return;
        };
        egui::ComboBox::from_id_salt("profile")
            .selected_text(profiles.active())
            .width(220.0)
            .truncate()
            .show_ui(ui, |ui| {
                for name in profiles.names() {
                    let active = name == profiles.active();
                    if ui.selectable_label(active, name).clicked() && !active {
                        actions.push(Action::SelectProfile(name.to_owned()));
                    }
                }
            })
            .response
            .on_hover_text("Each profile keeps its own ticks. Launch applies the one shown.");
        if ui
            .button("New…")
            .on_hover_text("A new profile with the same ticks as this one")
            .clicked()
        {
            actions.push(Action::AskProfile(ProfileDialog::New(String::new())));
        }
        if ui.button("Rename…").clicked() {
            let name = profiles.active().to_owned();
            actions.push(Action::AskProfile(ProfileDialog::Rename(name)));
        }
        if ui
            .add_enabled(profiles.can_delete(), egui::Button::new("Delete…"))
            .on_hover_text("Delete this profile. The mods are kept.")
            .on_disabled_hover_text("The only profile can't be deleted")
            .clicked()
        {
            actions.push(Action::AskProfile(ProfileDialog::Delete));
        }
    });
}

/// Escape or a click outside cancels.
pub fn dialog(app: &mut App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let (Some(profiles), Some(dialog)) = (&app.profiles, &mut app.profile_dialog) else {
        return;
    };
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("profile_dialog"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(380.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let title = |ui: &mut egui::Ui, text: String| {
                ui.add(egui::Label::new(RichText::new(text).size(17.0).strong()).wrap());
            };
            let (confirm, problem) = match dialog {
                ProfileDialog::New(draft) => {
                    title(ui, "New profile".into());
                    name_box(ui, draft);
                    ("Create", profiles.check_name(draft, None).err())
                }
                ProfileDialog::Rename(draft) => {
                    title(ui, format!("Rename {}", profiles.active()));
                    name_box(ui, draft);
                    let own = Some(profiles.active());
                    ("Rename", profiles.check_name(draft, own).err())
                }
                ProfileDialog::Delete => {
                    title(ui, format!("Delete the profile {}?", profiles.active()));
                    ui.label(RichText::new("Its ticks are lost. The mods are kept."));
                    ("Delete", None)
                }
            };
            if let Some(problem) = problem {
                ui.label(RichText::new(problem).color(pal.dim));
            }
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter))
                && !matches!(dialog, ProfileDialog::Delete);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ok = if matches!(dialog, ProfileDialog::Delete) {
                    let delete =
                        egui::Button::new(RichText::new(confirm).color(pal.panel).strong())
                            .fill(pal.danger)
                            .min_size(vec2(0.0, 28.0));
                    ui.add(delete).clicked()
                } else {
                    widgets::primary_button(ui, confirm, problem.is_none()).clicked()
                };
                if ok || (entered && problem.is_none()) {
                    actions.push(Action::ConfirmProfile);
                }
                if ui
                    .add(egui::Button::new("Cancel").min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelProfile);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CancelProfile);
    }
}

fn name_box(ui: &mut egui::Ui, draft: &mut String) {
    ui.add(
        egui::TextEdit::singleline(draft)
            .hint_text("Profile name")
            .char_limit(MAX_NAME)
            .desired_width(f32::INFINITY),
    )
    .request_focus();
}
