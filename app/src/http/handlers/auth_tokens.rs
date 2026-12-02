use laravel::hash::{self, Password};
use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;

use crate::models::{PersonalAccessToken, User};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[validate(required, max_length(100))]
    device_name: String,
}

#[derive(Serialize)]
pub struct IssuedToken {
    token: String,
}

pub async fn store(login: ValidRequest<Login>) -> laravel::Result<Created<IssuedToken>> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(user) = verified_user(&login.email, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "These credentials do not match our records.");
    };

    rate_limit::clear(&key).await?;

    let (_, token) = PersonalAccessToken::issue(&user, &login.device_name).await?;

    Ok(Created(IssuedToken { token }))
}

pub async fn destroy(request: Request) -> laravel::Result<NoContent> {
    if let Some(token) = request.bearer_token() {
        PersonalAccessToken::query()
            .filter(PersonalAccessToken::token_hash.eq(PersonalAccessToken::hash(token)))
            .delete()
            .await?;
    }

    Ok(NoContent)
}

// Auth::validate needs a session or request guard, which this guest API route has neither of...
async fn verified_user(email: &str, password: &Password) -> laravel::Result<Option<User>> {
    let Some(user) = User::first_where(User::email.eq(email)).await? else {
        // Hash anyway so a missing account takes as long to fail as a wrong password...
        hash::make(password).await?;
        return Ok(None);
    };

    Ok(hash::check(password, &user.password).await.then_some(user))
}
