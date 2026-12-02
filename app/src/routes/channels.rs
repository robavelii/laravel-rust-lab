use laravel::broadcast::Channels;
use laravel::prelude::*;

use crate::models::{Conference, User};

pub fn routes(channel: &mut Channels) {
    channel.private("conference.{conference}", conference);
}

/// Token clients can't use the web group's `/broadcasting/auth` (session + CSRF), so the API
/// serves the same channels behind its own guard...
pub fn api() -> Channels {
    let mut channels = Channels::default();
    routes(&mut channels);
    channels
}

// The channel carries the numeric id, while `Conference` binds by slug, so look it up by hand...
async fn conference(
    Params(conference_id): Params<i64>,
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<bool> {
    let Some(conference) = Conference::find(conference_id).await? else {
        return Ok(false);
    };

    Ok(conference.is_organized_by(&user) || user.is_reviewer())
}
