//! The lines the React frontend translates with. `lang/frontend-keys.json` lists every key a `t()` or `tChoice()` call
//! in `resources/js` uses (`npm run i18n:keys` writes it); each locale gets those lines resolved the way Laravel's
//! translator would, so a page carries a few hundred lines instead of the whole `lang/<locale>.json`.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use laravel::container::singleton;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{LOCALES, Translator, parse};

/// The shape `useTranslator()` reads (`resources/js/lib/translation.ts`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lines<'a> {
    locale: &'a str,
    fallback_locale: &'a str,
    /// `__($key)` for every key that doesn't resolve to itself.
    lines: BTreeMap<&'a str, &'a str>,
    /// For a `trans_choice` key the locale lacks: the fallback locale's line, counted by its plural rule.
    choices: BTreeMap<&'a str, &'a str>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    keys: Vec<String>,
    choice_keys: Vec<String>,
}

/// The lines of the request's translator locale, as the shared `translations` prop carries them.
pub async fn shared() -> laravel::Result<Shared> {
    let locale = super::translator_locale();
    let frontend = laravel::resolve::<FrontendTranslations>().await?;
    if let Some(shared) = frontend.locales.get(locale.as_str()) {
        return Ok(shared.clone());
    }

    // A session may hold a locale of `lang-country.allowed` without files of its own (`fr`): Laravel shows its keys
    // and the fallback locale's group lines.
    let translator = laravel::resolve::<Translator>().await?;
    Shared::new(&translator, &frontend.manifest, &locale)
}

/// Every portal locale's frontend lines, built once per process.
pub struct FrontendTranslations {
    manifest: Manifest,
    locales: HashMap<&'static str, Shared>,
}

/// One locale's lines and the key the client caches them under. The key carries a hash of the lines, so a client
/// that kept the lines of an older deploy asks for them again. The lines sit behind an `Arc`: most requests come from
/// a client that already has them, and those never copy them.
#[derive(Clone)]
pub struct Shared {
    pub cache_key: String,
    pub lines: Arc<Value>,
}

impl Shared {
    fn new(translator: &Translator, manifest: &Manifest, locale: &str) -> laravel::Result<Self> {
        let lines = serde_json::to_value(lines(translator, manifest, locale))?;
        let mut hasher = DefaultHasher::new();
        lines.to_string().hash(&mut hasher);

        Ok(Self {
            cache_key: format!("translations.{locale}.{:016x}", hasher.finish()),
            lines: Arc::new(lines),
        })
    }
}

#[singleton]
async fn frontend_translations() -> laravel::Result<FrontendTranslations> {
    let translator = laravel::resolve::<Translator>().await?;
    let manifest: Manifest = parse("frontend-keys.json")?
        .ok_or_else(|| laravel::Error::msg("lang/frontend-keys.json is missing; run `npm run i18n:keys`"))?;
    let locales = LOCALES
        .into_iter()
        .map(|locale| Ok((locale, Shared::new(&translator, &manifest, locale)?)))
        .collect::<laravel::Result<_>>()?;

    Ok(FrontendTranslations { manifest, locales })
}

fn lines<'a>(translator: &'a Translator, manifest: &'a Manifest, locale: &'a str) -> Lines<'a> {
    let fallback_locale = translator.fallback_locale();
    let lines = manifest
        .keys
        .iter()
        .chain(&manifest.choice_keys)
        .filter_map(|key| Some((key.as_str(), translator.line(locale, key).filter(|line| line != key)?)))
        .collect();
    // `Translator::localeForChoice`: a key the locale doesn't have is counted in the fallback locale.
    let choices = manifest
        .choice_keys
        .iter()
        .filter(|key| !translator.has(locale, key))
        .map(|key| (key.as_str(), translator.line(fallback_locale, key).unwrap_or(key)))
        .collect();

    Lines {
        locale,
        fallback_locale,
        lines,
        choices,
    }
}
