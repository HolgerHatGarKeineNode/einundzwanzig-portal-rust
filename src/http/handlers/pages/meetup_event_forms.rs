//! `meetups.create-edit-events`: the organiser's form for one date of a meetup, or a whole series
//! of them. Only who may edit the meetup reaches it, as the PHP component's `authorizeManage`.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::{DateTime, Time};
use laravel::time::tz::TimeZone;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::changes::Action;
use crate::http::handlers::meetup_events::{recalculate_meetup, set_fields};
use crate::http::pages::existing_country;
use crate::http::pages::{Seo, Visit, seo};
use crate::http::requests::END_OF_CALENDAR;
use crate::http::requests::meetup_event::{EventFields, decimal};
use crate::http::url;
use crate::localization::{trans, trans_choice};
use crate::models::{Meetup, MeetupEvent, MeetupPolicy, RecurrenceType, Tag, User, recurrence};
use crate::php::validate::{Rule, Validator};

/// `config('einundzwanzig.tags_required_countries')`.
const TAGS_REQUIRED_COUNTRIES: &[&str] = &["cz"];

/// `getRecurrenceTypesProperty`: the series the form offers.
const RECURRENCE_TYPES: &[&str] = &["weekly", "monthly"];

#[derive(Serialize)]
struct FormMeetup {
    id: i64,
    name: String,
}

#[derive(Serialize)]
struct FormEvent {
    id: i64,
    cancelled: bool,
    in_series: bool,
}

/// The form's fields, named as the PHP component's public properties.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormValues {
    start_date: String,
    start_time: String,
    end_time: Option<String>,
    title: Option<String>,
    location: Option<String>,
    description: Option<String>,
    links: Vec<Value>,
    tag_ids: Vec<i64>,
    osm_place: Value,
    series_mode: bool,
    end_date: Option<String>,
    recurrence_type: Option<RecurrenceType>,
    recurrence_day_of_week: Option<String>,
    recurrence_day_position: Option<String>,
}

#[derive(Serialize)]
struct Choice {
    value: String,
    label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TagPicker {
    pub(crate) create_url: String,
    pub(crate) can_create_directly: bool,
}

#[derive(Serialize)]
struct PreviewDate {
    formatted: String,
    time: String,
}

#[derive(Serialize)]
struct FormUrls {
    submit: String,
    cancel: String,
    destroy: Option<String>,
    cancellation: Option<String>,
    preview: String,
}

/// The series preview's query, sent by a partial reload while the organiser lays out a series.
#[laravel::query]
#[derive(Default)]
pub struct PreviewQuery {
    #[serde(rename = "startDate")]
    start_date: Option<String>,
    #[serde(rename = "startTime")]
    start_time: Option<String>,
    #[serde(rename = "endDate")]
    end_date: Option<String>,
    #[serde(rename = "recurrenceType")]
    recurrence_type: Option<String>,
    #[serde(rename = "recurrenceDayOfWeek")]
    recurrence_day_of_week: Option<String>,
    #[serde(rename = "recurrenceDayPosition")]
    recurrence_day_position: Option<String>,
}

/// `meetups.events.create`: next Monday at 19:00 in the user's timezone, a weekly series ending
/// six months later if the organiser switches to one.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    Query(preview): Query<PreviewQuery>,
    request: Request,
) -> laravel::Result<Page> {
    let country = authorize(&request, &user, &meetup).await?;
    let zone = timezone(&user);
    let today = laravel::now().with_time_zone(zone.clone()).date();
    let mut monday = today.tomorrow()?;
    while monday.weekday() != laravel::time::Weekday::Monday {
        monday = monday.tomorrow()?;
    }

    let form = FormValues {
        start_date: monday.to_string(),
        start_time: "19:00".to_owned(),
        end_time: None,
        title: None,
        location: None,
        description: None,
        links: vec![json!({ "url": null, "label": null })],
        tag_ids: Vec::new(),
        osm_place: json!({}),
        series_mode: false,
        end_date: Some(recurrence::add_months(monday.at(0, 0, 0, 0), 6).date().to_string()),
        recurrence_type: Some(RecurrenceType::Weekly),
        recurrence_day_of_week: None,
        recurrence_day_position: None,
    };
    let urls = FormUrls {
        submit: url::to(&format!("{country}/meetup/{}/events", meetup.id)),
        cancel: url::to(&format!("{country}/meetup-edit/{}", meetup.id)),
        destroy: None,
        cancellation: None,
        preview: url::to(&format!("{country}/meetup/{}/events/create", meetup.id)),
    };

    render(&request, &user, &meetup, None, form, urls, preview).await
}

