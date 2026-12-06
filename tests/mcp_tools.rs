//! The MCP tools' authorization: what a user who neither created a record nor holds a role is
//! refused, the super-admin tools for everyone else, and the fields no super admin may set.

use app::models::{
    City, Country, Course, CourseEvent, Lecturer, Meetup, MeetupEvent, PersonalAccessToken, Region, Role, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

/// A throwaway key for the encrypted user columns the super-admin tools read.
fn app_with_ciphersweet() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

async fn bearer(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

async fn super_admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    user.roles()
        .attach(&create!(Role::factory() { name: Role::SUPER_ADMIN }).await?)
        .await?;

    Ok(user)
}

/// `tools/call` as `user`: the result's text and its `isError`.
async fn call(app: &Application, user: &User, tool: &str, arguments: Value) -> laravel::Result<(String, bool)> {
    let response = app
        .post("/mcp")
        .token(bearer(user).await?)
        .header("accept", "application/json, text/event-stream")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": tool, "arguments": arguments},
        }))
        .await;
    response.assert_ok();
    let body = response.json();
    let result = &body["result"];

    Ok((
        result["content"][0]["text"].as_str().unwrap_or_default().to_owned(),
        result["isError"].as_bool().unwrap_or(false),
    ))
}

/// The names `tools/list` gives `user`.
async fn listed_tools(app: &Application, user: &User) -> laravel::Result<Vec<String>> {
    let response = app
        .post("/mcp")
        .token(bearer(user).await?)
        .json(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
        .await;
    response.assert_ok();

    Ok(response.json()["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect())
}

fn refused(outcome: &(String, bool), message: &str) {
    assert!(outcome.1, "expected a refusal, got {:?}", outcome.0);
    assert_eq!(outcome.0, message);
}

#[laravel::test]
async fn strangers_cannot_change_a_meetup_or_its_dates(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let meetup = create!(Meetup::factory() { created_by: creator.id, intro: "Original" }).await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup, created_by: creator.id, title: "Original" }).await?;

    refused(
        &call(
            &app,
            &stranger,
            "update-meetup-tool",
            json!({"id": meetup.id, "intro": "Hijacked"}),
        )
        .await?,
        "Nur der Ersteller oder ein Super-Admin darf dieses Meetup ändern.",
    );
    refused(
        &call(
            &app,
            &stranger,
            "create-meetup-event-tool",
            json!({"meetup_id": meetup.id, "start": "2030-05-14 19:00:00"}),
        )
        .await?,
        "Nur Leader oder der Ersteller dürfen Termine für dieses Meetup anlegen.",
    );
    refused(
        &call(
            &app,
            &stranger,
            "update-meetup-event-tool",
            json!({"id": event.id, "title": "Hijacked"}),
        )
        .await?,
        "Nur der Ersteller des Termins, ein Leader des Meetups oder ein Super-Admin darf diesen Meetup-Termin ändern.",
    );

    assert_eq!(
        Meetup::find(meetup.id).await?.unwrap().intro.as_deref(),
        Some("Original")
    );
    assert_eq!(
        MeetupEvent::find(event.id).await?.unwrap().title.as_deref(),
        Some("Original")
    );
    assert_eq!(MeetupEvent::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn joining_a_meetup_makes_a_stranger_a_member_not_its_creator(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let meetup = create!(Meetup::factory() { created_by: creator.id, intro: "Original" }).await?;

    let (_, failed) = call(
        &app,
        &stranger,
        "add-meetup-to-mine-tool",
        json!({"meetup_id": meetup.id}),
    )
    .await?;
    assert!(!failed);
    refused(
        &call(
            &app,
            &stranger,
            "update-meetup-tool",
            json!({"id": meetup.id, "intro": "Hijacked"}),
        )
        .await?,
        "Nur der Ersteller oder ein Super-Admin darf dieses Meetup ändern.",
    );
    assert_eq!(Meetup::find(meetup.id).await?.unwrap().created_by, Some(creator.id));

    Ok(())
}

#[laravel::test]
async fn strangers_may_enrich_a_city_but_not_rename_it(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let city = create!(City::factory() { created_by: creator.id, name: "Fürth" }).await?;

    let (_, failed) = call(
        &app,
        &stranger,
        "update-city-tool",
        json!({"id": city.id, "wikidata": "Q14826"}),
    )
    .await?;
    assert!(!failed);
    let (message, failed) = call(
        &app,
        &stranger,
        "update-city-tool",
        json!({"id": city.id, "name": "Hijacked"}),
    )
    .await?;
    assert!(failed, "{message}");

    let city = City::find(city.id).await?.unwrap();
    assert_eq!(city.name, "Fürth");
    assert_eq!(city.wikidata.as_deref(), Some("Q14826"));

    Ok(())
}

#[laravel::test]
async fn strangers_cannot_change_a_lecturer_a_course_or_its_dates(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let city = City::factory().create().await?;
    let lecturer = create!(Lecturer::factory() { created_by: creator.id, name: "Hal Finney" }).await?;
    let course = create!(Course::factory() { created_by: creator.id, name: "Original" }).await?;
    let event = create!(CourseEvent::factory() { course: &course, city: &city, created_by: creator.id }).await?;

    refused(
        &call(
            &app,
            &stranger,
            "update-lecturer-tool",
            json!({"id": lecturer.id, "subtitle": "Hijacked"}),
        )
        .await?,
        "Nur der Ersteller oder ein Super-Admin darf diesen Referenten ändern.",
    );
    refused(
        &call(
            &app,
            &stranger,
            "update-course-tool",
            json!({"id": course.id, "name": "Hijacked"}),
        )
        .await?,
        "Nur der Ersteller des Kurses oder ein Super-Admin darf ihn ändern.",
    );
    refused(
        &call(
            &app,
            &stranger,
            "update-course-event-tool",
            json!({"id": event.id, "location": "Hijacked"}),
        )
        .await?,
        "Nur der Ersteller des Kurs-Events oder ein Super-Admin darf es ändern.",
    );
    // By name only the caller's own courses resolve; by id the target course is asked, as on the REST store.
    refused(
        &call(
            &app,
            &stranger,
            "create-course-event-tool",
            json!({
                "course_id": course.id,
                "city_id": city.id,
                "from": "2030-05-06 18:00:00",
                "to": "2030-05-06 21:00:00",
                "link": "https://example.org/course",
            }),
        )
        .await?,
        "Nur der Ersteller des Kurses oder ein Super-Admin darf Kurs-Events für diesen Kurs anlegen.",
    );
    let (message, failed) = call(
        &app,
        &stranger,
        "create-course-event-tool",
        json!({
            "course": "Original",
            "city_id": city.id,
            "from": "2030-05-06 18:00:00",
            "to": "2030-05-06 21:00:00",
            "link": "https://example.org/course",
        }),
    )
    .await?;
    assert!(failed, "{message}");

    assert_eq!(Lecturer::find(lecturer.id).await?.unwrap().subtitle, None);
    assert_eq!(Course::find(course.id).await?.unwrap().name, "Original");
    assert_eq!(CourseEvent::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn created_records_belong_to_the_caller(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let caller = User::factory().create().await?;

    let (_, failed) = call(
        &app,
        &caller,
        "create-lecturer-tool",
        json!({"name": "Parity Referent"}),
    )
    .await?;
    assert!(!failed);
    let lecturer = Lecturer::query().first().await?.unwrap();
    assert_eq!(lecturer.created_by, Some(caller.id));

    let (_, failed) = call(
        &app,
        &caller,
        "create-course-tool",
        json!({"name": "Parity Kurs", "lecturer_id": lecturer.id}),
    )
    .await?;
    assert!(!failed);
    assert_eq!(Course::query().first().await?.unwrap().created_by, Some(caller.id));

    Ok(())
}

#[laravel::test]
async fn super_admin_tools_are_hidden_from_everyone_else(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let admin = super_admin().await?;
    let meetup = create!(Meetup::factory() { created_by: admin.id, intro: "Original" }).await?;
    let cities_before = City::query().count().await?;

    let member_tools = listed_tools(&app, &member).await?;
    let admin_tools = listed_tools(&app, &admin).await?;
    assert_eq!(member_tools.len(), 28);
    assert!(member_tools.iter().all(|name| !name.starts_with("super-admin-")));
    assert_eq!(admin_tools.len(), 34);

    let arguments = [
        ("super-admin-list-models-tool", json!({})),
        ("super-admin-describe-model-tool", json!({"model": "meetups"})),
        ("super-admin-list-records-tool", json!({"model": "meetups"})),
        (
            "super-admin-show-record-tool",
            json!({"model": "meetups", "id": meetup.id}),
        ),
        (
            "super-admin-create-record-tool",
            json!({"model": "cities", "attributes": {"name": "x"}}),
        ),
        (
            "super-admin-update-record-tool",
            json!({"model": "meetups", "id": meetup.id, "attributes": {"intro": "Hijacked"}}),
        ),
    ];
    for (tool, arguments) in arguments {
        let response = app
            .post("/mcp")
            .token(bearer(&member).await?)
            .json(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {"name": tool, "arguments": arguments},
            }))
            .await;
        response.assert_status(400);
        let body = response.json();
        assert!(body["result"].is_null(), "{tool} answered {body}");
        assert_eq!(body["error"]["code"], -32602, "{tool}");
    }

    assert_eq!(
        Meetup::find(meetup.id).await?.unwrap().intro.as_deref(),
        Some("Original")
    );
    assert_eq!(City::query().count().await?, cities_before);

    Ok(())
}

#[laravel::test(app = app_with_ciphersweet)]
async fn no_super_admin_tool_sets_passwords_tokens_or_roles(app: Application) -> laravel::Result<()> {
    let admin = super_admin().await?;
    let target = User::factory().create().await?;
    let users_before = User::query().count().await?;

    for attributes in [
        json!({"name": "Mallory", "password": "hunter2hunter2"}),
        json!({"name": "Mallory", "remember_token": "x"}),
    ] {
        let (message, failed) = call(
            &app,
            &admin,
            "super-admin-create-record-tool",
            json!({"model": "users", "attributes": attributes}),
        )
        .await?;
        assert!(failed);
        assert!(
            message.starts_with("Diese Felder können nicht über die Super-Admin-Tools geändert werden: "),
            "{message}"
        );
    }
    let (message, failed) = call(
        &app,
        &admin,
        "super-admin-update-record-tool",
        json!({"model": "users", "id": target.id, "attributes": {"password": "hunter2hunter2"}}),
    )
    .await?;
    assert!(failed);
    assert!(message.contains("password"), "{message}");

    assert_eq!(User::query().count().await?, users_before);
    assert_eq!(User::find(target.id).await?.unwrap().password, target.password);

    Ok(())
}

#[laravel::test]
async fn a_failed_insert_reports_the_parameter_postgres_could_not_read(app: Application) -> laravel::Result<()> {
    let admin = super_admin().await?;

    let (message, failed) = call(
        &app,
        &admin,
        "super-admin-create-record-tool",
        json!({"model": "cities", "attributes": {"latitude": "north"}}),
    )
    .await?;

    assert!(failed);
    assert!(
        message.starts_with(
            "Anlegen fehlgeschlagen: SQLSTATE[22P02]: Invalid text representation: 7 ERROR:  invalid input syntax for type double precision: \"north\"\nCONTEXT:  unnamed portal parameter $1 = '...' (Connection: pgsql, "
        ),
        "{message}"
    );
    assert!(
        message.contains(r#", SQL: insert into "cities" ("latitude", "slug", "created_by", "updated_at", "created_at") values (north, -1, "#),
        "{message}"
    );

    Ok(())
}

async fn with_role(name: &str) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = match Role::query().filter(Role::name.eq(name)).first().await? {
        Some(role) => role,
        None => create!(Role::factory() { name: name }).await?,
    };
    user.roles().attach(&role).await?;

    Ok(user)
}

#[laravel::test]
async fn a_member_creates_a_meetup_of_their_own(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let city = City::factory().create().await?;

    // Unauthenticated, the transport answers before any tool.
    app.post("/mcp")
        .header("accept", "application/json, text/event-stream")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "create-meetup-tool", "arguments": {"name": "Parity Guest", "city_id": city.id}},
        }))
        .await
        .assert_status(401);
    assert_eq!(Meetup::query().count().await?, 0);

    // A member without roles may create one; a `created_by` in the arguments is ignored.
    let (message, failed) = call(
        &app,
        &member,
        "create-meetup-tool",
        json!({"name": "Parity Stammtisch", "city_id": city.id, "created_by": stranger.id}),
    )
    .await?;
    assert!(!failed, "{message}");
    let meetup = Meetup::query().first().await?.unwrap();
    assert_eq!(meetup.created_by, Some(member.id));

    // It is the creator's: a stranger may not change it, the creator may.
    refused(
        &call(
            &app,
            &stranger,
            "update-meetup-tool",
            json!({"id": meetup.id, "intro": "Hijacked"}),
        )
        .await?,
        "Nur der Ersteller oder ein Super-Admin darf dieses Meetup ändern.",
    );
    let (message, failed) = call(
        &app,
        &member,
        "update-meetup-tool",
        json!({"id": meetup.id, "intro": "Updated"}),
    )
    .await?;
    assert!(!failed, "{message}");
    assert_eq!(
        Meetup::find(meetup.id).await?.unwrap().intro.as_deref(),
        Some("Updated")
    );

    Ok(())
}

