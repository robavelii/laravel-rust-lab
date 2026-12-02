use laravel::mail;
use laravel::prelude::*;
use laravel::queue::{self, Queueable, job};

use crate::mail::{DigestLine, OrganizerDigest};
use crate::models::{Conference, Role, Talk, TalkStatus, User};

/// The scheduler's entry point: one digest job per organizer...
pub async fn send_organizer_digests() -> laravel::Result<()> {
    let organizers = User::query()
        .filter(User::role.eq(Role::Organizer))
        .pluck(User::id)
        .await?;

    queue::bulk(
        organizers
            .into_iter()
            .map(|organizer_id| SendOrganizerDigest { organizer_id }),
    )
    .await?;

    Ok(())
}

#[derive(Queueable)]
pub struct SendOrganizerDigest {
    pub organizer_id: i64,
}

#[job(name = "organizers.digest", tries = 3, backoff = 1.minutes())]
impl SendOrganizerDigest {
    async fn handle(self) -> laravel::Result<()> {
        let organizer = User::find_or_fail(self.organizer_id).await?;

        let conferences = Conference::query()
            .filter(Conference::organizer_id.eq(organizer.id))
            .order_by(Conference::starts_on.asc())
            .get()
            .await?;

        if conferences.is_empty() {
            return Ok(());
        }

        let since = laravel::now() - 24.hours();
        let mut lines = Vec::with_capacity(conferences.len());

        for conference in conferences {
            let new_submissions = Talk::query()
                .filter(Talk::conference_id.eq(conference.id) & Talk::submitted_at.ge(since.timestamp()))
                .count()
                .await?;

            let awaiting_review = Talk::query()
                .filter(
                    Talk::conference_id.eq(conference.id)
                        & Talk::status.eq(TalkStatus::Submitted)
                        & Talk::review_count.eq(0),
                )
                .count()
                .await?;

            lines.push(DigestLine {
                conference_name: conference.name,
                new_submissions: new_submissions as i64,
                awaiting_review: awaiting_review as i64,
            });
        }

        mail::to(&organizer)
            .send(OrganizerDigest {
                organizer_name: organizer.name.clone(),
                lines,
            })
            .await?;

        Ok(())
    }
}
