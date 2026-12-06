//! `courses.create-edit-events`: the lecturer's form for one date of a course. Only the course's
//! owner creates one, only the date's owner edits it, as the PHP component's `authorizeManage`.

use laravel::inertia::{self, Page, props};
use laravel::model::ModelNotFound;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::DateTime;
use laravel::time::tz::TimeZone;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::changes::Action;
use crate::http::handlers::course_events;
use crate::http::handlers::pages::meetup_event_forms::{TagPicker, allowed_tags, timezone};
use crate::http::pages::existing_country;
use crate::http::pages::{Seo, Visit, seo};
use crate::http::requests::course_event::CourseEventFields;
use crate::http::requests::meetup_event::decimal;
use crate::http::requests::{END_OF_CALENDAR, input};
use crate::http::url;
use crate::localization::trans;
use crate::models::{City, Country, Course, CourseEvent, CourseEventPolicy, Tag, User};
use crate::php::validate::{self, Rule, Validator};

/// `config('einundzwanzig.tags_required_countries')`.
const TAGS_REQUIRED_COUNTRIES: &[&str] = &["cz"];

#[derive(Serialize)]
struct FormCourse {
    id: i64,
    name: String,
}

/// The form's fields, named as the PHP component's public properties.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormValues {
    from_date: String,
    from_time: String,
    to_date: String,
    to_time: String,
    /// A string, as the select carries it; snake case like the PHP property the save validates.
    #[serde(rename = "city_id")]
    city_id: Option<String>,
    location: Option<String>,
    link: Option<String>,
    tag_ids: Vec<i64>,
    osm_place: Value,
}

#[derive(Serialize)]
struct CountryOption {
    id: i64,
    name: String,
    code: String,
}

#[derive(Serialize)]
struct CityOption {
    id: i64,
    label: String,
    /// The country code the map search narrows to.
    country: String,
}

#[derive(Serialize)]
struct FormUrls {
    submit: String,
    cancel: String,
    destroy: Option<String>,
    cities: String,
}

/// `courses.events.create`: next Monday from 09:00 to 12:00 in the user's timezone.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    course: Course,
    request: Request,
) -> laravel::Result<Page> {
    let country = authorize(&request, &user, &course, None).await?;
    let zone = timezone(&user);
    let today = laravel::now().with_time_zone(zone).date();
    let mut monday = today.tomorrow()?;
    while monday.weekday() != laravel::time::Weekday::Monday {
        monday = monday.tomorrow()?;
    }

    let form = FormValues {
        from_date: monday.to_string(),
        from_time: "09:00".to_owned(),
        to_date: monday.to_string(),
        to_time: "12:00".to_owned(),
        city_id: None,
        location: None,
        link: None,
        tag_ids: Vec::new(),
        osm_place: json!({}),
    };
    let urls = urls(&country, &course, None);

    render(&request, &user, &course, None, form, urls).await
}

/// `courses.events.edit`: the stored date in the user's timezone.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_event: CourseEvent,
    request: Request,
) -> laravel::Result<Page> {
    let event = belonging_to(course_event, &course)?;
    let country = authorize(&request, &user, &course, Some(&event)).await?;
    let zone = timezone(&user);
    let from = event.from.to_zoned_datetime(zone.clone());
    let to = event.to.to_zoned_datetime(zone);

    let form = FormValues {
        from_date: from.date().to_string(),
        from_time: from.time().strftime("%H:%M").to_string(),
        to_date: to.date().to_string(),
        to_time: to.time().strftime("%H:%M").to_string(),
        city_id: event.city_id.map(|id| id.to_string()),
        location: event.location.clone(),
        link: Some(event.link.clone()),
        tag_ids: attached_tags(&event, None).await?,
        osm_place: osm_place(&event),
    };
    let urls = urls(&country, &course, Some(&event));

    render(&request, &user, &course, Some(&event), form, urls).await
}

/// `save()` for a new date.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = authorize(&request, &user, &course, None).await?;
    let input = input(&request);
    let fields = validate(&input, &user, &course).await?;
    let tag_ids = allowed_tags(&input).await?;

    let event = course_events::create(&fields, &user).await?;
    sync_tags(&event, &tag_ids).await?;

    Ok(Redirect::to(landing_page(&country, &course)).with("status", trans("Event erfolgreich erstellt!").await?))
}

/// `save()` for an existing date.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_event: CourseEvent,
    request: Request,
) -> laravel::Result<Redirect> {
    let mut event = belonging_to(course_event, &course)?;
    let country = authorize(&request, &user, &course, Some(&event)).await?;
    let input = input(&request);
    let fields = validate(&input, &user, &course).await?;
    let tag_ids = allowed_tags(&input).await?;

    course_events::save(
        &mut event,
        &CourseEventFields {
            course_id: None,
            ..fields
        },
        &user,
    )
    .await?;
    sync_tags(&event, &tag_ids).await?;

    Ok(Redirect::to(landing_page(&country, &course)).with("status", trans("Event erfolgreich aktualisiert!").await?))
}

