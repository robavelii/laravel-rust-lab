use laravel::http::Created;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Talk, TalkPolicy, TalkVote, User};

/// The vote and the talk's new tally, without echoing the loaded talk and voter...
#[derive(Serialize)]
pub struct CastVote {
    talk_id: i64,
    user_id: i64,
    votes: u64,
}

pub async fn store(Authenticated(user): Authenticated<User>, talk: Talk) -> laravel::Result<Created<CastVote>> {
    user.authorize(TalkPolicy::vote, &talk).await?;

    let already_voted = talk.votes().filter(TalkVote::user_id.eq(user.id)).exists().await?;

    if already_voted {
        invalid!(talk => "You have already voted for this talk.");
    }

    create!(TalkVote {
        talk: &talk,
        user: &user,
    })
    .await?;

    let votes = talk.votes().count().await?;

    Ok(Created(CastVote {
        talk_id: talk.id,
        user_id: user.id,
        votes,
    }))
}
