//! `ki-assistent` and `kaninchenbau`: pages whose content lives in the components.

use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::pages::choosers::{self, LanguageOption};
use crate::http::pages::{Seo, Visit, seo};
use crate::http::url;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KiAssistent {
    seo: Seo,
    mcp_url: String,
    languages: Vec<LanguageOption>,
    api_reference_url: String,
    portal_url: String,
}

#[derive(Serialize)]
struct Kaninchenbau {
    seo: Seo,
}

pub async fn ki_assistent(request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;

    Ok(inertia::render(
        "KiAssistent",
        KiAssistent {
            seo: Seo::new(&visit, seo::KI_ASSISTENT).await?,
            mcp_url: url::to("mcp"),
            languages: choosers::languages(),
            api_reference_url: url::to("docs/api"),
            portal_url: url::to("welcome"),
        },
    ))
}

pub async fn kaninchenbau(request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;

    Ok(inertia::render(
        "Kaninchenbau",
        Kaninchenbau {
            seo: Seo::new(&visit, seo::FOLLOW_THE_RABBIT).await?,
        },
    ))
}