/// `meetups.events.edit`: the stored event in the user's timezone.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    meetup_event: MeetupEvent,
    request: Request,
) -> laravel::Result<Page> {
    let country = authorize(&request, &user, &meetup).await?;
    let event = belonging_to(meetup_event, &meetup)?;
    let zone = timezone(&user);
    let start = event.start.to_zoned_datetime(zone.clone());
    let tag_ids = attached_tags(&event, None).await?;
    let mut links: Vec<Value> = event
        .link_list()
        .into_iter()
        .map(|link| json!({ "url": link.url, "label": link.label }))
        .collect();
    if links.is_empty() {
        links.push(json!({ "url": null, "label": null }));
    }

    let form = FormValues {
        start_date: start.date().to_string(),
        start_time: start.time().strftime("%H:%M").to_string(),
        end_time: event
            .end
            .map(|end| end.to_zoned_datetime(zone.clone()).time().strftime("%H:%M").to_string()),
        title: event.title.clone(),
        location: event.location.clone(),
        description: event.description.clone(),
        links,
        tag_ids,
        osm_place: osm_place(&event),
        series_mode: event.recurrence_type.is_some(),
        end_date: event.recurrence_type.map(|_| {
            event
                .recurrence_end_date
                .map(|date| date.to_zoned_datetime(TimeZone::UTC).date().to_string())
                .unwrap_or_default()
        }),
        recurrence_type: event.recurrence_type,
        recurrence_day_of_week: event.recurrence_day_of_week.clone(),
        recurrence_day_position: event.recurrence_day_position.clone(),
    };
    let base = format!("{country}/meetup/{}/events/{}", meetup.id, event.id);
    let urls = FormUrls {
        submit: url::to(&base),
        cancel: url::to(&format!("{country}/meetup-edit/{}", meetup.id)),
        destroy: Some(url::to(&base)),
        cancellation: Some(url::to(&format!("{base}/cancellation"))),
        preview: url::to(&format!("{base}/edit")),
    };

    render(
        &request,
        &user,
        &meetup,
        Some(&event),
        form,
        urls,
        PreviewQuery::default(),
    )
    .await
}

/// `save()` for a new event: one date, or every date of the series.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = authorize(&request, &user, &meetup).await?;
    let input = crate::http::requests::input(&request);
    let series = truthy(input.get("seriesMode"));
    let saved = validate(&input, &meetup, series).await?;
    let tag_ids = allowed_tags(&input).await?;

    let status = if series {
        let count = create_series(&saved, &meetup, &user, &tag_ids).await?;
        trans_choice(
            ":count Event erfolgreich erstellt!|:count Events erfolgreich erstellt!",
            count,
        )
        .await?
    } else {
        let fields = saved.at(&timezone(&user), saved.local_start, Some(meetup.id))?;
        let event = set_fields!(MeetupEvent::create(), &fields)
            .created_by(Some(user.id))
            .attendees(Some(json!([])))
            .might_attendees(Some(json!([])))
            .await?;
        crate::changes::meetup_event(&event, Action::Created, Some(user.id), None).await?;
        after_save(&event, &user, &tag_ids).await?;
        trans("Event erfolgreich erstellt!").await?
    };

    Ok(Redirect::to(landing_page(&country, &meetup)).with("status", status))
}

/// `save()` for an existing event: only this one date, never the rest of its series.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    meetup_event: MeetupEvent,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = authorize(&request, &user, &meetup).await?;
    let mut event = belonging_to(meetup_event, &meetup)?;
    let input = crate::http::requests::input(&request);
    let saved = validate(&input, &meetup, false).await?;
    let tag_ids = allowed_tags(&input).await?;

    let fields = saved.at(&timezone(&user), saved.local_start, None)?;
    let before = event.updated_at;
    set_fields!(event.update(), &fields).await?;
    if event.updated_at != before {
        crate::changes::meetup_event(&event, Action::Updated, Some(user.id), None).await?;
    }
    after_save(&event, &user, &tag_ids).await?;

    Ok(Redirect::to(landing_page(&country, &meetup)).with("status", trans("Event erfolgreich aktualisiert!").await?))
}

