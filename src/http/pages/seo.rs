//! The head ralphjsmit/laravel-seo printed, as the `seo` prop that `<SeoHead>` renders.

use std::path::Path;

use laravel::head::{self, Head};
use laravel::str::Str;
use serde::Serialize;

use super::Visit;
use crate::localization;

/// The title and description of one `SeoDataAttribute` key.
pub struct SeoPage {
    title: &'static str,
    description: &'static str,
    /// The PHP app passed every key through `__()` but the two English docs pages.
    translated: bool,
}

const fn page(title: &'static str, description: &'static str) -> SeoPage {
    SeoPage {
        title,
        description,
        translated: true,
    }
}

/// `SeoDataAttribute::$seoDefinitions['default']`, for pages without a key of their own.
pub const DEFAULT: SeoPage = page("Willkommen", "Toximalistisches Infotainment für bullische Bitcoiner.");
pub const WELCOME: SeoPage = page(
    "Willkommen bei Bitcoin Meetups",
    "Entdecke die Bitcoin Community in deiner Nähe. Finde lokale Meetups und vernetze dich mit Gleichgesinnten.",
);
pub const FOLLOW_THE_RABBIT: SeoPage = page(
    "Follow the Rabbit - Bitcoin Journey",
    "Starte deine Bitcoin-Reise und entdecke spannende Inhalte rund um Bitcoin und Blockchain.",
);
pub const CITIES_INDEX: SeoPage = page(
    "Städteübersicht - Bitcoin Meetups",
    "Durchsuche alle Städte mit aktiven Bitcoin Meetups und finde Events in deiner Nähe.",
);
pub const COURSES_INDEX: SeoPage = page(
    "Bitcoin Kurse - Übersicht",
    "Entdecke unsere vielfältigen Bitcoin-Bildungsangebote und Workshops.",
);
pub const COURSES_LANDINGPAGE: SeoPage = page(
    "Bitcoin Bildung & Kurse",
    "Lerne alles über Bitcoin - von den Grundlagen bis zu fortgeschrittenen Themen.",
);
pub const LECTURERS_INDEX: SeoPage = page(
    "Bitcoin Dozenten - Übersicht",
    "Lerne unsere erfahrenen Bitcoin-Dozenten und ihre Expertise kennen.",
);
pub const MEETUPS_INDEX: SeoPage = page(
    "Bitcoin Meetups - Alle Events",
    "Finde alle aktuellen Bitcoin Meetups und Events in deiner Region.",
);
/// The base of a meetup's own pages, the landing page and its dates; the meetup overrides it.
pub const MEETUPS_LANDINGPAGE: SeoPage = page(
    "Bitcoin Meetups - Community Events",
    "Entdecke Bitcoin Community Events und vernetze dich mit Gleichgesinnten.",
);
pub const MEETUPS_CREATE_EDIT_EVENTS: SeoPage = page(
    "Bitcoin Meetup Events verwalten",
    "Erstelle und bearbeite Bitcoin Meetup Events für deine Community.",
);
/// `meetups_create` has no entry of its own; the PHP app falls back to `default`.
pub const MEETUPS_CREATE: SeoPage = page("Willkommen", "Toximalistisches Infotainment für bullische Bitcoiner.");
pub const MEETUPS_EDIT: SeoPage = page(
    "Meetup bearbeiten - Bitcoin Events",
    "Aktualisiere die Details und Informationen deines Bitcoin Meetups.",
);
pub const CITIES_CREATE: SeoPage = page(
    "Neue Stadt hinzufügen - Bitcoin Meetups",
    "Füge eine neue Stadt hinzu, um Bitcoin Meetups in deiner Region zu organisieren.",
);
pub const CITIES_EDIT: SeoPage = page(
    "Stadt bearbeiten - Bitcoin Meetups",
    "Aktualisiere die Informationen für Bitcoin Meetup Standorte in deiner Stadt.",
);
pub const LECTURERS_CREATE: SeoPage = page(
    "Dozent werden - Bitcoin Education",
    "Werde Bitcoin-Dozent und teile dein Expertenwissen mit der Community.",
);
pub const LECTURERS_EDIT: SeoPage = page(
    "Dozentenprofil bearbeiten",
    "Aktualisiere dein Profil als Bitcoin-Dozent und deine Kursangebote.",
);
pub const COURSES_CREATE: SeoPage = page(
    "Neuen Kurs erstellen - Bitcoin Education",
    "Erstelle einen neuen Bitcoin-Bildungskurs und teile dein Wissen mit der Community.",
);
pub const COURSES_EDIT: SeoPage = page(
    "Kurs bearbeiten - Bitcoin Education",
    "Aktualisiere die Inhalte und Informationen deines Bitcoin-Bildungskurses.",
);
pub const COURSES_EDIT_EVENTS: SeoPage = page(
    "Kursevents bearbeiten - Bitcoin Education",
    "Verwalte die Termine und Details deiner Bitcoin-Bildungsveranstaltungen.",
);
pub const MEETUPS_MAP: SeoPage = page(
    "Bitcoin Meetups Karte",
    "Finde Bitcoin Meetups in deiner Nähe mit unserer interaktiven Karte.",
);
pub const SERVICES_INDEX: SeoPage = page(
    "Self-Hosted Services - Übersicht",
    "Entdecke Bitcoin Self-Hosted Services und dezentrale Angebote der Community.",
);
pub const SERVICES_CREATE: SeoPage = page(
    "Neuen Service erstellen",
    "Füge einen neuen Self-Hosted Service zur Bitcoin Community hinzu.",
);
pub const SERVICES_EDIT: SeoPage = page(
    "Service bearbeiten",
    "Aktualisiere die Details deines Self-Hosted Service.",
);
pub const KI_ASSISTENT: SeoPage = page(
    "EINUNDZWANZIG mit Claude verbinden",
    "Verwalte deine Meetups, Termine und Kurse ganz einfach per Chat – mit der KI von claude.ai. Ganz ohne Technikwissen.",
);
pub const LOGIN: SeoPage = page(
    "Login - Bitcoin Meetups",
    "Logge dich ein, um auf dein Bitcoin Meetup Konto zuzugreifen und an der Community teilzunehmen.",
);
pub const DASHBOARD: SeoPage = page(
    "Dashboard - Bitcoin Meetups",
    "Verwalte deine Bitcoin Meetups, Events und Einstellungen in deinem persönlichen Dashboard.",
);
pub const SETTINGS_PROFILE: SeoPage = page(
    "Profil bearbeiten - Bitcoin Meetups",
    "Aktualisiere deine persönlichen Informationen und Profileinstellungen.",
);
pub const SETTINGS_PASSWORD: SeoPage = page(
    "Passwort ändern - Bitcoin Meetups",
    "Ändere dein Passwort für mehr Sicherheit deines Bitcoin Meetup Kontos.",
);
pub const SETTINGS_APPEARANCE: SeoPage = page(
    "Erscheinungsbild - Einstellungen",
    "Passe das Erscheinungsbild deines Bitcoin Meetup Profils an.",
);
pub const SETTINGS_API_TOKENS: SeoPage = page(
    "API Tokens - Einstellungen",
    "Verwalte deine persönlichen Zugriffstokens für den programmatischen API-Zugriff auf dein Bitcoin Meetup Konto.",
);
pub const SETTINGS_LINK_IDENTITY: SeoPage = page(
    "Konten verbinden - Einstellungen",
    "Verbinde dein Lightning- und Nostr-Konto, ohne deine Meetup-Leaderships zu verlieren.",
);
pub const SETTINGS_WEBHOOKS: SeoPage = page(
    "Webhooks - Einstellungen",
    "Verwalte deine Webhook-Subscriptions für Änderungen an Meetups und Meetup-Terminen.",
);
pub const DOCS_WEBSOCKETS: SeoPage = SeoPage {
    title: "Realtime change feed - EINUNDZWANZIG API",
    description: "WebSocket channels and the /api/changes cursor feed: learn about created, updated and deleted meetups, dates, cities, courses and lecturers as they happen.",
    translated: false,
};
pub const DOCS_WEBHOOKS: SeoPage = SeoPage {
    title: "Outbound webhooks - EINUNDZWANZIG API",
    description: "Register a URL and receive a signed HTTP POST for every created, updated or deleted meetup and meetup date: headers, HMAC verification in TypeScript, retry schedule and gap recovery.",
    translated: false,
};

