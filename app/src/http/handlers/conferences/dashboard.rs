use std::collections::BTreeMap;

use laravel::db;
use laravel::prelude::*;
use laravel::task;
use serde::Serialize;

use crate::models::{Conference, ConferencePolicy, User};

/// An organiser's overview of their CFP...
#[derive(Serialize)]
pub struct Dashboard {
    talks_by_status: BTreeMap<String, i64>,
    reviews: i64,
    average_score: Option<f64>,
    top_tags: Vec<TagCount>,
    submitted_last_24h: i64,
}

#[derive(Serialize, db::FromRow)]
pub struct TagCount {
    tag: String,
    talks: i64,
}

#[derive(db::FromRow)]
struct StatusCount {
    status: String,
    talks: i64,
}

#[derive(db::FromRow)]
struct ReviewStats {
    reviews: i64,
    average_score: Option<f64>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    conference: Conference,
) -> laravel::Result<Json<Dashboard>> {
    user.authorize(ConferencePolicy::view_dashboard, &conference).await?;

    let id = conference.id;
    let since = (laravel::now() - 24.hours()).timestamp();

    let (statuses, review_stats, top_tags, submitted_last_24h) = task::try_join!(
        db::query!("SELECT status, count(*) AS talks FROM talks WHERE conference_id = {id} GROUP BY status")
            .select_as::<StatusCount>(),
        db::query!(
            "SELECT count(*) AS reviews, avg(reviews.score)::float8 AS average_score
             FROM reviews JOIN talks ON talks.id = reviews.talk_id
             WHERE talks.conference_id = {id}"
        )
        .select_one_as::<ReviewStats>(),
        db::query!(
            "SELECT tag, count(*) AS talks
             FROM talks, jsonb_array_elements_text(talks.tags) AS tag
             WHERE talks.conference_id = {id}
             GROUP BY tag ORDER BY talks DESC, tag LIMIT 10"
        )
        .select_as::<TagCount>(),
        db::query!("SELECT count(*) FROM talks WHERE conference_id = {id} AND submitted_at >= {since}").scalar::<i64>(),
    )?;

    let review_stats = review_stats.unwrap_or(ReviewStats {
        reviews: 0,
        average_score: None,
    });

    Ok(Json(Dashboard {
        talks_by_status: statuses.into_iter().map(|row| (row.status, row.talks)).collect(),
        reviews: review_stats.reviews,
        average_score: review_stats.average_score,
        top_tags,
        submitted_last_24h: submitted_last_24h.unwrap_or(0),
    }))
}