/// `delete()`: the event and its tags go; calendar subscribers are not told (see `cancel`).
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    meetup_event: MeetupEvent,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = authorize(&request, &user, &meetup).await?;
    let event = belonging_to(meetup_event, &meetup)?;

    // `HasTags` unlinks every tag of a deleted model.
    let tags: Vec<i64> = attached_tags(&event, None).await?;
    if !tags.is_empty() {
        event.tags().detach(tags).await?;
    }
    let meetup_id = event.meetup_id;
    event.clone().delete().await?;
    crate::changes::meetup_event(&event, Action::Deleted, Some(user.id), None).await?;
    recalculate_meetup(meetup_id, Some(user.id)).await?;

    Ok(Redirect::to(landing_page(&country, &meetup)).with("status", trans("Event erfolgreich gelöscht!").await?))
}

/// What `save()` writes, validated: the columns every occurrence shares, and the wall-clock
/// start and end time each occurrence's own `start` and `end` come from.
struct Saved {
    fields: EventFields,
    local_start: DateTime,
    end_time: Option<Time>,
    series: Option<Series>,
}

struct Series {
    until: DateTime,
    kind: RecurrenceType,
    day_of_week: Option<String>,
    day_position: Option<String>,
}

impl Saved {
    /// The shared columns with the `start` and `end` of the occurrence at `local_start`.
    fn at(&self, zone: &TimeZone, local_start: DateTime, meetup_id: Option<i64>) -> laravel::Result<EventFields> {
        Ok(EventFields {
            meetup_id,
            start: Some(local_start.to_zoned_datetime(zone.clone())?.timestamp()),
            end: Some(resolve_end(local_start, self.end_time, zone)?),
            ..self.fields.clone()
        })
    }
}

/// `authorizeManage`: a signed-in user who may edit the meetup. Returns the country segment of
/// the `{country:code}` binding, which answers an unknown code with `404`.
pub(super) async fn authorize(request: &Request, user: &User, meetup: &Meetup) -> laravel::Result<String> {
    let country = existing_country(request).await?;
    if !MeetupPolicy::update(user, meetup).await? {
        return Err(laravel::abort(403));
    }

    Ok(country)
}

/// The PHP routes bound `{event}` without scoping it to `{meetup}`, so a leader of one meetup
/// could edit any event through it. Here an event of another meetup is not found.
pub(super) fn belonging_to(event: MeetupEvent, meetup: &Meetup) -> laravel::Result<MeetupEvent> {
    if event.meetup_id == meetup.id {
        Ok(event)
    } else {
        Err(crate::http::model_not_found("MeetupEvent", event.id.to_string()))
    }
}

pub(super) fn timezone(user: &User) -> TimeZone {
    TimeZone::get(&user.timezone)
        .or_else(|_| TimeZone::get("Europe/Berlin"))
        .unwrap_or(TimeZone::UTC)
}

fn landing_page(country: &str, meetup: &Meetup) -> String {
    url::to(&format!("{country}/meetup/{}", meetup.slug))
}

