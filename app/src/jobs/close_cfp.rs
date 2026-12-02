use laravel::mail;
use laravel::model::update;
use laravel::queue::{self, Batch, Queueable, callback, job};

use crate::mail::CfpClosedSummary;
use crate::models::{Conference, Talk, TalkStatus, User};

/// Closes a conference's CFP: mark it closed, then withdraw leftover drafts in a batch,
/// and tell the organizer once the batch finishes.
pub async fn close_cfp(conference: &Conference) -> laravel::Result<()> {
    queue::chain((
        MarkCfpClosed {
            conference_id: conference.id,
        },
        ExpireDrafts {
            conference_id: conference.id,
        },
    ))
    .await?;

    Ok(())
}

/// The scheduler's entry point: close every CFP whose deadline has passed...
pub async fn close_expired_cfps() -> laravel::Result<()> {
    let due = Conference::query()
        .filter(Conference::cfp_closes_at.is_past() & Conference::cfp_closed_at.is_null())
        .get()
        .await?;

    for conference in &due {
        close_cfp(conference).await?;
    }

    Ok(())
}

#[derive(Queueable)]
pub struct MarkCfpClosed {
    pub conference_id: i64,
}

#[job(name = "cfp.mark_closed", tries = 3)]
impl MarkCfpClosed {
    async fn handle(self) -> laravel::Result<()> {
        let mut conference = Conference::find_or_fail(self.conference_id).await?;

        if conference.cfp_closed_at.is_none() {
            update!(conference {
                cfp_closed_at: laravel::now()
            })
            .await?;
        }

        Ok(())
    }
}

#[derive(Queueable)]
pub struct ExpireDrafts {
    pub conference_id: i64,
}

#[job(name = "cfp.expire_drafts", tries = 3)]
impl ExpireDrafts {
    async fn handle(self) -> laravel::Result<()> {
        let drafts = Talk::query()
            .filter(Talk::conference_id.eq(self.conference_id) & Talk::status.eq(TalkStatus::Draft))
            .pluck(Talk::id)
            .await?;

        if drafts.is_empty() {
            return send_summary(self.conference_id, 0).await;
        }

        queue::batch(drafts.into_iter().map(|talk_id| ExpireDraft { talk_id }))
            .name(format!("Expire drafts for conference {}", self.conference_id))
            .allow_failures()
            .then(CfpClosed {
                conference_id: self.conference_id,
            })
            .await?;

        Ok(())
    }
}

#[derive(Queueable)]
pub struct ExpireDraft {
    pub talk_id: i64,
}

#[job(name = "cfp.expire_draft", tries = 3)]
impl ExpireDraft {
    async fn handle(self) -> laravel::Result<()> {
        let Some(mut talk) = Talk::find(self.talk_id).await? else {
            return Ok(());
        };

        if talk.status == TalkStatus::Draft {
            update!(talk {
                status: TalkStatus::Withdrawn
            })
            .await?;
        }

        Ok(())
    }
}

#[derive(Queueable)]
pub struct CfpClosed {
    pub conference_id: i64,
}

#[callback]
impl CfpClosed {
    async fn then(self, batch: &Batch) -> laravel::Result<()> {
        let expired = batch.total_jobs().saturating_sub(batch.failed_jobs());

        send_summary(self.conference_id, expired).await
    }
}

async fn send_summary(conference_id: i64, expired_drafts: u64) -> laravel::Result<()> {
    let conference = Conference::query()
        .with(Conference::organizer)
        .find_or_fail(conference_id)
        .await?;

    let submitted = Talk::query()
        .filter(Talk::conference_id.eq(conference_id) & Talk::status.eq(TalkStatus::Submitted))
        .count()
        .await?;

    let organizer: &User = &conference.organizer;

    mail::to(organizer)
        .send(CfpClosedSummary {
            organizer_name: organizer.name.clone(),
            conference_name: conference.name.clone(),
            expired_drafts,
            submitted: submitted as u64,
        })
        .await?;

    Ok(())
}
