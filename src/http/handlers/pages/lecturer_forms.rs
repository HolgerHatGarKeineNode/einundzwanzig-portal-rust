//! `lecturers.create` and `lecturers.edit`: a lecturer with avatar, links and payment details.

use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::MorphType;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::lecturers;
use crate::http::pages::existing_country;
use crate::http::pages::seo::{self, SeoPage};
use crate::http::pages::{LocalMoment, Seo, Visit};
use crate::http::requests::input;
use crate::http::requests::lecturer::{self as requests, Rules};
use crate::http::url;
use crate::localization::trans;
use crate::models::{Lecturer, LecturerPolicy, User};

/// The optional avatar of a form save; the other fields are read as the request's input.
#[laravel::input]
#[validate(authenticated)]
pub struct AvatarUpload {
    pub avatar: Option<UploadedFile>,
}

/// The form's fields, named as the PHP components' public properties.
#[derive(Serialize)]
struct FormValues {
    name: String,
    subtitle: Option<String>,
    intro: Option<String>,
    description: Option<String>,
    active: bool,
    website: Option<String>,
    twitter_username: Option<String>,
    nostr: Option<String>,
    lightning_address: Option<String>,
    lnurl: Option<String>,
    node_id: Option<String>,
    paynym: Option<String>,
}

/// What the edit page shows of the lecturer besides its fields.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormLecturer {
    id: i64,
    name: String,
    avatar: Option<String>,
    creator_name: Option<String>,
    created_at: Option<LocalMoment>,
    updated_at: Option<LocalMoment>,
}

/// `lecturers.create`: an empty form, the lecturer active.
pub async fn create(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    if !LecturerPolicy::create(&user) {
        return Err(laravel::abort(403));
    }
    let form = FormValues {
        name: String::new(),
        subtitle: None,
        intro: None,
        description: None,
        active: true,
        website: None,
        twitter_username: None,
        nostr: None,
        lightning_address: None,
        lnurl: None,
        node_id: None,
        paynym: None,
    };

    render(
        &request,
        seo::LECTURERS_CREATE,
        None,
        form,
        url::to(&format!("{country}/lecturers")),
    )
    .await
}

/// `createLecturer`: the lecturer, then its avatar, then on to the edit page.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    if !LecturerPolicy::create(&user) {
        return Err(laravel::abort(403));
    }
    let upload: AvatarUpload = request.validate().await?;
    let input = input(&request);
    let fields = requests::validate(&input, Rules::Form(None), upload.avatar.as_ref()).await?;

    let lecturer = lecturers::create(&fields, &user).await?;
    if let Some(avatar) = &upload.avatar {
        crate::media::add(
            MorphType::of::<Lecturer>(),
            lecturer.id,
            "avatar",
            &lecturer.name,
            avatar,
        )
        .await?;
    }

    Ok(Redirect::to(edit_url(&country, lecturer.id)).with("status", trans("Dozent erfolgreich erstellt!").await?))
}

/// `lecturers.edit`: only who may update the lecturer reaches it.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    mut lecturer: Lecturer,
    request: Request,
) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    if !LecturerPolicy::update(&user, &lecturer).await? {
        return Err(laravel::abort(403));
    }
    lecturer.load((Lecturer::avatar, Lecturer::creator)).await?;

    let form = FormValues {
        name: lecturer.name.clone(),
        subtitle: lecturer.subtitle.clone(),
        intro: lecturer.intro.clone(),
        description: lecturer.description.clone(),
        active: lecturer.active,
        website: lecturer.website.clone(),
        twitter_username: lecturer.twitter_username.clone(),
        nostr: lecturer.nostr.clone(),
        lightning_address: lecturer.lightning_address.clone(),
        lnurl: lecturer.lnurl.clone(),
        node_id: lecturer.node_id.clone(),
        paynym: lecturer.paynym.clone(),
    };
    let shown = FormLecturer {
        id: lecturer.id,
        name: lecturer.name.clone(),
        // The edit page showed the original, not a conversion.
        avatar: match lecturer.avatar.as_ref() {
            Some(avatar) => Some(avatar.url().await?),
            None => None,
        },
        creator_name: lecturer.creator.as_ref().map(|creator| creator.name.clone()),
        created_at: lecturer.created_at.map(LocalMoment::of),
        updated_at: lecturer.updated_at.map(LocalMoment::of),
    };
    let submit = url::to(&format!("{country}/lecturers/{}", lecturer.id));

    render(&request, seo::LECTURERS_EDIT, Some(shown), form, submit).await
}

/// `updateLecturer`: a new avatar replaces the old one; the page stays.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut lecturer: Lecturer,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    if !LecturerPolicy::update(&user, &lecturer).await? {
        return Err(laravel::abort(403));
    }
    let upload: AvatarUpload = request.validate().await?;
    let input = input(&request);
    let fields = requests::validate(&input, Rules::Form(Some(lecturer.id)), upload.avatar.as_ref()).await?;

    lecturers::save(&mut lecturer, &fields, &user).await?;
    if let Some(avatar) = &upload.avatar {
        let owner = MorphType::of::<Lecturer>();
        crate::media::clear(owner, lecturer.id, "avatar").await?;
        crate::media::add(owner, lecturer.id, "avatar", &lecturer.name, avatar).await?;
    }

    Ok(Redirect::to(edit_url(&country, lecturer.id)).with("status", trans("Dozent erfolgreich aktualisiert!").await?))
}

fn edit_url(country: &str, id: i64) -> String {
    url::to(&format!("{country}/lecturer-edit/{id}"))
}

async fn render(
    request: &Request,
    page: SeoPage,
    lecturer: Option<FormLecturer>,
    form: FormValues,
    submit: String,
) -> laravel::Result<Page> {
    let visit = Visit::of(request).await?;

    Ok(inertia::render(
        "Lecturers/Form",
        props! {
            seo => Seo::new(&visit, page).await?,
            lecturer => lecturer,
            form => form,
            urls => serde_json::json!({ "submit": submit }),
        },
    ))
}
