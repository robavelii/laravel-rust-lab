use laravel::console::{Console, command};

use crate::jobs;
use crate::models::Conference;

/// Close a conference's call for papers now, withdrawing leftover drafts.
#[command("podium:close-cfp")]
pub async fn close_cfp(
    /// The conference's slug.
    slug: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(conference) = Conference::first_where(Conference::slug.eq(&slug)).await? else {
        console.error(format!("No conference has the slug `{slug}`."));
        return Ok(1);
    };

    if conference.cfp_closed_at.is_some() {
        console.warn(format!("The CFP for {} is already closed.", conference.name));
        return Ok(0);
    }

    jobs::close_cfp(&conference).await?;

    console.success(format!("Closing the CFP for {}.", conference.name));

    Ok(0)
}