#[laravel::test]
async fn a_member_creates_a_city_of_their_own(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let country = create!(Country::factory() { code: "de" }).await?;

    app.post("/mcp")
        .header("accept", "application/json, text/event-stream")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "create-city-tool", "arguments": {"name": "Gastdorf", "country_id": country.id}},
        }))
        .await
        .assert_status(401);
    assert_eq!(City::query().count().await?, 0);

    let (message, failed) = call(
        &app,
        &member,
        "create-city-tool",
        json!({
            "name": "Paritätshausen",
            "country_id": country.id,
            "latitude": 49.45,
            "longitude": 11.08,
            "created_by": stranger.id,
        }),
    )
    .await?;
    assert!(!failed, "{message}");
    let city = City::query().first().await?.unwrap();
    assert_eq!(city.created_by, Some(member.id));

    // A stranger may enrich it but not rename it; its creator may.
    let (message, failed) = call(
        &app,
        &stranger,
        "update-city-tool",
        json!({"id": city.id, "name": "Hijacked"}),
    )
    .await?;
    assert!(failed, "{message}");
    let (message, failed) = call(
        &app,
        &member,
        "update-city-tool",
        json!({"id": city.id, "name": "Paritätsstadt"}),
    )
    .await?;
    assert!(!failed, "{message}");
    assert_eq!(City::find(city.id).await?.unwrap().name, "Paritätsstadt");

    Ok(())
}