/// `delete()`: the date and its tags go.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_event: CourseEvent,
    request: Request,
) -> laravel::Result<Redirect> {
    let event = belonging_to(course_event, &course)?;
    let country = authorize(&request, &user, &course, Some(&event)).await?;

    // `HasTags` unlinks every tag of a deleted model.
    let tags = attached_tags(&event, None).await?;
    if !tags.is_empty() {
        event.tags().detach(tags).await?;
    }
    event.clone().delete().await?;
    crate::changes::course_event(&event, Action::Deleted, Some(user.id)).await?;

    Ok(Redirect::to(landing_page(&country, &course)).with("status", trans("Event erfolgreich gelöscht!").await?))
}

/// `authorizeManage`: who may edit the date, or for a new one, who owns the course. Returns the
/// country segment of the `{country:code}` binding, which answers an unknown code with `404`.
async fn authorize(
    request: &Request,
    user: &User,
    course: &Course,
    event: Option<&CourseEvent>,
) -> laravel::Result<String> {
    let country = existing_country(request).await?;
    let allowed = match event {
        Some(event) => CourseEventPolicy::update(user, event).await?,
        None => CourseEventPolicy::create_for_course(user, course).await?,
    };
    if !allowed {
        return Err(laravel::abort(403));
    }

    Ok(country)
}

/// The PHP routes bound `{event}` without scoping it to `{course}`. Here a date of another course
/// is not found.
fn belonging_to(event: CourseEvent, course: &Course) -> laravel::Result<CourseEvent> {
    if event.course_id == course.id {
        Ok(event)
    } else {
        Err(ModelNotFound {
            model: "CourseEvent",
            key: Some(event.id.to_string()),
        }
        .into())
    }
}

fn landing_page(country: &str, course: &Course) -> String {
    url::to(&format!("{country}/course/{}", course.id))
}

fn urls(country: &str, course: &Course, event: Option<&CourseEvent>) -> FormUrls {
    let events = format!("{country}/course/{}/events", course.id);
    FormUrls {
        submit: url::to(&match event {
            Some(event) => format!("{events}/{}", event.id),
            None => events.clone(),
        }),
        cancel: landing_page(country, course),
        destroy: event.map(|event| url::to(&format!("{events}/{}", event.id))),
        cities: url::to(&format!("{country}/course-cities")),
    }
}

async fn render(
    request: &Request,
    user: &User,
    course: &Course,
    event: Option<&CourseEvent>,
    form: FormValues,
    urls: FormUrls,
) -> laravel::Result<Page> {
    let visit = Visit::of(request).await?;
    let cities: Vec<CityOption> = City::query()
        .with(City::country)
        .order_by(City::name)
        .get()
        .await?
        .into_iter()
        .map(|city| CityOption {
            id: city.id,
            label: format!("{} ({})", city.name, city.country.name),
            country: city.country.code.clone(),
        })
        .collect();
    let countries: Vec<CountryOption> = Country::query()
        .order_by(Country::name)
        .get()
        .await?
        .into_iter()
        .map(|country| CountryOption {
            id: country.id,
            name: country.name,
            code: country.code,
        })
        .collect();
    let needs_osm_hint = event.is_some() && form.osm_place.get("osm_id").is_none_or(Value::is_null);
    let created_city = request
        .session()
        .ok()
        .and_then(|session| session.get::<i64>("created_city_id"));

    Ok(inertia::render(
        "Courses/EventForm",
        props! {
            seo => Seo::new(&visit, seo::COURSES_EDIT_EVENTS).await?,
            course => FormCourse { id: course.id, name: course.name.clone() },
            event => event.map(|event| json!({ "id": event.id })),
            form => form,
            timezone => user.timezone.clone(),
            cities => cities,
            countries => countries,
            createdCityId => created_city,
            tags => crate::tags::options("meetup_event").await?,
            tagPicker => TagPicker {
                create_url: url::to("tags"),
                can_create_directly: crate::tags::can_create_directly(user),
            },
            tagsRequiredCountries => TAGS_REQUIRED_COUNTRIES,
            needsOsmHint => needs_osm_hint,
            urls => urls,
        },
    ))
}