const ROBOTS: &str = "max-snippet:-1,max-image-preview:large,max-video-preview:-1";
/// The length `SeoTrait` cut a record's intro to for the description.
const DESCRIPTION_LIMIT: usize = 50;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seo {
    pub title: String,
    pub description: String,
    pub author: String,
    pub image: String,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub url: String,
    pub canonical: String,
    pub site_name: String,
    pub twitter_site: String,
    pub locale: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub robots: String,
    pub twitter_card: TwitterCard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TwitterCard {
    Summary,
    SummaryLargeImage,
}

impl Seo {
    /// The head of `page` with `get_domain_attributes()`: author, X account and image follow the
    /// session's `lang_country`, the site name the portal.
    pub async fn new(visit: &Visit, page: SeoPage) -> laravel::Result<Self> {
        let (title, description) = if page.translated {
            (
                localization::trans(page.title).await?,
                localization::trans(page.description).await?,
            )
        } else {
            (page.title.to_owned(), page.description.to_owned())
        };
        let lang_country = visit.lang_country.as_str();
        let image = social_image_path(lang_country, &laravel::config().app.public_path(""));
        let (width, height) = image::image_dimensions(laravel::config().app.public_path(&image))
            .map_or((None, None), |(width, height)| (Some(width), Some(height)));
        let canonical = visit.canonical();
        set_document_title(&title);

        Ok(Self {
            title,
            description,
            author: author(lang_country).to_owned(),
            image: crate::http::url::to(&image),
            image_width: width,
            image_height: height,
            url: canonical.clone(),
            canonical,
            site_name: localization::Domain::current().app_name,
            twitter_site: twitter_site(lang_country).to_owned(),
            locale: lang_country.replace('-', "_"),
            kind: "website".to_owned(),
            robots: ROBOTS.to_owned(),
            twitter_card: twitter_card(width, height),
        })
    }

    /// `SeoTrait`'s record override: its name as the title, its intro cut to 50 characters as
    /// the description, when it has one.
    pub fn about(mut self, title: &str, intro: Option<&str>) -> Self {
        self.title = title.to_owned();
        set_document_title(title);
        if let Some(intro) = intro.filter(|intro| !intro.is_empty()) {
            self.description = intro.limit(DESCRIPTION_LIMIT);
        }
        self
    }

    /// An image the server can't measure, such as an uploaded logo behind its URL.
    pub fn with_external_image(mut self, url: String) -> Self {
        self.image = url;
        self.image_width = None;
        self.image_height = None;
        self.twitter_card = TwitterCard::SummaryLargeImage;
        self
    }
}

/// The server-rendered `<title>`: the page's title as laravel-seo printed it, without the
/// framework's `%s · {app name}` template. `SeoHead` sets the same title on the client.
fn set_document_title(title: &str) {
    head::merge(Head::new().exact_title(title));
}

/// `social_image_path()`: the 1200x630 preview of the `lang_country`, then of its language, then
/// `domain_image_path()`, the portal motif; relative to `public/`.
pub fn social_image_path(lang_country: &str, public: &Path) -> String {
    let language = lang_country.split('-').next().unwrap_or_default().to_lowercase();
    let exists = |path: &String| public.join(path).is_file();

    Some(format!("img/social/{lang_country}.png"))
        .filter(exists)
        .or_else(|| Some(format!("img/social/{language}.png")).filter(|path| !language.is_empty() && exists(path)))
        .unwrap_or_else(|| match lang_country {
            "es-CL" | "es-CO" => "img/domains/lat.png".to_owned(),
            _ => Some(format!("img/domains/{lang_country}.jpg"))
                .filter(exists)
                .unwrap_or_else(|| "img/domains/twenty-one.png".to_owned()),
        })
}

/// The card laravel-seo picks: the large one for a wide image of 1.5:1 and up.
fn twitter_card(width: Option<u32>, height: Option<u32>) -> TwitterCard {
    match (width, height) {
        (Some(width), Some(height)) if height > 0 && f64::from(width) / f64::from(height) >= 1.5 => {
            TwitterCard::SummaryLargeImage
        }
        _ => TwitterCard::Summary,
    }
}

/// `$countryAuthorMapping`, with `einundzwanzig` for every other `lang_country`.
fn author(lang_country: &str) -> &'static str {
    match lang_country {
        "en-AU" | "en-CA" | "en-CH" | "en-GB" | "en-US" => "twenty-one",
        "es-ES" | "es-CL" | "es-CO" => "veintiuno",
        "nl-NL" => "eenentwintig",
        "pl-PL" => "dwadzieścia",
        "hu-HU" => "huszonegy",
        _ => "einundzwanzig",
    }
}

/// `$countryTwitterMapping`, with `_einundzwanzig_` for every other `lang_country`.
fn twitter_site(lang_country: &str) -> &'static str {
    match lang_country {
        "es-CL" | "es-CO" => "veintiunolat",
        "nl-NL" => "_Eenentwintig_",
        "pl-PL" => "21BitcoinPolska",
        "hu-HU" => "HUSZONEGYworld",
        _ => "_einundzwanzig_",
    }
}
