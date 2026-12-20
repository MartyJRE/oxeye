//! Port of `ninjabrainbot.util.I18n` and `ninjabrainbot.io.LanguageResources`.
//!
//! The `.properties` files are embedded straight from the Java resources directory instead of
//! being copied, so there is a single source of truth while both applications ship. When the
//! Java sources are removed, move the directory into this crate and fix the paths below.

pub mod format;
pub mod properties;

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

pub use format::{format, format_with, Arg, FormatError, NumberLocale};

macro_rules! lang_file {
    ($name:literal) => {
        include_str!(concat!("../../../../../src/main/resources/lang/", $name, ".properties"))
    };
}

const ROOT: &str = lang_file!("I18n");

/// A supported UI language. `tag` is what Java's `Locale.toLanguageTag()` returns and what is stored in the
/// `language_v2` preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    pub tag: &'static str,
    /// Suffix of the resource file name, `I18n_<suffix>.properties`.
    pub resource_suffix: &'static str,
    source: &'static str,
}

/// Same order as `LanguageResources.getAllLanguageResourceNames`.
pub const SUPPORTED_LANGUAGES: [Language; 16] = [
    Language { tag: "en-US", resource_suffix: "en_US", source: lang_file!("I18n_en_US") },
    Language { tag: "es-ES", resource_suffix: "es_ES", source: lang_file!("I18n_es_ES") },
    Language { tag: "it-IT", resource_suffix: "it_IT", source: lang_file!("I18n_it_IT") },
    Language { tag: "ja-JP", resource_suffix: "ja_JP", source: lang_file!("I18n_ja_JP") },
    // Java's `new Locale("ja", "Ryukyuan")` upper-cases the region and formats as the tag "ja".
    Language { tag: "ja", resource_suffix: "ja_Ryukyuan", source: lang_file!("I18n_ja_Ryukyuan") },
    Language { tag: "ko-KR", resource_suffix: "ko_KR", source: lang_file!("I18n_ko_KR") },
    Language { tag: "pl-PL", resource_suffix: "pl_PL", source: lang_file!("I18n_pl_PL") },
    Language { tag: "pt-PT", resource_suffix: "pt_PT", source: lang_file!("I18n_pt_PT") },
    Language { tag: "pt-BR", resource_suffix: "pt_BR", source: lang_file!("I18n_pt_BR") },
    Language { tag: "ru-RU", resource_suffix: "ru_RU", source: lang_file!("I18n_ru_RU") },
    Language { tag: "zh-CN", resource_suffix: "zh_CN", source: lang_file!("I18n_zh_CN") },
    Language { tag: "zh-TW", resource_suffix: "zh_TW", source: lang_file!("I18n_zh_TW") },
    Language { tag: "fr-FR", resource_suffix: "fr_FR", source: lang_file!("I18n_fr_FR") },
    Language { tag: "uk-UA", resource_suffix: "uk_UA", source: lang_file!("I18n_uk_UA") },
    Language { tag: "cs-CZ", resource_suffix: "cs_CZ", source: lang_file!("I18n_cs_CZ") },
    Language { tag: "tr-TR", resource_suffix: "tr_TR", source: lang_file!("I18n_tr_TR") },
];

pub const DEFAULT_LANGUAGE: Language = SUPPORTED_LANGUAGES[0];

impl Language {
    pub fn from_tag(tag: &str) -> Option<Language> {
        SUPPORTED_LANGUAGES.iter().copied().find(|l| l.tag == tag)
    }

    pub fn is_supported(tag: &str) -> bool {
        Self::from_tag(tag).is_some()
    }

    /// Mirrors the static initializer of `I18n`: the stored `language_v2` tag wins, then the system locale
    /// if supported, then English. The bool says whether the choice should be written back to the preference.
    pub fn resolve(stored_tag: Option<&str>, system_tag: &str) -> (Language, bool) {
        if let Some(language) = stored_tag.and_then(Language::from_tag) {
            return (language, false);
        }
        (Language::from_tag(system_tag).unwrap_or(DEFAULT_LANGUAGE), true)
    }

    /// The file's own entries, without the English fallback.
    pub fn own_entries(&self) -> Result<HashMap<String, String>, properties::MalformedUnicodeEscape> {
        properties::parse(self.source)
    }

    pub fn file_name(&self) -> String {
        format!("I18n_{}.properties", self.resource_suffix)
    }
}

pub const ROOT_FILE_NAME: &str = "I18n.properties";

fn root_entries() -> &'static HashMap<String, String> {
    static ROOT_MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    ROOT_MAP.get_or_init(|| properties::parse(ROOT).expect("I18n.properties is well formed"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum I18nError {
    MissingKey(String),
    Format { key: String, error: FormatError },
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            I18nError::MissingKey(key) => write!(f, "Can't find resource for bundle, key {key}"),
            I18nError::Format { key, error } => write!(f, "bad format in '{key}': {error}"),
        }
    }
}

impl std::error::Error for I18nError {}

/// A language's strings with `I18n.properties` (English) as the fallback for missing keys.
#[derive(Debug, Clone)]
pub struct I18n {
    language: Language,
    own: HashMap<String, String>,
    number_locale: NumberLocale,
}

impl I18n {
    pub fn new(language: Language) -> Self {
        let own = language.own_entries().unwrap_or_else(|e| panic!("{} is malformed: {e}", language.file_name()));
        Self { language, own, number_locale: NumberLocale::US }
    }

    pub fn english() -> Self {
        Self::new(DEFAULT_LANGUAGE)
    }

    /// Java formats numbers with the JVM default locale, which is independent of the UI language.
    pub fn with_number_locale(mut self, number_locale: NumberLocale) -> Self {
        self.number_locale = number_locale;
        self
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn raw(&self, key: &str) -> Option<&str> {
        self.own.get(key).or_else(|| root_entries().get(key)).map(String::as_str)
    }

    /// `I18n.get(key, args...)`.
    pub fn get(&self, key: &str, args: &[Arg]) -> Result<String, I18nError> {
        let template = self.raw(key).ok_or_else(|| I18nError::MissingKey(key.to_owned()))?;
        format_with(self.number_locale, template, args)
            .map_err(|error| I18nError::Format { key: key.to_owned(), error })
    }

    /// Every key of the English bundle that this language does not define itself (it falls back to English).
    pub fn missing_own_keys(&self) -> Vec<&str> {
        let mut missing: Vec<&str> =
            root_entries().keys().filter(|k| !self.own.contains_key(*k)).map(String::as_str).collect();
        missing.sort_unstable();
        missing
    }

    /// All keys visible through this bundle (own keys plus the English fallback).
    pub fn keys(&self) -> std::collections::HashSet<&str> {
        self.own.keys().chain(root_entries().keys()).map(String::as_str).collect()
    }

    pub fn locale_requires_extra_space(&self) -> bool {
        self.language.tag != "en-US"
    }
}

/// All keys of the English bundle, sorted.
pub fn root_keys() -> Vec<&'static str> {
    let mut keys: Vec<&str> = root_entries().keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}

#[cfg(test)]
mod tests;