async fn render(
    request: &Request,
    user: &User,
    meetup: &Meetup,
    event: Option<&MeetupEvent>,
    form: FormValues,
    urls: FormUrls,
    preview: PreviewQuery,
) -> laravel::Result<Page> {
    let visit = Visit::of(request).await?;
    let needs_osm_hint = event.is_some() && form.osm_place.get("osm_id").is_none_or(Value::is_null);

    Ok(inertia::render(
        "Meetups/EventForm",
        props! {
            seo => Seo::new(&visit, seo::MEETUPS_CREATE_EDIT_EVENTS).await?,
            meetup => FormMeetup { id: meetup.id, name: meetup.name.clone() },
            event => event.map(|event| FormEvent {
                id: event.id,
                cancelled: event.cancelled_at.is_some(),
                in_series: event.recurrence_group.is_some(),
            }),
            form => form,
            timezone => user.timezone.clone(),
            tags => crate::tags::options("meetup_event").await?,
            tagPicker => TagPicker {
                create_url: url::to("tags"),
                can_create_directly: crate::tags::can_create_directly(user),
            },
            osmCountry => osm_country(meetup).await?,
            tagsRequired => tags_required(meetup).await?,
            needsOsmHint => needs_osm_hint,
            maxLinks => MeetupEvent::MAX_LINKS,
            recurrenceTypes => choices(&[("weekly", "Wöchentlich"), ("monthly", "Monatlich")]).await?,
            daysOfWeek => choices(&[
                ("monday", "Montag"),
                ("tuesday", "Dienstag"),
                ("wednesday", "Mittwoch"),
                ("thursday", "Donnerstag"),
                ("friday", "Freitag"),
                ("saturday", "Samstag"),
                ("sunday", "Sonntag"),
            ])
            .await?,
            dayPositions => choices(&[
                ("first", "Erster"),
                ("second", "Zweiter"),
                ("third", "Dritter"),
                ("fourth", "Vierter"),
                ("last", "Letzter"),
            ])
            .await?,
            previewDates => inertia::optional(async move || preview_dates(&preview)),
            urls => urls,
        },
    ))
}

async fn choices(pairs: &[(&str, &str)]) -> laravel::Result<Vec<Choice>> {
    let mut out = Vec::with_capacity(pairs.len());
    for (value, label) in pairs {
        out.push(Choice {
            value: (*value).to_owned(),
            label: trans(label).await?,
        });
    }
    Ok(out)
}

/// `getTagsRequiredProperty`: read from the meetup's own country, not from the route.
async fn tags_required(meetup: &Meetup) -> laravel::Result<bool> {
    Ok(osm_country(meetup)
        .await?
        .is_some_and(|code| TAGS_REQUIRED_COUNTRIES.contains(&code.to_lowercase().as_str())))
}

/// `getOsmCountryProperty`: the meetup city's country code, which narrows the place search.
async fn osm_country(meetup: &Meetup) -> laravel::Result<Option<String>> {
    let Some(city) = meetup.city().first().await? else {
        return Ok(None);
    };

    Ok(city.country().first().await?.map(|country| country.code))
}

/// `getPreviewDatesProperty`: the dates `save()` would create, or none while the series is
/// incomplete.
fn preview_dates(query: &PreviewQuery) -> Vec<PreviewDate> {
    let (Some(start), Some(until), Some(kind)) = (
        local_start(query.start_date.as_deref(), query.start_time.as_deref()),
        query.end_date.as_deref().and_then(end_of_day),
        query.recurrence_type.as_deref().and_then(recurrence_type),
    ) else {
        return Vec::new();
    };

    recurrence::expand(
        start,
        until,
        kind,
        query.recurrence_day_of_week.as_deref(),
        query.recurrence_day_position.as_deref(),
        None,
    )
    .into_iter()
    .map(|date| PreviewDate {
        formatted: date.date().to_string(),
        time: date.time().strftime("%H:%M").to_string(),
    })
    .collect()
}

/// `Carbon::createFromFormat('Y-m-d H:i', ...)`, of a date the `date` rule accepts. The preview
/// reads it unvalidated from the query, so an impossible time is no date rather than a panic.
fn local_start(date: Option<&str>, time: Option<&str>) -> Option<DateTime> {
    let date = crate::php::date::parse(date?)?.date();
    let (hour, minute) = time?.split_once(':')?;
    let time = Time::new(hour.parse().ok()?, minute.get(..2)?.parse().ok()?, 0, 0).ok()?;
    Some(date.to_datetime(time))
}

/// `Carbon::createFromFormat('Y-m-d', ...)->endOfDay()`.
fn end_of_day(date: &str) -> Option<DateTime> {
    Some(crate::php::date::parse(date)?.date().at(23, 59, 59, 999_999_000))
}

fn recurrence_type(value: &str) -> Option<RecurrenceType> {
    serde_json::from_value(Value::String(value.to_owned())).ok()
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => !matches!(text.as_str(), "" | "0" | "false"),
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
        _ => false,
    }
}

