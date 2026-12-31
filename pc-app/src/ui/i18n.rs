//! Lightweight bilingual (Vietnamese / English) strings for EbutYou PC Native UI.

pub fn tr<'a>(en: bool, vi: &'a str, en_s: &'a str) -> &'a str {
    if en {
        en_s
    } else {
        vi
    }
}
