use laravel::queue::{Queueable, job};
use laravel::{cache, db};

use crate::events::ScoreUpdated;
use crate::models::{Conference, Talk};

/// Keeps a talk's review aggregates in sync, then tells the conference's reviewers and drops its
/// cached leaderboard. Bursts of reviews collapse into one run...
#[derive(Queueable)]
pub struct RecalculateTalkScore {
    pub talk_id: i64,
}

#[job(name = "talks.recalculate_score", tries = 3, backoff = [5.seconds(), 30.seconds()], debounce_for = 10.seconds(), max_wait = 1.minutes())]
impl RecalculateTalkScore {
    fn debounce_id(&self) -> i64 {
        self.talk_id
    }

    async fn handle(self) -> laravel::Result<()> {
        let talk_id = self.talk_id;

        db::query!(
            "UPDATE talks SET
                 review_count = (SELECT count(*) FROM reviews WHERE talk_id = {talk_id}),
                 score_total = (SELECT coalesce(sum(score), 0) FROM reviews WHERE talk_id = {talk_id})
             WHERE id = {talk_id}"
        )
        .update()
        .await?;

        let talk = Talk::find_or_fail(talk_id).await?;

        cache::forget(&Conference::leaderboard_cache_key(talk.conference_id)).await?;

        ScoreUpdated {
            conference_id: talk.conference_id,
            talk_id,
            review_count: talk.review_count,
            average_score: talk.average_score(),
        }
        .dispatch()
        .await?;

        Ok(())
    }
}
