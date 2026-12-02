use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{PersonalAccessToken, Talk};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Speaker,
    Reviewer,
    Organizer,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    #[serde(skip)]
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[default]
    pub role: Role,
    pub bio: Option<String>,
    pub github_username: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many(foreign_key = "speaker_id")]
    pub talks: HasMany<Talk>,
    #[has_many]
    pub tokens: HasMany<PersonalAccessToken>,
}

impl User {
    pub fn is_reviewer(&self) -> bool {
        self.role == Role::Reviewer
    }

    pub fn is_organizer(&self) -> bool {
        self.role == Role::Organizer
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn reviewer(self) -> Self {
        self.state(|user, _| user.role(Role::Reviewer))
    }

    pub fn organizer(self) -> Self {
        self.state(|user, _| user.role(Role::Organizer))
    }
}
