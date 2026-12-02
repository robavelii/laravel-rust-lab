use laravel::hash::Password;
use laravel::http::Created;
use laravel::model::create;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::me::Profile;
use crate::models::{PersonalAccessToken, User};

#[laravel::input]
#[validate(anyone)]
pub struct Registration {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
    #[validate(required, max_length(100))]
    device_name: String,
}

#[derive(Serialize)]
pub struct Registered {
    user: Profile,
    token: String,
}

pub async fn store(Valid(form): Valid<Registration>) -> laravel::Result<Created<Registered>> {
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    let (_, token) = PersonalAccessToken::issue(&user, &form.device_name).await?;

    Ok(Created(Registered {
        user: user.into(),
        token,
    }))
}
