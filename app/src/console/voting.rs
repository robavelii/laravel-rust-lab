use laravel::console::{Console, command};
use laravel::prelude::*;

use crate::features;
use crate::models::Conference;

/// Turn public voting on or off for a conference, or show whether it's on.
#[command("podium:voting")]
pub async fn voting(
    /// The conference's slug.
    slug: String,
    /// Open public voting.
    #[arg(long, conflicts_with = "off")]
    on: bool,
    /// Close public voting.
    #[arg(long)]
    off: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(conference) = Conference::first_where(Conference::slug.eq(&slug)).await? else {
        console.error(format!("No conference has the slug `{slug}`."));
        return Ok(1);
    };

    if on {
        conference.features().activate(features::public_voting).await?;
    } else if off {
        conference.features().deactivate(features::public_voting).await?;
    }

    let state = if conference.features().active(features::public_voting).await? {
        "on"
    } else {
        "off"
    };

    console.success(format!("Public voting for {} is {state}.", conference.name));

    Ok(0)
}
