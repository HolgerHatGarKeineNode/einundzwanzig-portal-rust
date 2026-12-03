mod ciphersweet;
mod inspire;
mod maintenance;
mod nostr;
mod webhooks;

use laravel::schedule::{self, Schedule};

/// The PHP app's `routes/console.php`, in its order. Its `schedule:run` ran the due commands one
/// after another, never in the background, so each task is `blocking`: the same order, no overlap
/// between a publish and the calendar refresh or republish that reads its result.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("loginkeys:cleanup").every_fifteen_minutes().blocking();
    schedule
        .command("nostr:publish --model=MeetupEvent")
        .hourly()
        .blocking();
    schedule
        .command("nostr:publish --model=Meetup")
        .daily_at("18:00")
        .blocking();
    schedule
        .command("nostr:publish-calendar --model=MeetupEvent")
        .every_five_minutes()
        .blocking();
    schedule
        .command("nostr:publish-calendar --model=Meetup")
        .every_five_minutes()
        .blocking();
    schedule
        .command("nostr:republish-calendar --changed --force --limit=10")
        .hourly()
        .blocking();
    schedule.command("meetups:update-activity").daily_at("03:30").blocking();
    // After the activity run, which writes to `api_changes` itself.
    schedule.command("api-changes:prune").daily_at("04:00").blocking();
}
