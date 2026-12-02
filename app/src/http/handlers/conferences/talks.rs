use laravel::db::Json as JsonColumn;
use laravel::http::Created;
use laravel::model::create;
use laravel::pagination::Paginator;
use laravel::prelude::*;

use crate::models::{Conference, ConferencePolicy, Format, Level, Talk, TalkStatus, User};

#[laravel::query]
pub struct SubmissionFilters {
    pub status: Option<TalkStatus>,
    pub level: Option<Level>,
    pub format: Option<Format>,
    pub q: Option<String>,
}

#[laravel::input(fills = Talk)]
#[validate(authorize(ConferencePolicy::submit_talk, route("conference")))]
pub struct NewTalk {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(required, max_length(5000))]
    pub summary: String,
    pub level: Level,
    pub format: Format,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(5), distinct, each(required, max_length(30)))]
    pub tags: Vec<String>,
}

/// Every submission for the conference, for its organizer and the reviewers.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    conference: Conference,
    Query(filters): Query<SubmissionFilters>,
) -> laravel::Result<Json<Paginator<Talk>>> {
    user.authorize(ConferencePolicy::view_submissions, &conference).await?;

    let mut talks = conference.talks().with(Talk::speaker).with_count(Talk::reviews);

    if let Some(status) = filters.status {
        talks = talks.filter(Talk::status.eq(status));
    }
    if let Some(level) = filters.level {
        talks = talks.filter(Talk::level.eq(level));
    }
    if let Some(format) = filters.format {
        talks = talks.filter(Talk::format.eq(format));
    }
    if let Some(q) = filters.q.as_deref() {
        talks = talks.filter(Talk::title.contains(q) | Talk::summary.contains(q));
    }

    Ok(Json(talks.order_by(Talk::id.desc()).paginate(20).await?))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    conference: Conference,
    Valid(input): Valid<NewTalk>,
) -> laravel::Result<Created<Talk>> {
    let tags = JsonColumn(input.tags.clone());

    let talk = create!(Talk {
        conference: &conference,
        speaker: &user,
        tags,
        ..input
    })
    .await?;

    Ok(Created(talk))
}
