use laravel::prelude::*;
use laravel::workflow::{self, Resumed};
use serde_json::json;

use crate::models::{Talk, TalkPolicy};
use crate::workflows::{Reply, replies};

#[laravel::input]
#[validate(authorize(TalkPolicy::confirm, route("talk")))]
pub struct NewConfirmation {
    pub reply: Reply,
}

/// The speaker's answer to an acceptance, delivered to the waiting workflow.
pub async fn store(talk: Talk, Valid(input): Valid<NewConfirmation>) -> laravel::Result<Response> {
    match workflow::resume(replies(talk.id), input.reply).await? {
        Resumed::NotFound => Ok((
            StatusCode::CONFLICT,
            Json(json!({ "message": "This talk is no longer waiting for a reply." })),
        )
            .into_response()),
        _ => Ok((StatusCode::ACCEPTED, Json(json!({ "reply": input.reply }))).into_response()),
    }
}