/// Each identity field alone: refused for a stranger, allowed for the creator, a city steward and
/// a super admin.
#[laravel::test]
async fn only_the_creator_a_steward_or_a_super_admin_changes_a_citys_identity(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let steward = with_role(Role::CITY_STEWARD).await?;
    let admin = with_role(Role::SUPER_ADMIN).await?;
    let country = Country::factory().create().await?;
    let elsewhere = Country::factory().create().await?;
    let region = create!(Region::factory() { country: &country }).await?;

    let changes = [
        // The new name is set per actor below.
        ("name", json!(null), "name"),
        ("country_id", json!(elsewhere.id), "country_id"),
        ("region_id", json!(region.id), "region_id"),
        ("population", json!(123_456), "population"),
        ("population_date", json!("2024-01-01"), "population_date"),
    ];
    for (field, value, listed) in changes {
        for (who, actor, allowed) in [
            ("stranger", &stranger, false),
            ("creator", &creator, true),
            ("steward", &steward, true),
            ("super admin", &admin, true),
        ] {
            let city = create!(City::factory() {
                created_by: creator.id,
                country: &country,
                name: format!("Stadt {field} {who}"),
                population: 1_000,
                population_date: "2020-01-01",
            })
            .await?;
            // Names are unique, so each actor renames to a name of its own.
            let value = match field {
                "name" => json!(format!("Umbenannt von {who}")),
                _ => value.clone(),
            };
            let (message, failed) = call(&app, actor, "update-city-tool", json!({"id": city.id, field: value})).await?;
            let after = City::find(city.id).await?.unwrap();
            let changed = match field {
                "name" => after.name != city.name,
                "country_id" => after.country_id != city.country_id,
                "region_id" => after.region_id != city.region_id,
                "population" => after.population != city.population,
                _ => after.population_date != city.population_date,
            };
            if allowed {
                assert!(!failed, "{field} as {who}: {message}");
                assert!(changed, "{field} as {who} was not saved");
            } else {
                assert!(failed, "{field} as {who} was not refused: {message}");
                assert_eq!(
                    message,
                    format!(
                        "Diese Felder darf nur der Ersteller, ein City-Steward oder ein Super-Admin ändern: {listed}. Die OSM-Referenz, Wikidata, Wikipedia und die Koordinaten kannst du dagegen frei pflegen."
                    ),
                    "{field} as {who}"
                );
                assert!(!changed, "{field} as {who} was saved");
            }
        }
    }

    Ok(())
}

