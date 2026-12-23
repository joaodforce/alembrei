use serde::Deserialize;

/// Every piece of text the apps show, in one language.
///
/// Both apps read these, so a missing or misspelled key fails the tests
/// instead of reaching a screen.
#[derive(Debug, Clone, PartialEq, Deserialize, uniffi::Record)]
#[serde(deny_unknown_fields)]
pub struct Texts {
    pub new_reminder: String,
    pub title_hint: String,
    pub add_once: String,
    pub add_daily: String,
    pub critical: String,
    pub start_week_test: String,
    pub week_test_title: String,
    pub done: String,
    pub snooze: String,
    pub remove: String,
    pub upcoming: String,
    pub nothing_upcoming: String,
    pub report: String,
    pub delivered: String,
    pub missing: String,
    pub worst_delay: String,
    pub alerts_ready: String,
    pub alerts_blocked: String,
    pub allow: String,
    pub channel_normal: String,
    pub channel_critical: String,
}

const ENGLISH: &str = include_str!("../../i18n/en.json");
const PORTUGUESE: &str = include_str!("../../i18n/pt-BR.json");
const SPANISH: &str = include_str!("../../i18n/es-419.json");

/// Returns the texts for a language tag such as `pt-BR`. Unknown languages get English.
#[uniffi::export]
pub fn texts(language_tag: String) -> Texts {
    let language = language_tag.split(['-', '_']).next().unwrap_or_default();
    let source = match language.to_ascii_lowercase().as_str() {
        "pt" => PORTUGUESE,
        "es" => SPANISH,
        _ => ENGLISH,
    };
    serde_json::from_str(source).expect("bundled texts are checked by the tests")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_is_complete() {
        for source in [ENGLISH, PORTUGUESE, SPANISH] {
            serde_json::from_str::<Texts>(source).unwrap();
            let map: std::collections::BTreeMap<String, String> =
                serde_json::from_str(source).unwrap();
            for (key, text) in map {
                assert!(!text.trim().is_empty(), "{key} is empty");
            }
        }
    }

    #[test]
    fn language_tags_pick_the_right_texts() {
        assert_eq!(texts("pt-BR".into()).done, "Feito");
        assert_eq!(texts("pt_PT".into()).done, "Feito");
        assert_eq!(texts("es-MX".into()).done, "Hecho");
        assert_eq!(texts("de-DE".into()).done, "Done");
    }
}
