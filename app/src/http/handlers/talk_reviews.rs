use laravel::db;
use laravel::http::Created;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::events::ReviewAdded;
use crate::models::{Review, Talk, TalkPolicy, User};

#[laravel::input(fills = Review)]
#[validate(authorize(TalkPolicy::review, route("talk")))]
pub struct NewReview {
    #[validate(required, between(1, 5))]
    pub score: i16,
    #[validate(max_length(2000))]
    pub comment: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>, talk: Talk) -> laravel::Result<Json<Vec<Review>>> {
    if !user.can(TalkPolicy::view_reviews, &talk).await? {
        return Err(laravel::abort(404));
    }

    let reviews = talk
        .reviews()
        .with(Review::reviewer)
        .order_by(Review::id.asc())
        .get()
        .await?;

    Ok(Json(reviews))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    talk: Talk,
    Valid(input): Valid<NewReview>,
) -> laravel::Result<Created<Review>> {
    // The unique (talk_id, reviewer_id) index decides, so two simultaneous reviews can't both win...
    let review = match create!(Review {
        talk: &talk,
        reviewer: &user,
        ..input
    })
    .await
    {
        Ok(review) => review,
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(score => "You have already reviewed this talk.")
        }
        Err(error) => return Err(error),
    };

    ReviewAdded {
        review_id: review.id,
        talk_id: talk.id,
    }
    .dispatch()
    .await?;

    Ok(Created(review))
}
