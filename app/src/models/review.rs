use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Talk, User};

#[model]
pub struct Review {
    pub id: i64,
    pub talk_id: i64,
    pub reviewer_id: i64,
    pub score: i16,
    pub comment: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub talk: BelongsTo<Talk>,
    #[belongs_to]
    pub reviewer: BelongsTo<User>,
}

#[factory(Review)]
pub struct ReviewFactory;

impl ReviewFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Review> {
        let score = fake.number(1..=5) as i16;

        create!(Review {
            talk: Talk::factory().submitted(),
            reviewer: User::factory().reviewer(),
            score,
            comment: fake.sentence(),
        })
    }
}
