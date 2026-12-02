use laravel::model::update;
use laravel::prelude::*;

use crate::events::TalkDecided;
use crate::models::{Decision, Talk, TalkPolicy, TalkStatus};

#[laravel::input]
#[validate(authorize(TalkPolicy::decide, route("talk")))]
pub struct NewDecision {
    pub decision: Decision,
}

pub async fn store(mut talk: Talk, Valid(input): Valid<NewDecision>) -> laravel::Result<Json<Talk>> {
    update!(talk {
        status: TalkStatus::from(input.decision),
        decided_at: laravel::now(),
    })
    .await?;

    TalkDecided {
        talk_id: talk.id,
        decision: input.decision,
    }
    .dispatch()
    .await?;

    Ok(Json(talk))
}
