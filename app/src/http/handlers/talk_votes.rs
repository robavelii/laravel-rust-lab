use laravel::db;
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

    // The unique (talk_id, user_id) index decides, so two simultaneous votes can't both count...
    match create!(TalkVote {
        talk: &talk,
        user: &user,
    })
    .await
    {
        Ok(_) => {}
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(talk => "You have already voted for this talk.")
        }
        Err(error) => return Err(error),
    }

    let votes = talk.votes().count().await?;

    Ok(Created(CastVote {
        talk_id: talk.id,
        user_id: user.id,
        votes,
    }))
}
