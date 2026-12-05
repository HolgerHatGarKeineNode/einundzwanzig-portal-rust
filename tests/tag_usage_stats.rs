//! `TagUsageStats` behind the moderation screen's badges (issue #149), read through the page's
//! props: 4 of 5 events is not too broad, 5 of 5 is; nothing is too broad below five events; an
//! unused tag is never too rare.

use app::models::{City, Country, Course, LibraryItem, Meetup, MeetupEvent, Tag, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::Value;

const EDITOR_NPUB: &str = "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6";

/// The editor, and one meetup to host every event of a test.
async fn setup() -> laravel::Result<(User, Meetup)> {
    let country = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &country }).await?;
    let meetup = create!(Meetup::factory() { city: &city }).await?;
    let editor = create!(User::factory() { nostr: EDITOR_NPUB }).await?;
    Ok((editor, meetup))
}

async fn vocabulary_tag(kind: &str) -> laravel::Result<Tag> {
    create!(Tag::factory() { kind: kind, approved_at: Some(laravel::now()) }).await
}

async fn tagged_event(meetup: &Meetup, tag: &Tag, created_at: Timestamp) -> laravel::Result<MeetupEvent> {
    let event = create!(MeetupEvent::factory() { meetup: meetup, created_at: Some(created_at) }).await?;
    event.tags().attach(tag).await?;
    Ok(event)
}

fn months_ago(months: i64) -> Timestamp {
    laravel::now().minus(months.months()).timestamp()
}

/// The page's props, and the vocabulary row of `tag`.
async fn moderation(app: &Application, editor: &User, tag: &Tag) -> (Value, Value) {
    let page = app.get("/de/tags/moderation").acting_as(editor).await.assert_inertia();
    let props = Value::Object(page.page().props.clone());
    let row = props["vocabulary"]
        .as_array()
        .expect("vocabulary")
        .iter()
        .find(|row| row["id"] == tag.id)
        .cloned()
        .expect("the tag's row");
    (props, row)
}

#[laravel::test]
async fn usages_count_across_every_taggable_type(app: Application) -> laravel::Result<()> {
    let (editor, meetup) = setup().await?;
    let tag = vocabulary_tag("meetup_event").await?;
    tagged_event(&meetup, &tag, months_ago(14)).await?;
    let item = create!(LibraryItem::factory() { created_at: Some(months_ago(1)) }).await?;
    item.tags().attach(&tag).await?;
    let course = create!(Course::factory() { created_at: Some(months_ago(2)) }).await?;
    course.tags().attach(&tag).await?;

    let (props, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["usage"], 3);
    // The old event is outside the window; the article and the course, inside it, count.
    assert_eq!(row["recentUsage"], 2);
    // Only the meetup event weighs in the event share.
    assert_eq!(props["totalEvents"], 1);
    assert_eq!(row["eventSharePercent"], 100);

    Ok(())
}

#[laravel::test]
async fn a_tag_nothing_carries_shows_zero_and_no_badge(app: Application) -> laravel::Result<()> {
    let (editor, _) = setup().await?;
    let tag = vocabulary_tag("meetup_event").await?;

    let (_, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["usage"], 0);
    assert_eq!(row["tooBroad"], false);
    assert_eq!(row["tooRare"], false);

    Ok(())
}

#[laravel::test]
async fn too_broad_fires_strictly_above_80_percent(app: Application) -> laravel::Result<()> {
    let (editor, meetup) = setup().await?;
    let broad = vocabulary_tag("meetup_event").await?;
    let edge = vocabulary_tag("meetup_event").await?;
    for index in 0..5 {
        let event = tagged_event(&meetup, &broad, months_ago(6)).await?;
        if index < 4 {
            event.tags().attach(&edge).await?;
        }
    }

    let (props, edge_row) = moderation(&app, &editor, &edge).await;
    let (_, broad_row) = moderation(&app, &editor, &broad).await;
    assert_eq!(props["totalEvents"], 5);
    assert_eq!(edge_row["tooBroad"], false);
    assert_eq!(edge_row["eventSharePercent"], 80);
    assert_eq!(broad_row["tooBroad"], true);
    assert_eq!(broad_row["eventSharePercent"], 100);

    Ok(())
}

