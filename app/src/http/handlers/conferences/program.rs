use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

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
}

#[derive(Serialize)]
pub struct Speaker {
    id: i64,
    name: String,
    bio: Option<String>,
}

impl From<Talk> for ProgramTalk {
    fn from(talk: Talk) -> Self {
        let speaker = &*talk.speaker;

        Self {
            speaker: Speaker {
                id: speaker.id,
                name: speaker.name.clone(),
                bio: speaker.bio.clone(),
            },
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
    let talks = conference
        .talks()
        .filter(Talk::is_on_program())
        .with(Talk::speaker)
        .order_by(Talk::id.desc())
        .paginate(20)
        .await?
        .map(ProgramTalk::from);

    Ok(Json(talks))
}
