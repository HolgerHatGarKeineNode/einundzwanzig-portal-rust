use app::models::{ApiChange, Meetup, MeetupEvent, User};
use app::testing::portal_country;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn event_of(rsvp_enabled: bool, attendees: Value, might_attendees: Value) -> laravel::Result<MeetupEvent> {
    portal_country().await?;
    let meetup = create!(Meetup::factory() { slug: "franken", rsvp_enabled, attendees_public: true }).await?;

    create!(MeetupEvent::factory() { meetup: &meetup, attendees, might_attendees }).await
}

fn page(event: &MeetupEvent) -> String {
    format!("/de/meetup/franken/event/{}", event.id)
}

fn rsvp(event: &MeetupEvent) -> String {
    format!("{}/rsvp", page(event))
}

async fn lists(event: &MeetupEvent) -> laravel::Result<(Value, Value)> {
    let event = MeetupEvent::find_or_fail(event.id).await?;

    Ok((
        event.attendees.unwrap_or(Value::Null),
        event.might_attendees.unwrap_or(Value::Null),
    ))
}

async fn event_changes() -> laravel::Result<u64> {
    ApiChange::query()
        .filter(ApiChange::resource.eq("meetup-event"))
        .count()
        .await
}

#[laravel::test]
async fn a_signed_in_user_answers_under_their_account_id(app: Application) -> laravel::Result<()> {
    let event = event_of(true, json!(["anon_x|Bob"]), Value::Null).await?;
    let user = create!(User::factory() { name: "Satoshi" }).await?;
    let id = format!("id_{}", user.id);

    app.post(rsvp(&event))
        .acting_as(&user)
        .from(&page(&event))
        .form([("name", "Sato"), ("answer", "yes")])
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(
        lists(&event).await?,
        (json!(["anon_x|Bob", format!("{id}|Sato")]), json!([]))
    );
    // `removeFromLists()` turned the empty `might_attendees` into `[]`, then the push wrote again.
    assert_eq!(event_changes().await?, 2);

    app.post(rsvp(&event))
        .acting_as(&user)
        .form([("name", "Sato"), ("answer", "maybe")])
        .await
        .assert_redirect();
    assert_eq!(
        lists(&event).await?,
        (json!(["anon_x|Bob"]), json!([format!("{id}|Sato")]))
    );

    app.post(rsvp(&event))
        .acting_as(&user)
        .form([("answer", "no")])
        .await
        .assert_redirect();
    assert_eq!(lists(&event).await?, (json!(["anon_x|Bob"]), json!([])));
    assert_eq!(event_changes().await?, 5);

    Ok(())
}

#[laravel::test]
async fn a_guest_answers_for_their_session(app: Application) -> laravel::Result<()> {
    let event = event_of(true, Value::Null, Value::Null).await?;

    let visit = app.get(page(&event)).await;
    visit.assert_ok();
    let answered = app
        .post(rsvp(&event))
        .with_cookies_from(&visit)
        .form([("name", "Gast"), ("answer", "yes")])
        .await;
    answered.assert_redirect();

    let (attendees, _) = lists(&event).await?;
    let entry = attendees[0].as_str().unwrap_or_default().to_owned();
    let session = entry
        .strip_prefix("anon_")
        .and_then(|rest| rest.strip_suffix("|Gast"))
        .unwrap_or_default();
    assert_eq!(session.len(), 40, "{entry}");
    assert!(session.chars().all(|c| c.is_ascii_alphanumeric()), "{entry}");

    app.get(page(&event))
        .with_cookies_from(&answered)
        .await
        .assert_inertia()
        .equals("willShowUp", true)
        .equals("name", "Gast");

    // Another browser is another guest: its answer joins, the first one stays.
    app.post(rsvp(&event))
        .form([("name", "Fremd"), ("answer", "maybe")])
        .await
        .assert_redirect();
    let (attendees, might_attendees) = lists(&event).await?;
    assert_eq!(attendees, json!([entry]));
    assert_eq!(might_attendees.as_array().map(Vec::len), Some(1));

    Ok(())
}

#[laravel::test]
async fn an_answer_needs_a_name_of_two_characters(app: Application) -> laravel::Result<()> {
    let event = event_of(true, Value::Null, Value::Null).await?;
    let user = User::factory().create().await?;

    for name in ["", "S"] {
        app.post(rsvp(&event))
            .acting_as(&user)
            .from(&page(&event))
            .form([("name", name), ("answer", "maybe")])
            .await
            .assert_redirect_back_with_errors(&["name"]);
    }
    app.post(rsvp(&event))
        .acting_as(&user)
        .from(&page(&event))
        .form([("name", "Sato"), ("answer", "perhaps")])
        .await
        .assert_redirect_back_with_errors(&["answer"]);

    assert_eq!(lists(&event).await?, (Value::Null, Value::Null));
    assert_eq!(event_changes().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_closed_meetup_ignores_answers_but_still_lets_people_withdraw(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mine = format!("id_{}|Sato", user.id);
    let event = event_of(false, json!([mine, "anon_x|Bob"]), Value::Null).await?;

    app.post(rsvp(&event))
        .acting_as(&user)
        .form([("name", "Sato"), ("answer", "maybe")])
        .await
        .assert_redirect();
    assert_eq!(lists(&event).await?, (json!([mine, "anon_x|Bob"]), Value::Null));
    assert_eq!(event_changes().await?, 0);

    // `cannotCome()` has no switch: the entry goes, and the survivor keeps its key 1.
    app.post(rsvp(&event))
        .acting_as(&user)
        .form([("answer", "no")])
        .await
        .assert_redirect();
    assert_eq!(lists(&event).await?, (json!({ "1": "anon_x|Bob" }), json!([])));

    Ok(())
}

#[laravel::test]
async fn the_lists_keep_php_keys_and_only_the_answering_id(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let longer_id = format!("id_{}0|Namesake", user.id);
    let event = event_of(true, json!([format!("id_{}|Old", user.id), longer_id]), json!([])).await?;

    app.post(rsvp(&event))
        .acting_as(&user)
        .form([("name", "New"), ("answer", "yes")])
        .await
        .assert_redirect();

    // reject() kept key 1, push() appended key 2: PHP encodes that as an object.
    assert_eq!(
        lists(&event).await?,
        (json!({ "1": longer_id, "2": format!("id_{}|New", user.id) }), json!([]))
    );

    Ok(())
}