#[laravel::test]
async fn nothing_is_too_broad_below_five_events(app: Application) -> laravel::Result<()> {
    let (editor, meetup) = setup().await?;
    let tag = vocabulary_tag("meetup_event").await?;
    for _ in 0..3 {
        tagged_event(&meetup, &tag, laravel::now().timestamp()).await?;
    }

    let (_, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["eventSharePercent"], 100);
    assert_eq!(row["tooBroad"], false);

    Ok(())
}

#[laravel::test]
async fn usages_older_than_the_window_are_too_rare(app: Application) -> laravel::Result<()> {
    let (editor, meetup) = setup().await?;
    let tag = vocabulary_tag("meetup_event").await?;
    tagged_event(&meetup, &tag, months_ago(13)).await?;
    tagged_event(&meetup, &tag, months_ago(14)).await?;

    let (_, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["usage"], 2);
    assert_eq!(row["recentUsage"], 0);
    assert_eq!(row["tooRare"], true);

    Ok(())
}

#[laravel::test]
async fn a_second_usage_inside_the_window_clears_too_rare(app: Application) -> laravel::Result<()> {
    let (editor, meetup) = setup().await?;
    let tag = vocabulary_tag("meetup_event").await?;
    tagged_event(&meetup, &tag, months_ago(13)).await?;
    tagged_event(&meetup, &tag, months_ago(1)).await?;
    tagged_event(&meetup, &tag, laravel::now().minus(1.week()).timestamp()).await?;

    let (_, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["recentUsage"], 2);
    assert_eq!(row["tooRare"], false);

    Ok(())
}

#[laravel::test]
async fn the_window_is_twelve_months(app: Application) -> laravel::Result<()> {
    let (editor, meetup) = setup().await?;
    let tag = vocabulary_tag("meetup_event").await?;
    tagged_event(&meetup, &tag, months_ago(11)).await?;
    tagged_event(
        &meetup,
        &tag,
        laravel::now().minus(12.months()).minus(1.week()).timestamp(),
    )
    .await?;

    let (_, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["recentUsage"], 1);

    Ok(())
}

#[laravel::test]
async fn a_fresh_tag_nobody_used_is_not_too_rare(app: Application) -> laravel::Result<()> {
    let (editor, _) = setup().await?;
    let tag = vocabulary_tag("meetup_event").await?;

    let (_, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["tooRare"], false);

    Ok(())
}

#[laravel::test]
async fn a_tag_of_another_type_is_never_too_broad(app: Application) -> laravel::Result<()> {
    let (editor, meetup) = setup().await?;
    let tag = vocabulary_tag("library_item").await?;
    for _ in 0..6 {
        tagged_event(&meetup, &tag, laravel::now().timestamp()).await?;
    }

    let (_, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["eventSharePercent"], 100);
    assert_eq!(row["tooBroad"], false);

    Ok(())
}

/// Carbon's `subMonths(12)` from 29 February lands on 1 March, not on the 28th: a usage between
/// the two is already old.
#[laravel::test]
async fn on_29_february_the_window_opens_on_1_march(app: Application) -> laravel::Result<()> {
    app.travel_to("2028-02-29T12:00:00Z".parse::<Timestamp>()?);
    let (editor, meetup) = setup().await?;
    let tag = vocabulary_tag("meetup_event").await?;
    tagged_event(&meetup, &tag, "2027-02-28T18:00:00Z".parse()?).await?;
    tagged_event(&meetup, &tag, "2027-03-01T13:00:00Z".parse()?).await?;

    let (_, row) = moderation(&app, &editor, &tag).await;
    assert_eq!(row["usage"], 2);
    assert_eq!(row["recentUsage"], 1);

    Ok(())
}
