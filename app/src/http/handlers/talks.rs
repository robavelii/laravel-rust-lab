use laravel::db::Json as JsonColumn;
use laravel::http::NoContent;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::models::{Format, Level, Talk, TalkPolicy, User};

#[laravel::input(fills = Talk)]
#[validate(authorize(TalkPolicy::update, route("talk")))]
pub struct EditTalk {
    #[validate(required, max_length(255))]
    pub title: Sometimes<String>,
    #[validate(required, max_length(5000))]
    pub summary: Sometimes<String>,
    pub level: Sometimes<Level>,
    pub format: Sometimes<Format>,
    #[fill(skip)]
    #[validate(max_items(5), distinct, each(required, max_length(30)))]
    pub tags: Sometimes<Vec<String>>,
}

pub async fn show(Authenticated(user): Authenticated<User>, mut talk: Talk) -> laravel::Result<Json<Talk>> {
    user.authorize(TalkPolicy::view, &talk).await?;

    talk.load((Talk::speaker, Talk::conference)).await?;
    talk.load_count(Talk::reviews).await?;

    Ok(Json(talk))
}

pub async fn update(mut talk: Talk, Valid(input): Valid<EditTalk>) -> laravel::Result<Json<Talk>> {
    if let Some(tags) = input.tags.present() {
        let tags = JsonColumn(tags.clone());
        update!(talk { tags }).await?;
    }

    update!(talk { ..input }).await?;

    Ok(Json(talk))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, talk: Talk) -> laravel::Result<NoContent> {
    user.authorize(TalkPolicy::delete, &talk).await?;

    talk.delete().await?;

    Ok(NoContent)
}
