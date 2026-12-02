pub mod dashboard;
pub mod leaderboard;
pub mod program;
pub mod talks;

use laravel::http::Created;
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Date};
use laravel::validation::Sometimes;

use crate::models::{Conference, ConferencePolicy, User};

#[laravel::input(fills = Conference)]
#[validate(authorize(ConferencePolicy::create))]
pub struct NewConference {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, alpha_dash, max_length(100), unique(Conference::slug))]
    pub slug: String,
    #[validate(required)]
    pub starts_on: Date,
    #[validate(required)]
    pub cfp_closes_at: Timestamp,
}

#[laravel::input(fills = Conference)]
#[validate(authorize(ConferencePolicy::update, route("conference")))]
pub struct EditConference {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    #[validate(required)]
    pub starts_on: Sometimes<Date>,
    #[validate(required)]
    pub cfp_closes_at: Sometimes<Timestamp>,
}

pub async fn index() -> laravel::Result<Json<Paginator<Conference>>> {
    let conferences = Conference::query()
        .order_by(Conference::starts_on.asc())
        .order_by(Conference::id.asc())
        .paginate(20)
        .await?;

    Ok(Json(conferences))
}

pub async fn show(conference: Conference) -> Json<Conference> {
    Json(conference)
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewConference>,
) -> laravel::Result<Created<Conference>> {
    let conference = create!(Conference {
        organizer: &user,
        ..input
    })
    .await?;

    Ok(Created(conference))
}

pub async fn update(
    mut conference: Conference,
    Valid(input): Valid<EditConference>,
) -> laravel::Result<Json<Conference>> {
    update!(conference { ..input }).await?;

    Ok(Json(conference))
}
