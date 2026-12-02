use laravel::prelude::*;
use laravel::{cache, db};
use serde::{Deserialize, Serialize};

use crate::models::{Conference, ConferencePolicy, User};

#[derive(Serialize, Deserialize, db::FromRow)]
pub struct Standing {
    pub talk_id: i64,
    pub title: String,
    pub review_count: i32,
    pub average_score: f64,
}

/// The 20 best-scored submitted talks, cached for a minute and dropped whenever a score changes...
pub async fn show(
    Authenticated(user): Authenticated<User>,
    conference: Conference,
) -> laravel::Result<Json<Vec<Standing>>> {
    user.authorize(ConferencePolicy::view_submissions, &conference).await?;

    let conference_id = conference.id;
    let standings = cache::remember(
        &Conference::leaderboard_cache_key(conference_id),
        60.seconds(),
        async move || {
            db::query!(
                "SELECT id AS talk_id, title, review_count,
                        score_total::float8 / review_count AS average_score
                 FROM talks
                 WHERE conference_id = {conference_id} AND status = 'submitted' AND review_count > 0
                 ORDER BY average_score DESC, review_count DESC, id ASC
                 LIMIT 20"
            )
            .select_as::<Standing>()
            .await
        },
    )
    .await?;

    Ok(Json(standings))
}
