use laravel::pagination::Paginator;
use laravel::prelude::*;

use crate::models::{Talk, User};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Paginator<Talk>>> {
    let talks = user
        .talks()
        .with(Talk::conference)
        .order_by(Talk::id.desc())
        .paginate(20)
        .await?;

    Ok(Json(talks))
}
