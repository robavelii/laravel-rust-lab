use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use crate::features;
use crate::models::{Conference, Format, Level, Talk};

/// The public face of a talk: no review data, no internal timestamps...
#[derive(Serialize)]
pub struct ProgramTalk {
    id: i64,
    title: String,
    summary: String,
    level: Level,
    format: Format,
    tags: Vec<String>,
    speaker: Speaker,
    /// Only while public voting is on, so the benchmark's programme shape stays fixed otherwise...
    #[serde(skip_serializing_if = "Option::is_none")]
    votes: Option<u64>,
}

#[derive(Serialize)]
pub struct Speaker {
    id: i64,
    name: String,
    bio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    avatar_url: Option<String>,
}

impl ProgramTalk {
    fn new(talk: Talk, with_votes: bool) -> Self {
        let speaker = &*talk.speaker;

        Self {
            speaker: Speaker {
                id: speaker.id,
                name: speaker.name.clone(),
                bio: speaker.bio.clone(),
                avatar_url: speaker.avatar_url.clone(),
            },
            votes: with_votes.then(|| talk.votes.count()),
            id: talk.id,
            title: talk.title,
            summary: talk.summary,
            level: talk.level,
            format: talk.format,
            tags: talk.tags.0,
        }
    }
}

/// The public programme: accepted and confirmed talks only, safe for anonymous visitors.
pub async fn index(conference: Conference) -> laravel::Result<Json<Paginator<ProgramTalk>>> {
    let voting = conference.features().active(features::public_voting).await?;

    let mut talks = conference
        .talks()
        .filter(Talk::is_on_program())
        .with(Talk::speaker)
        .order_by(Talk::id.desc());

    if voting {
        talks = talks.with_count(Talk::votes);
    }

    let talks = talks.paginate(20).await?.map(|talk| ProgramTalk::new(talk, voting));

    Ok(Json(talks))
}