/// `save()`'s rules, in the component's order, with its two custom messages.
async fn validate(input: &Map<String, Value>, meetup: &Meetup, series: bool) -> laravel::Result<Saved> {
    let where_message = trans("Gib entweder einen Ort als Text ein oder wähle einen Ort auf der Karte.").await?;
    let tag_message = trans("Bitte wähle mindestens einen Tag.").await?;
    let mut validator = Validator::new(input)
        .message("location.required_without", where_message)
        .message("tagIds.required", tag_message.clone())
        .message("tagIds.min", tag_message);

    validator
        .check(
            "startDate",
            &[Rule::Required, Rule::Date, Rule::Before(END_OF_CALENDAR)],
        )
        .await?;
    validator
        .check("startTime", &[Rule::Required, Rule::DateFormat("H:i")])
        .await?;
    validator
        .check(
            "location",
            &[
                Rule::Nullable,
                Rule::String,
                Rule::Max(255),
                Rule::RequiredWithout("osmPlace.osm_id"),
            ],
        )
        .await?;
    validator.check("description", &[Rule::Required, Rule::String]).await?;
    validator
        .check("links", &[Rule::Array, Rule::Max(MeetupEvent::MAX_LINKS)])
        .await?;
    let rows = match validator.get("links") {
        Some(Value::Array(rows)) => rows.len(),
        _ => 0,
    };
    for index in 0..rows {
        validator
            .check(
                &format!("links.{index}.url"),
                &[Rule::Nullable, Rule::Url, Rule::Max(2048)],
            )
            .await?;
    }
    for index in 0..rows {
        validator
            .check(
                &format!("links.{index}.label"),
                &[Rule::Nullable, Rule::String, Rule::Max(100)],
            )
            .await?;
    }
    validator
        .check("title", &[Rule::Nullable, Rule::String, Rule::Max(255)])
        .await?;
    validator
        .check("endTime", &[Rule::Nullable, Rule::DateFormat("H:i")])
        .await?;
    if series {
        validator
            .check(
                "endDate",
                &[
                    Rule::Required,
                    Rule::Date,
                    Rule::After("startDate"),
                    Rule::Before(END_OF_CALENDAR),
                ],
            )
            .await?;
        validator
            .check("recurrenceType", &[Rule::Required, Rule::In(RECURRENCE_TYPES)])
            .await?;
    }
    if tags_required(meetup).await? {
        validator
            .check("tagIds", &[Rule::Required, Rule::Array, Rule::Min(1)])
            .await?;
    }
    validator.finish()?;

    let text = |key: &str| input.get(key).and_then(Value::as_str).map(str::to_owned);
    let local_start =
        local_start(text("startDate").as_deref(), text("startTime").as_deref()).ok_or_else(|| laravel::abort(500))?;
    // `osmFields()`: all six columns, null when no place was picked, so clearing one clears them.
    let place = match input.get("osmPlace") {
        Some(Value::Object(place)) => place.clone(),
        _ => Map::new(),
    };
    let osm = |key: &str| place.get(key).filter(|value| !value.is_null());
    let osm_text = |key: &str| osm(key).and_then(Value::as_str).map(str::to_owned);
    let fields = EventFields {
        title: Some(text("title")),
        location: Some(text("location")),
        description: Some(text("description")),
        links: Some(Some(input.get("links").cloned().unwrap_or_else(|| json!([])))),
        osm_type: Some(osm_text("osm_type")),
        osm_id: Some(crate::php::validate::integer(osm("osm_id"))),
        osm_name: Some(osm_text("osm_name")),
        osm_address: Some(osm_text("osm_address")),
        osm_lat: Some(osm("osm_lat").and_then(decimal)),
        osm_lon: Some(osm("osm_lon").and_then(decimal)),
        ..EventFields::default()
    };
    let series = series
        .then(|| {
            Some(Series {
                until: end_of_day(&text("endDate")?)?,
                kind: recurrence_type(&text("recurrenceType")?)?,
                day_of_week: text("recurrenceDayOfWeek"),
                day_position: text("recurrenceDayPosition"),
            })
        })
        .flatten();

    Ok(Saved {
        fields,
        local_start,
        end_time: text("endTime").and_then(|time| local_start_time(&time)),
        series,
    })
}

