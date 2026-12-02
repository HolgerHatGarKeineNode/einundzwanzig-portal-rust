use app::models::MeetupEvent;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

async fn events_at(starts: &[&str]) -> laravel::Result<Vec<i64>> {
    let mut ids = Vec::new();
    for start in starts {
        ids.push(
            create!(MeetupEvent::factory() { start: start.parse::<Timestamp>()? })
                .await?
                .id,
        );
    }
    Ok(ids)
}

fn listed(response: &TestResponse) -> Vec<i64> {
    let mut ids: Vec<i64> = response
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["id"].as_i64().unwrap())
        .collect();
    ids.sort();
    ids
}

/// `Carbon::parse` rolls a day past the month's end over into the next month.
#[laravel::test]
async fn a_day_past_the_months_end_counts_on_into_the_next_month(app: Application) -> laravel::Result<()> {
    let ids = events_at(&["2027-03-01T12:00:00Z", "2027-03-05T12:00:00Z", "2027-04-01T12:00:00Z"]).await?;

    let response = app.get("/api/meetup-events/2027-02-30").await;
    response.assert_ok();
    assert_eq!(listed(&response), vec![ids[1]]);

    Ok(())
}

#[laravel::test]
async fn a_date_with_a_time_starts_at_that_time(app: Application) -> laravel::Result<()> {
    let ids = events_at(&["2027-03-05T17:00:00Z", "2027-03-05T19:00:00Z"]).await?;

    let response = app.get("/api/meetup-events/2027-03-05%2018:00").await;
    response.assert_ok();
    assert_eq!(listed(&response), vec![ids[1]]);

    Ok(())
}

/// Four digits are a time of today to PHP, not a year: `2026` is 20:26, `2099` no time at all.
#[laravel::test]
async fn four_digits_read_as_a_time_of_today(app: Application) {
    app.get("/api/meetup-events/2026").await.assert_ok();

    for date in ["2099", "2026-13-45", "2026-02", "soon"] {
        let response = app
            .get(format!("/api/meetup-events/{date}"))
            .header("accept", "application/json")
            .await;
        response.assert_status(400);
        let message = response.json()["message"].as_str().unwrap_or_default().to_owned();
        assert!(message.contains("Y-m-d"), "{date}: {message}");
    }
}
