use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Role, User};

/// The signed-in user's own view of their account, the only place their email is exposed.
#[derive(Serialize)]
pub struct Profile {
    id: i64,
    name: String,
    email: String,
    role: Role,
    bio: Option<String>,
}

impl From<User> for Profile {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            name: user.name,
            email: user.email,
            role: user.role,
            bio: user.bio,
        }
    }
}

pub async fn show(Authenticated(user): Authenticated<User>) -> Json<Profile> {
    Json(user.into())
}
