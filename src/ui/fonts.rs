//! Chinese, Japanese, Korean, emoji and Arabic, from the fonts Windows ships. egui's own have
//! none, or few. All are always loaded, so a mod named in any of them reads right whatever the
//! window is written in.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use ndiv_mod_manager::text::Lang;

/// Each script's fonts, best first.
const HANS: &[&str] = &["msyh.ttc", "simsun.ttc"];
const HANT: &[&str] = &["msjh.ttc", "mingliu.ttc"];
const JA: &[&str] = &["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"];
const KO: &[&str] = &["malgun.ttf", "gulim.ttc", "batang.ttc"];
const EMOJI: &[&str] = &["seguiemj.ttf"];
const ARABIC: &[&str] = &["segoeui.ttf"];

/// Sets the fonts for `lang`. The scripts share characters but draw some differently, so the
/// language's own comes first.
pub fn install(ctx: &egui::Context, lang: Lang) {
    let order = match lang {
        Lang::En
        | Lang::ZhHans
        | Lang::Es
        | Lang::Ru
        | Lang::PtBr
        | Lang::El
        | Lang::De
        | Lang::Fr
        | Lang::FrCa
        | Lang::Pl
        | Lang::Uk => [HANS, HANT, JA, KO],
        Lang::ZhHant => [HANT, HANS, JA, KO],
        Lang::Ja => [JA, HANS, HANT, KO],
        Lang::Ko => [KO, HANS, HANT, JA],
    };
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
        .join("Fonts");
    let mut fonts = FontDefinitions::default();
    for names in order.into_iter().chain([EMOJI, ARABIC]) {
        let found = names
            .iter()
            .find_map(|name| Some((*name, std::fs::read(dir.join(name)).ok()?)));
        let Some((name, bytes)) = found else {
            log::warn!("fonts: none of {names:?} in {}", dir.display());
            continue;
        };
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            // After egui's own, so Latin text looks the same in every language.
            fonts
                .families
                .entry(family)
                .or_default()
                .push(name.to_owned());
        }
    }
    ctx.set_fonts(fonts);
    ctx.add_plugin(super::bidi::WordOrder);
}
