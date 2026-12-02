use laravel::model::update;
use laravel::prelude::*;

use crate::events::TalkSubmitted;
use crate::models::{ConferencePolicy, Talk, TalkPolicy, TalkStatus, User};

pub async fn store(Authenticated(user): Authenticated<User>, mut talk: Talk) -> laravel::Result<Json<Talk>> {
    user.authorize(TalkPolicy::submit, &talk).await?;

    talk.load(Talk::conference).await?;
    user.authorize(ConferencePolicy::submit_talk, &*talk.conference).await?;

    update!(talk {
        status: TalkStatus::Submitted,
        submitted_at: laravel::now(),
    })
    .await?;

    TalkSubmitted { talk_id: talk.id }.dispatch().await?;

    Ok(Json(talk))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut talk: Talk) -> laravel::Result<Json<Talk>> {
    user.authorize(TalkPolicy::withdraw, &talk).await?;

    update!(talk {
        status: TalkStatus::Withdrawn
    })
    .await?;

    Ok(Json(talk))
}