fn local_start_time(time: &str) -> Option<Time> {
    let (hour, minute) = time.split_once(':')?;
    Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

fn osm_place(event: &MeetupEvent) -> Value {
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

/// `allowedTags`: with `tags.require_approval` off, as the PHP config sets it, every
/// `meetup_event` tag among the picked ids.
pub(crate) async fn allowed_tags(input: &Map<String, Value>) -> laravel::Result<Vec<i64>> {
    let picked: Vec<i64> = match input.get("tagIds") {
        Some(Value::Array(ids)) => ids
            .iter()
            .filter_map(|id| crate::php::validate::integer(Some(id)))
            .collect(),
        _ => Vec::new(),
    };
    if picked.is_empty() {
        return Ok(Vec::new());
    }

    Ok(Tag::query()
        .filter(Tag::kind.eq("meetup_event") & Tag::id.is_in(picked))
        .get()
        .await?
        .iter()
        .map(|tag| tag.id)
        .collect())
}

/// `syncTagsWithType($tags, 'meetup_event')`, then the observer's `saved` recalculation.
async fn after_save(event: &MeetupEvent, user: &User, tag_ids: &[i64]) -> laravel::Result<()> {
    sync_tags(event, tag_ids).await?;
    recalculate_meetup(event.meetup_id, Some(user.id)).await
}

/// The ids of the tags on `event`, of one type or of all.
async fn attached_tags(event: &MeetupEvent, kind: Option<&str>) -> laravel::Result<Vec<i64>> {
    let mut query = event.tags().query();
    if let Some(kind) = kind {
        query = query.filter(Tag::kind.eq(kind));
    }

    Ok(query.get().await?.iter().map(|tag| tag.id).collect())
}

pub(crate) async fn sync_tags(event: &MeetupEvent, tag_ids: &[i64]) -> laravel::Result<()> {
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

/// `createEventSeries`: the dates expanded on the user's wall clock, so a series stays at 19:00
/// local time across a daylight saving change.
async fn create_series(saved: &Saved, meetup: &Meetup, user: &User, tag_ids: &[i64]) -> laravel::Result<usize> {
    let Some(series) = &saved.series else {
        return Ok(0);
    };
    let zone = timezone(user);
    let dates = recurrence::expand(
        saved.local_start,
        series.until,
        series.kind,
        series.day_of_week.as_deref(),
        series.day_position.as_deref(),
        None,
    );
    let until = series.until.to_zoned_datetime(zone.clone())?.timestamp();
    let group = laravel::str::uuid();

    for date in &dates {
        let fields = EventFields {
            recurrence_type: Some(Some(series.kind)),
            recurrence_day_of_week: Some(series.day_of_week.clone()),
            recurrence_day_position: Some(series.day_position.clone()),
            recurrence_interval: Some(Some(1)),
            recurrence_end_date: Some(Some(until)),
            ..saved.at(&zone, *date, Some(meetup.id))?
        };
        let event = set_fields!(MeetupEvent::create(), &fields)
            .created_by(Some(user.id))
            .attendees(Some(json!([])))
            .might_attendees(Some(json!([])))
            .recurrence_group(Some(group))
            .await?;
        crate::changes::meetup_event(&event, Action::Created, Some(user.id), None).await?;
        sync_tags(&event, tag_ids).await?;
    }
    recalculate_meetup(meetup.id, Some(user.id)).await?;

    Ok(dates.len())
}

/// `resolveEnd`: the end time on the start's own day, or the next day when it is not after the
/// start, because the event runs past midnight.
fn resolve_end(local_start: DateTime, end_time: Option<Time>, zone: &TimeZone) -> laravel::Result<Option<Timestamp>> {
    let Some(time) = end_time else {
        return Ok(None);
    };
    let mut end = local_start.date().to_datetime(time);
    if end <= local_start {
        end = end.date().tomorrow()?.to_datetime(time);
    }

    Ok(Some(end.to_zoned_datetime(zone.clone())?.timestamp()))
}
