use laravel::cache;
use laravel::model::update;
use laravel::prelude::*;

use crate::events::TalkDecided;
use crate::models::{Conference, Decision, Talk, TalkPolicy, TalkStatus};

#[laravel::input]
#[validate(authorize(TalkPolicy::decide, route("talk")))]
pub struct NewDecision {
    pub decision: Decision,
}

/// Two organizers racing on the same talk: the loser gets a `409` instead of waiting, because
/// by the time the lock frees up the talk has been decided anyway...
pub async fn store(talk: Talk, Valid(input): Valid<NewDecision>) -> laravel::Result<Json<Talk>> {
    let talk_id = talk.id;

    let decided = cache::lock(&format!("talks.{talk_id}.decision"), 10.seconds())?
        .get(async move || decide(talk_id, input.decision).await)
        .await?;

    match decided {
        Some(talk) => Ok(Json(talk)),
        None => laravel::abort!(409, "Another decision on this talk is in progress."),
    }
}

async fn decide(talk_id: i64, decision: Decision) -> laravel::Result<Talk> {
    // The policy ran before the lock was taken, so check the status again under it...
    let mut talk = Talk::find_or_fail(talk_id).await?;

    if talk.status != TalkStatus::Submitted {
        laravel::abort!(409, "This talk has already been decided.");
    }

    update!(talk {
        status: TalkStatus::from(decision),
        decided_at: laravel::now(),
    })
    .await?;

    cache::forget(&Conference::leaderboard_cache_key(talk.conference_id)).await?;

    TalkDecided { talk_id, decision }.dispatch().await?;

    Ok(talk)
}