/// `save()`'s rules, in the component's order, with its custom messages; then the end must lie
/// after the start on the user's clock.
async fn validate(input: &Map<String, Value>, user: &User, course: &Course) -> laravel::Result<CourseEventFields> {
    use Rule::*;

    let where_message = trans("Gib entweder einen Ort als Text ein oder wähle einen Ort auf der Karte.").await?;
    let tag_message = trans("Bitte wähle mindestens einen Tag.").await?;
    let mut validator = Validator::new(input)
        .message("location.required_without", where_message)
        .message("tagIds.required", tag_message.clone())
        .message("tagIds.min", tag_message);

    validator
        .check("fromDate", &[Required, Date, Before(END_OF_CALENDAR)])
        .await?;
    validator.check("fromTime", &[Required, DateFormat("H:i")]).await?;
    validator
        .check(
            "toDate",
            &[Required, Date, AfterOrEqual("fromDate"), Before(END_OF_CALENDAR)],
        )
        .await?;
    validator.check("toTime", &[Required, DateFormat("H:i")]).await?;
    let city = match validate::integer(input.get("city_id")) {
        Some(id) => {
            City::query()
                .with(City::country)
                .filter(City::id.eq(id))
                .first()
                .await?
        }
        None => None,
    };
    if validator.check("city_id", &[Required]).await? && city.is_none() {
        let attribute = validate::attribute_name("city_id").await?;
        validator.add(
            "city_id",
            crate::localization::trans_with("validation.exists", &[("attribute", &attribute)]).await?,
        );
    }
    validator
        .check(
            "location",
            &[Nullable, String, Max(255), RequiredWithout("osmPlace.osm_id")],
        )
        .await?;
    validator.check("link", &[Required, Url, Max(2048)]).await?;
    let tags_required = city
        .as_ref()
        .is_some_and(|city| TAGS_REQUIRED_COUNTRIES.contains(&city.country.code.to_lowercase().as_str()));
    if tags_required {
        validator.check("tagIds", &[Required, Array, Min(1)]).await?;
    }
    validator.finish()?;

    let text = |key: &str| input.get(key).and_then(Value::as_str).map(str::to_owned);
    let zone = timezone(user);
    let from = local(text("fromDate"), text("fromTime"), &zone);
    let to = local(text("toDate"), text("toTime"), &zone);
    let (Some(from), Some(to)) = (from, to) else {
        return Err(laravel::abort(500));
    };
    if to <= from {
        let mut order = Validator::new(input);
        order.add("toTime", trans("Die Endzeit muss nach der Startzeit liegen.").await?);
        order.finish()?;
    }

    // `osmFields()`: all six columns, null when no place was picked, so clearing one clears them.
    let place = match input.get("osmPlace") {
        Some(Value::Object(place)) => place.clone(),
        _ => Map::new(),
    };
    let osm = |key: &str| place.get(key).filter(|value| !value.is_null());
    let osm_text = |key: &str| osm(key).and_then(Value::as_str).map(str::to_owned);

    Ok(CourseEventFields {
        course_id: Some(course.id),
        city_id: city.map(|city| city.id),
        // `normalizedLocation()`: blank is null.
        location: Some(text("location").filter(|location| !location.trim().is_empty())),
        osm_type: Some(osm_text("osm_type")),
        osm_id: Some(validate::integer(osm("osm_id"))),
        osm_name: Some(osm_text("osm_name")),
        osm_address: Some(osm_text("osm_address")),
        osm_lat: Some(osm("osm_lat").and_then(decimal)),
        osm_lon: Some(osm("osm_lon").and_then(decimal)),
        from: Some(from),
        to: Some(to),
        link: text("link"),
    })
}

/// `Carbon::createFromFormat('Y-m-d H:i', ..., $timezone)` in UTC, of a date the `date` rule
/// accepted. A time the clock skips moves forward, as Carbon moves it.
fn local(date: Option<String>, time: Option<String>, zone: &TimeZone) -> Option<Timestamp> {
    let date = crate::php::date::parse(&date?)?.date();
    let wall: DateTime = format!("{date}T{}", time?).parse().ok()?;
    Some(wall.to_zoned_datetime(zone.clone()).ok()?.timestamp())
}

fn osm_place(event: &CourseEvent) -> Value {
    if event.osm_id.is_none() {
        return json!({});
    }
    json!({
        "osm_type": event.osm_type,
        "osm_id": event.osm_id,
        "osm_name": event.osm_name,
        "osm_address": event.osm_address,
        "osm_lat": event.osm_lat.as_ref().map(ToString::to_string),
        "osm_lon": event.osm_lon.as_ref().map(ToString::to_string),
    })
}

/// The ids of the tags on `event`, of one type or of all.
async fn attached_tags(event: &CourseEvent, kind: Option<&str>) -> laravel::Result<Vec<i64>> {
    let mut query = event.tags().query();
    if let Some(kind) = kind {
        query = query.filter(Tag::kind.eq(kind));
    }

    Ok(query.get().await?.iter().map(|tag| tag.id).collect())
}

/// `syncTagsWithType($tags, 'meetup_event')`.
async fn sync_tags(event: &CourseEvent, tag_ids: &[i64]) -> laravel::Result<()> {
    let current = attached_tags(event, Some("meetup_event")).await?;
    let gone: Vec<i64> = current.iter().copied().filter(|id| !tag_ids.contains(id)).collect();
    let new: Vec<i64> = tag_ids.iter().copied().filter(|id| !current.contains(id)).collect();
    if !gone.is_empty() {
        event.tags().detach(gone).await?;
    }
    if !new.is_empty() {
        event.tags().attach(new).await?;
    }
    Ok(())
}
