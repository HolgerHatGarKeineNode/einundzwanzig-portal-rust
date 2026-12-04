mod ciphersweet;
mod inspire;
mod maintenance;
mod nostr;
mod webhooks;

use laravel::prelude::*;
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
        .command("nostr:publish-calendar --model=MeetupEvent --limit=25")
        .every_five_minutes()
        .blocking();
    schedule
        .command("nostr:publish-calendar --model=Meetup --limit=25")
        .every_five_minutes()
        .blocking();
    schedule
        .command("nostr:republish-calendar --changed --force --limit=10")
        .hourly()
        .blocking();
    // A run may take up to its eight-minute budget; the lock outlives it so two never overlap.
    schedule
        .command("nostr:rebroadcast-calendar --force")
        .every_ten_minutes()
        .without_overlapping_for(15.minutes())
        .blocking();
    // A run stops at its four-minute budget, well inside the lock and the five-minute tick.
    schedule
        .command("nostr:ingest-rsvps")
        .every_five_minutes()
        .without_overlapping_for(10.minutes())
        .blocking();
    schedule.command("meetups:update-activity").daily_at("03:30").blocking();
    // After the activity run, which writes to `api_changes` itself.
    schedule.command("api-changes:prune").daily_at("04:00").blocking();
}
