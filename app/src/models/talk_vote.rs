use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Talk, User};

#[model]
pub struct TalkVote {
    pub id: i64,
    pub talk_id: i64,
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub talk: BelongsTo<Talk>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(TalkVote)]
pub struct TalkVoteFactory;

impl TalkVoteFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<TalkVote> {
        create!(TalkVote {
            talk: Talk::factory().accepted(),
            user: User::factory(),
        })
    }
}
