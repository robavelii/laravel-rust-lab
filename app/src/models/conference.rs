use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Date};

use crate::models::{Talk, User};

#[model(route_key = "slug")]
pub struct Conference {
    pub id: i64,
    pub organizer_id: i64,
    pub name: String,
    pub slug: String,
    pub starts_on: Date,
    pub cfp_closes_at: Timestamp,
    pub cfp_closed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organizer: BelongsTo<User>,
    #[has_many]
    pub talks: HasMany<Talk>,
}

impl Conference {
    pub fn is_cfp_open(&self) -> bool {
        self.cfp_closes_at > laravel::now().timestamp()
    }

    pub fn is_organized_by(&self, user: &User) -> bool {
        self.organizer_id == user.id
    }

    pub fn leaderboard_cache_key(conference_id: i64) -> String {
        format!("conferences.{conference_id}.leaderboard")
    }
}

pub struct ConferencePolicy;

#[policy]
impl ConferencePolicy {
    pub fn create(user: &User) -> bool {
        user.is_organizer()
    }

    pub fn update(user: &User, conference: &Conference) -> Access {
        if conference.is_organized_by(user) {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }

    pub fn view_dashboard(user: &User, conference: &Conference) -> Access {
        if conference.is_organized_by(user) {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }

    pub fn view_submissions(user: &User, conference: &Conference) -> bool {
        conference.is_organized_by(user) || user.is_reviewer()
    }

    pub fn submit_talk(_user: &User, conference: &Conference) -> Access {
        if conference.is_cfp_open() {
            Access::allow()
        } else {
            Access::deny("The call for papers is closed.")
        }
    }
}

#[factory(Conference)]
pub struct ConferenceFactory;

impl ConferenceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Conference> {
        create!(Conference {
            organizer: User::factory().organizer(),
            name: fake.company(),
            slug: fake.unique().slug(),
            starts_on: fake.future_date(180.days()),
            cfp_closes_at: fake.future(30.days()),
        })
    }

    pub fn cfp_closed(self) -> Self {
        self.state(|conference, _| conference.cfp_closes_at(laravel::now() - 1.days()))
    }
}
