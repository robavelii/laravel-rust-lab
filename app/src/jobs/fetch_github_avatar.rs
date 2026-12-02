use laravel::http::client::{self, Backoff, Error};
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde::Deserialize;

use crate::config::services::GitHub;
use crate::models::User;

/// Looks up a speaker's GitHub profile and keeps its avatar...
#[derive(Queueable)]
pub struct FetchGitHubAvatar {
    pub user_id: i64,
    pub username: String,
}

#[derive(Deserialize)]
struct GitHubUser {
    avatar_url: String,
}

#[job(name = "users.fetch_github_avatar", tries = 3, backoff = [30.seconds(), 5.minutes()])]
impl FetchGitHubAvatar {
    async fn handle(self) -> laravel::Result<()> {
        let Some(mut user) = User::find(self.user_id).await? else {
            return Ok(());
        };

        // The username may have changed again since this job was queued...
        if user.github_username.as_deref() != Some(self.username.as_str()) {
            return Ok(());
        }

        let avatar_url = match fetch_profile(&self.username).await {
            Ok(profile) => Some(profile.avatar_url),
            Err(Error::Status(response)) if response.status() == 404 => None,
            Err(error) => return Err(error.into()),
        };

        update!(user { avatar_url }).await?;

        Ok(())
    }
}

async fn fetch_profile(username: &str) -> Result<GitHubUser, Error> {
    let config = laravel::config();
    let github = config.section::<GitHub>();

    let mut request = client::get("{+api}/users/{username}")
        .url_parameters([("api", github.api_url.as_str()), ("username", username)])
        .accept("application/vnd.github+json")
        .header("user-agent", "podium")
        .timeout(5.seconds())
        .retry(3, Backoff::exponential(200.milliseconds()))
        .retry_when(|error, _attempt| match error {
            Error::Connection(_) => true,
            Error::Status(response) => response.server_error(),
            _ => false,
        })
        .total_timeout(15.seconds())
        .ensure_successful();

    if let Some(token) = &github.token {
        request = request.token(token);
    }

    request.await?.json()
}
