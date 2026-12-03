//! `courses.create` and `courses.edit`: a course with its lecturer and logo.

use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::MorphType;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::courses;
use crate::http::pages::existing_country;
use crate::http::pages::seo::{self, SeoPage};
use crate::http::pages::{LocalMoment, Seo, Visit};
use crate::http::requests::course::{self as requests, Rules};
use crate::http::requests::input;
use crate::http::url;
use crate::localization::trans;
use crate::models::{Course, CoursePolicy, Lecturer, User};

/// The optional logo of a form save; the other fields are read as the request's input.
#[laravel::input]
#[validate(authenticated)]
pub struct LogoUpload {
    pub logo: Option<UploadedFile>,
}

/// The form's fields, named as the PHP components' public properties.
#[derive(Serialize)]
struct FormValues {
    name: String,
    /// A string, as the select carries it.
    lecturer_id: Option<String>,
    description: Option<String>,
}

/// What the edit page shows of the course besides its fields.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormCourse {
    id: i64,
    name: String,
    logo: Option<String>,
    creator_name: Option<String>,
    created_at: Option<LocalMoment>,
    updated_at: Option<LocalMoment>,
}

/// A lecturer the select offers.
#[derive(Serialize)]
struct LecturerOption {
    id: i64,
    name: String,
}

/// `courses.create`: an empty form.
pub async fn create(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    if !CoursePolicy::create(&user) {
        return Err(laravel::abort(403));
    }
    let form = FormValues {
        name: String::new(),
        lecturer_id: None,
        description: None,
    };

    render(
        &request,
        seo::COURSES_CREATE,
        None,
        form,
        url::to(&format!("{country}/courses")),
    )
    .await
}

/// `createCourse`: the course, then its logo, then on to the edit page.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    if !CoursePolicy::create(&user) {
        return Err(laravel::abort(403));
    }
    let upload: LogoUpload = request.validate().await?;
    let input = input(&request);
    let fields = requests::validate(&input, Rules::Form, upload.logo.as_ref()).await?;

    let course = courses::create(&fields, &user).await?;
    if let Some(logo) = &upload.logo {
        crate::media::add(MorphType::of::<Course>(), course.id, "logo", &course.name, logo).await?;
    }

    Ok(Redirect::to(edit_url(&country, course.id)).with("status", trans("Kurs erfolgreich erstellt!").await?))
}

/// `courses.edit`: only who may update the course reaches it.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    mut course: Course,
    request: Request,
) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    if !CoursePolicy::update(&user, &course).await? {
        return Err(laravel::abort(403));
    }
    course.load((Course::logo, Course::creator)).await?;

    let form = FormValues {
        name: course.name.clone(),
        lecturer_id: Some(course.lecturer_id.to_string()),
        description: course.description.clone(),
    };
    let shown = FormCourse {
        id: course.id,
        name: course.name.clone(),
        // The edit page showed the original, not a conversion.
        logo: match course.logo.as_ref() {
            Some(logo) => Some(logo.url().await?),
            None => None,
        },
        creator_name: course.creator.as_ref().map(|creator| creator.name.clone()),
        created_at: course.created_at.map(LocalMoment::of),
        updated_at: course.updated_at.map(LocalMoment::of),
    };
    let submit = url::to(&format!("{country}/courses/{}", course.id));

    render(&request, seo::COURSES_EDIT, Some(shown), form, submit).await
}

/// `updateCourse`: a new logo replaces the old one; the page stays.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut course: Course,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    if !CoursePolicy::update(&user, &course).await? {
        return Err(laravel::abort(403));
    }
    let upload: LogoUpload = request.validate().await?;
    let input = input(&request);
    let fields = requests::validate(&input, Rules::Form, upload.logo.as_ref()).await?;

    courses::save(&mut course, &fields, &user).await?;
    if let Some(logo) = &upload.logo {
        let owner = MorphType::of::<Course>();
        crate::media::clear(owner, course.id, "logo").await?;
        crate::media::add(owner, course.id, "logo", &course.name, logo).await?;
    }

    Ok(Redirect::to(edit_url(&country, course.id)).with("status", trans("Kurs erfolgreich aktualisiert!").await?))
}

fn edit_url(country: &str, id: i64) -> String {
    url::to(&format!("{country}/course-edit/{id}"))
}

async fn render(
    request: &Request,
    page: SeoPage,
    course: Option<FormCourse>,
    form: FormValues,
    submit: String,
) -> laravel::Result<Page> {
    let visit = Visit::of(request).await?;
    let lecturers: Vec<LecturerOption> = Lecturer::query()
        .order_by(Lecturer::name)
        .get()
        .await?
        .into_iter()
        .map(|lecturer| LecturerOption {
            id: lecturer.id,
            name: lecturer.name,
        })
        .collect();

    Ok(inertia::render(
        "Courses/Form",
        props! {
            seo => Seo::new(&visit, page).await?,
            course => course,
            form => form,
            lecturers => lecturers,
            urls => serde_json::json!({ "submit": submit }),
        },
    ))
}
