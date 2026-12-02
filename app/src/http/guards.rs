use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::prelude::*;

use crate::models::{PersonalAccessToken, User};

#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        let Some(token) = PersonalAccessToken::query()
            .with(PersonalAccessToken::user)
            .filter(PersonalAccessToken::token_hash.eq(PersonalAccessToken::hash(token)))
            .first()
            .await?
        else {
            return Ok(None);
        };

        Ok(Some((*token.user).clone()))
    }
}
