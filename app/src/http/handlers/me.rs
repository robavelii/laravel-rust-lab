use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;

use crate::jobs::FetchGitHubAvatar;
use crate::models::{Role, User};

/// The signed-in user's own view of their account, the only place their email is exposed.
#[derive(Serialize)]
pub struct Profile {
    id: i64,
    name: String,
    email: String,
    role: Role,
    bio: Option<String>,
    github_username: Option<String>,
    avatar_url: Option<String>,
}

impl From<User> for Profile {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            name: user.name,
            email: user.email,
            role: user.role,
            bio: user.bio,
            github_username: user.github_username,
            avatar_url: user.avatar_url,
        }
    }
}

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct EditProfile {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    #[validate(max_length(1000))]
    pub bio: Sometimes<Option<String>>,
    /// GitHub's own rule: 1-39 letters, digits or single inner hyphens...
    #[validate(max_length(39), regex(r"\A[A-Za-z0-9](?:-?[A-Za-z0-9])*\z"))]
    pub github_username: Sometimes<Option<String>>,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> Json<Profile> {
    Json(user.into())
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<EditProfile>,
) -> laravel::Result<Json<Profile>> {
    let github_changed = input
        .github_username
        .present()
        .is_some_and(|username| *username != user.github_username);

    update!(user { ..input }).await?;

    if github_changed {
        update!(user {
            avatar_url: None::<String>
        })
        .await?;

        if let Some(username) = user.github_username.clone() {
            FetchGitHubAvatar {
                user_id: user.id,
                username,
            }
            .dispatch()
            .await?;
        }
    }

    Ok(Json(user.into()))
}