/// `SuperAdminModels::PROTECTED_ATTRIBUTES`, one key at a time.
#[laravel::test]
async fn every_protected_attribute_is_refused_to_the_super_admin_tools(app: Application) -> laravel::Result<()> {
    let admin = super_admin().await?;
    let creator = User::factory().create().await?;
    let meetup = create!(Meetup::factory() { created_by: creator.id, intro: "Original" }).await?;

    for key in [
        "password",
        "remember_token",
        "two_factor_secret",
        "two_factor_recovery_codes",
        "two_factor_confirmed_at",
        "role",
        "roles",
        "token",
        "refresh_token",
        "secret",
        "k1",
        "email_verified_at",
        "nostr",
        "created_by",
    ] {
        let value = if key == "created_by" {
            json!(admin.id)
        } else {
            json!("parity")
        };
        for tool in ["super-admin-update-record-tool", "super-admin-create-record-tool"] {
            let arguments = match tool {
                "super-admin-update-record-tool" => {
                    json!({"model": "meetups", "id": meetup.id, "attributes": {key: value.clone()}})
                }
                _ => json!({"model": "meetups", "attributes": {"name": "Parity Neu", key: value.clone()}}),
            };
            refused(
                &call(&app, &admin, tool, arguments).await?,
                &format!(
                    "Diese Felder können nicht über die Super-Admin-Tools geändert werden: {key}. Passwörter und Rollen werden über die dafür vorgesehenen Wege verwaltet."
                ),
            );
        }
    }

    assert_eq!(Meetup::query().count().await?, 1);
    assert_eq!(Meetup::find(meetup.id).await?.unwrap().created_by, Some(creator.id));

    Ok(())
}

