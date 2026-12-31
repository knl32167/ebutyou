//! Fast-startup international font fallback chain using built-in Windows system fonts.
//! - Loads primary UI font (`Segoe UI`) synchronously in <5ms for instant Vietnamese/Latin startup.
//! - Loads CJK (Chinese/Korean/Japanese), Arabic/Persian/Hebrew, Thai/Lao, Indic, African scripts,
//!   Symbols, and Emoji fallbacks on a background thread and swaps them into `egui` with zero hitch.
//! - Zero extra EXE bloat (reads directly from `C:\Windows\Fonts`).

use eframe::egui;

#[cfg(target_os = "windows")]
const PRIMARY_FONTS: &[(&str, &str)] = &[
    ("ebut_ui", r"C:\Windows\Fonts\segoeui.ttf"),
    ("ebut_ui_arial", r"C:\Windows\Fonts\arial.ttf"),
    ("ebut_ui_tahoma", r"C:\Windows\Fonts\tahoma.ttf"),
];

#[cfg(target_os = "windows")]
const FALLBACK_GROUPS: &[&[(&str, &str, u32)]] = &[
    // Simplified / Traditional Chinese & CJK
    &[
        ("ebut_cjk_msyh", r"C:\Windows\Fonts\msyh.ttc", 0),
        ("ebut_cjk_simsun", r"C:\Windows\Fonts\simsun.ttc", 0),
    ],
    // Traditional Chinese extension
    &[("ebut_tc_mingliu", r"C:\Windows\Fonts\mingliub.ttc", 0)],
    // Korean Hangul
    &[("ebut_ko_malgun", r"C:\Windows\Fonts\malgun.ttf", 0)],
    // Japanese Kana / Kanji
    &[
        ("ebut_ja_yugoth", r"C:\Windows\Fonts\YuGothR.ttc", 0),
        ("ebut_ja_meiryo", r"C:\Windows\Fonts\meiryo.ttc", 0),
        ("ebut_ja_msgothic", r"C:\Windows\Fonts\msgothic.ttc", 0),
    ],
    // Arabic / Persian / Urdu / Hebrew
    &[
        ("ebut_ar_tahoma", r"C:\Windows\Fonts\tahoma.ttf", 0),
        ("ebut_ar_arial", r"C:\Windows\Fonts\arial.ttf", 0),
    ],
    // Thai / Lao
    &[
        ("ebut_th_leelawui", r"C:\Windows\Fonts\LeelawUI.ttf", 0),
        ("ebut_th_leelawad", r"C:\Windows\Fonts\LEELAWAD.TTF", 0),
    ],
    // Indic scripts (Hindi, Bengali, Tamil, Telugu, etc.)
    &[("ebut_indic_nirmala", r"C:\Windows\Fonts\Nirmala.ttf", 0)],
    // African / Ethiopic / misc scripts
    &[("ebut_ebrima", r"C:\Windows\Fonts\ebrima.ttf", 0)],
    &[("ebut_gadugi", r"C:\Windows\Fonts\gadugi.ttf", 0)],
    // Symbols & Emoji in YouTube titles
    &[("ebut_sym", r"C:\Windows\Fonts\seguisym.ttf", 0)],
    &[("ebut_emoji", r"C:\Windows\Fonts\seguiemj.ttf", 0)],
    // Broad last-resort Unicode fallback if installed
    &[("ebut_arialuni", r"C:\Windows\Fonts\ARIALUNI.TTF", 0)],
];

/// Installs primary UI font synchronously and loads international fallbacks off-thread.
pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(build_fast_base_fonts());

    #[cfg(target_os = "windows")]
    {
        let ctx_c = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("ebut-font-fallback".to_string())
            .spawn(move || {
                let full = build_full_font_definitions();
                ctx_c.set_fonts(full);
                ctx_c.request_repaint();
            });
    }
}

fn build_fast_base_fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    #[cfg(target_os = "windows")]
    {
        for (name, path) in PRIMARY_FONTS {
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert((*name).to_string(), egui::FontData::from_owned(bytes));
                if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    fam.insert(0, (*name).to_string());
                }
                if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                    fam.push((*name).to_string());
                }
                break;
            }
        }
    }
    fonts
}

/// Builds the full international `FontDefinitions` (primary + CJK + Korean + Japanese + Arabic + Thai + Indic + Symbols).
pub fn build_full_font_definitions() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    #[cfg(target_os = "windows")]
    {
        let mut primary_name: Option<String> = None;
        let mut loaded_paths: Vec<String> = Vec::new();
        for (name, path) in PRIMARY_FONTS {
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert((*name).to_string(), egui::FontData::from_owned(bytes));
                primary_name = Some((*name).to_string());
                loaded_paths.push((*path).to_ascii_lowercase());
                break;
            }
        }

        let mut fallbacks: Vec<String> = Vec::new();
        for group in FALLBACK_GROUPS {
            for (name, path, index) in *group {
                let lower = (*path).to_ascii_lowercase();
                if loaded_paths.contains(&lower) {
                    // Already loaded (e.g. primary was arial/tahoma)
                    break;
                }
                let Ok(bytes) = std::fs::read(path) else {
                    continue;
                };
                let mut data = egui::FontData::from_owned(bytes);
                data.index = *index;
                fonts.font_data.insert((*name).to_string(), data);
                loaded_paths.push(lower);
                fallbacks.push((*name).to_string());
                break;
            }
        }

        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            // Order: Primary -> International Windows fallbacks -> egui built-in defaults
            let mut ordered = Vec::new();
            if let Some(p) = &primary_name {
                ordered.push(p.clone());
            }
            ordered.extend(fallbacks.iter().cloned());
            ordered.extend(fam.iter().cloned());
            *fam = ordered;
        }
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            if let Some(p) = &primary_name {
                fam.push(p.clone());
            }
            fam.extend(fallbacks);
        }
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_international_font_glyph_coverage() {
        let defs = build_full_font_definitions();
        let fonts = egui::epaint::text::Fonts::new(1.0, 2048, defs);
        let fid = egui::FontId::proportional(14.0);

        let samples: &[(&str, char)] = &[
            ("Vietnamese e-circumflex-acute", 'ế'),
            ("Vietnamese D-stroke", 'Đ'),
            ("Chinese zhong", '中'),
            ("Chinese wen", '文'),
            ("Japanese hiragana a", 'あ'),
            ("Japanese katakana ka", 'カ'),
            ("Korean hangul han", '한'),
            ("Korean hangul geul", '글'),
            ("Arabic ain", 'ع'),
            ("Arabic meem", 'م'),
            ("Thai ko kai", 'ก'),
            ("Hindi a", 'अ'),
            ("Music symbol", '♪'),
        ];

        let mut missing = Vec::new();
        for (label, ch) in samples {
            let ok = fonts.has_glyph(&fid, *ch);
            if !ok {
                missing.push(format!("{label} ('{ch}' U+{:04X})", *ch as u32));
            }
        }
        assert!(
            missing.is_empty(),
            "Missing international glyphs in font fallback chain: {:?}",
            missing
        );
    }
}
