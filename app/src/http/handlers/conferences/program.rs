use laravel::pagination::Paginator;
use laravel::prelude::*;

use crate::models::{Conference, Talk, TalkStatus};

/// The public programme: accepted talks only, safe for anonymous visitors.
pub async fn index(conference: Conference) -> laravel::Result<Json<Paginator<Talk>>> {
    let talks = conference
        .talks()
        .filter(Talk::status.eq(TalkStatus::Accepted))
        .with(Talk::speaker)
        .order_by(Talk::id.desc())
        .paginate(20)
        .await?;

    Ok(Json(talks))
}