#[laravel::test]
async fn a_date_moves_only_into_a_meetup_the_caller_leads(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let other = User::factory().create().await?;
    let own = create!(Meetup::factory() { created_by: creator.id }).await?;
    let second = create!(Meetup::factory() { created_by: creator.id }).await?;
    let foreign = create!(Meetup::factory() { created_by: other.id }).await?;
    let event = create!(MeetupEvent::factory() { meetup: &own, created_by: creator.id }).await?;

    refused(
        &call(
            &app,
            &creator,
            "update-meetup-event-tool",
            json!({"id": event.id, "meetup_id": foreign.id}),
        )
        .await?,
        "Nur Leader oder der Ersteller dürfen Termine in dieses Meetup verschieben.",
    );
    assert_eq!(MeetupEvent::find(event.id).await?.unwrap().meetup_id, own.id);

    let (message, failed) = call(
        &app,
        &creator,
        "update-meetup-event-tool",
        json!({"id": event.id, "meetup_id": second.id}),
    )
    .await?;
    assert!(!failed, "{message}");
    assert_eq!(MeetupEvent::find(event.id).await?.unwrap().meetup_id, second.id);

    Ok(())
}

#[laravel::test]
async fn a_course_event_moves_only_into_a_course_the_caller_owns(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let other = User::factory().create().await?;
    let city = City::factory().create().await?;
    let own = create!(Course::factory() { created_by: creator.id }).await?;
    let second = create!(Course::factory() { created_by: creator.id }).await?;
    let foreign = create!(Course::factory() { created_by: other.id }).await?;
    let event = create!(CourseEvent::factory() { course: &own, city: &city, created_by: creator.id }).await?;

    refused(
        &call(
            &app,
            &creator,
            "update-course-event-tool",
            json!({"id": event.id, "course_id": foreign.id}),
        )
        .await?,
        "Nur der Ersteller des Kurses oder ein Super-Admin darf Kurs-Events in diesen Kurs verschieben.",
    );
    assert_eq!(CourseEvent::find(event.id).await?.unwrap().course_id, own.id);

    let (message, failed) = call(
        &app,
        &creator,
        "update-course-event-tool",
        json!({"id": event.id, "course_id": second.id}),
    )
    .await?;
    assert!(!failed, "{message}");
    assert_eq!(CourseEvent::find(event.id).await?.unwrap().course_id, second.id);

    Ok(())
}

