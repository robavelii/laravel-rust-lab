mod bench;
mod close_cfp;
mod inspire;
mod voting;

use laravel::schedule::{self, Schedule};

use crate::jobs::{close_expired_cfps, send_organizer_digests};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();

    schedule
        .call(close_expired_cfps)
        .every_five_minutes()
        .name("close expired cfps")
        .without_overlapping();

    schedule
        .call(send_organizer_digests)
        .daily_at("07:00")
        .name("organizer digests")
        .on_one_runner();

    schedule.command("workflow:recover").every_five_minutes();
    schedule.command("workflow:prune").daily();
    schedule.command("queue:prune-batches --hours=48").daily();
}