/// The PHP app's `CourseEventMcpToolTest` (issue #146): an agent lists its course events, then
/// updates one, and both answers carry the keys of `CourseEventResource`. The list adds the one key
/// only the raw model list carried, `nostr_status`, and keeps every raw key with its value.
#[laravel::test]
async fn my_course_events_are_listed_as_the_resource_plus_nostr_status(app: Application) -> laravel::Result<()> {
    use app::http::resources::CourseEventResource;
    use app::mcp::records;

    let user = User::factory().create().await?;
    let id = create!(CourseEvent::factory() { created_by: user.id }).await?.id;
    let event = CourseEvent::query()
        .filter(CourseEvent::id.eq(id))
        .with((CourseEvent::course, CourseEvent::city))
        .first()
        .await?
        .expect("the event");

    let (text, failed) = call(&app, &user, "list-my-course-events-tool", json!({})).await?;
    assert!(!failed, "{text}");
    let rows: Vec<Value> = serde_json::from_str(&text)?;
    assert_eq!(rows.len(), 1);
    let row = rows[0].as_object().expect("a row");

    let resource = serde_json::to_value(CourseEventResource::with_neighbours(&event))?;
    let mut expected: Vec<&str> = resource
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    expected.push("nostr_status");
    let mut keys: Vec<&str> = row.keys().map(String::as_str).collect();
    expected.sort_unstable();
    keys.sort_unstable();
    assert_eq!(keys, expected);

    // What the list answered before: the raw `toArray()` with the course and city as `id, name`.
    let mut legacy = records::select("course-event", &format!("id = {id}"), &[], None, None).await?;
    let mut legacy = legacy.pop().expect("the raw row");
    let course = records::partial("courses", &["id", "name"], legacy.get("course_id")).await?;
    let city = records::partial("cities", &["id", "name"], legacy.get("city_id")).await?;
    legacy.insert("course".to_owned(), course);
    legacy.insert("city".to_owned(), city);
    for (key, value) in &legacy {
        assert_eq!(row.get(key), Some(value), "the legacy key [{key}] changed its value");
    }
    assert_eq!(row["from_iso"], app::php::date::iso8601(&event.from));

    Ok(())
}

/// Owner decision B1 (P9 WP4): the super-admin tools squish a label like every other write path,
/// and a new record's slug is still the one the PHP rule gives the name it was sent with.
#[laravel::test]
async fn a_super_admin_record_gets_a_one_line_name_and_the_php_slug(app: Application) -> laravel::Result<()> {
    let admin = super_admin().await?;
    let city = City::factory().create().await?;

    let (message, failed) = call(
        &app,
        &admin,
        "super-admin-create-record-tool",
        json!({"model": "meetups", "attributes": {"name": "Ein\u{3164}undzwanzig\r\nHof", "city_id": city.id}}),
    )
    .await?;
    assert!(!failed, "{message}");

    let meetup = Meetup::query().first().await?.unwrap();
    // The framework's squish also splits at the Hangul filler, which the slug drops.
    assert_eq!(meetup.name, "Ein undzwanzig Hof");
    assert_eq!(meetup.slug, "einundzwanzig-hof");

    Ok(())
}
