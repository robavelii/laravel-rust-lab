use app::jobs::{
    CfpClosed, ExpireDraft, ExpireDrafts, MarkCfpClosed, RecalculateTalkScore, SendOrganizerDigest, close_cfp,
    close_expired_cfps,
};
use app::mail::{CfpClosedSummary, OrganizerDigest};
use app::models::{Conference, Review, Talk, TalkStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, queue};

#[laravel::test]
async fn scores_are_recalculated_from_the_reviews(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    create!(Review::factory() { score: 5 }).recycle(&talk).await?;
    create!(Review::factory() { score: 2 }).recycle(&talk).await?;

    app.job(RecalculateTalkScore { talk_id: talk.id })
        .await
        .assert_succeeded();

    let talk = Talk::find_or_fail(talk.id).await?;
    assert_eq!((talk.review_count, talk.score_total), (2, 7));
    assert_eq!(talk.average_score(), Some(3.5));

    Ok(())
}

#[laravel::test]
async fn closing_a_cfp_chains_marking_and_expiring(_app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let queue = queue::fake();

    close_cfp(&conference).await?;

    queue.assert_chained::<(MarkCfpClosed, ExpireDrafts)>();

    Ok(())
}

#[laravel::test]
async fn only_overdue_cfps_are_closed_by_the_scheduler(_app: Application) -> laravel::Result<()> {
    let overdue = Conference::factory().cfp_closed().create().await?;
    Conference::factory().create().await?;
    let queue = queue::fake();

    close_expired_cfps().await?;

    queue.assert_pushed_times::<MarkCfpClosed>(1);
    queue.assert_pushed_where::<MarkCfpClosed>(|job| job.conference_id == overdue.id);

    Ok(())
}

#[laravel::test]
async fn leftover_drafts_are_expired_in_a_batch(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().cfp_closed().create().await?;
    Talk::factory().count(3).recycle(&conference).create().await?;
    Talk::factory().submitted().recycle(&conference).create().await?;
    let queue = queue::fake();

    app.job(ExpireDrafts {
        conference_id: conference.id,
    })
    .await
    .assert_succeeded();

    queue.assert_batched(|batch| {
        batch.jobs().len() == 3
            && batch.allows_failures()
            && batch.name().is_some_and(|name| name.contains("Expire drafts"))
    });

    Ok(())
}

#[laravel::test]
async fn expiring_a_draft_withdraws_it_but_leaves_other_talks(app: Application) -> laravel::Result<()> {
    let draft = Talk::factory().create().await?;
    let submitted = Talk::factory().submitted().create().await?;

    app.job(ExpireDraft { talk_id: draft.id }).await.assert_succeeded();
    app.job(ExpireDraft { talk_id: submitted.id }).await.assert_succeeded();

    assert_eq!(Talk::find_or_fail(draft.id).await?.status, TalkStatus::Withdrawn);
    assert_eq!(Talk::find_or_fail(submitted.id).await?.status, TalkStatus::Submitted);

    Ok(())
}

#[laravel::test]
async fn the_organizer_hears_when_the_cfp_closes(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().cfp_closed().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    Talk::factory()
        .submitted()
        .count(2)
        .recycle(&conference)
        .create()
        .await?;
    let mail = mail::fake();

    app.callback(CfpClosed {
        conference_id: conference.id,
    })
    .total_jobs(3)
    .then()
    .await?;

    mail.assert_sent_where::<CfpClosedSummary>(|sent| {
        sent.has_to(&organizer.email) && sent.mailable().expired_drafts == 3 && sent.mailable().submitted == 2
    });

    Ok(())
}

#[laravel::test]
async fn a_cfp_with_no_drafts_reports_straight_away(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().cfp_closed().create().await?;
    let queue = queue::fake();
    let mail = mail::fake();

    app.job(ExpireDrafts {
        conference_id: conference.id,
    })
    .await
    .assert_succeeded();

    queue.assert_nothing_batched();
    mail.assert_sent_where::<CfpClosedSummary>(|sent| sent.mailable().expired_drafts == 0);

    Ok(())
}

#[laravel::test]
async fn organizers_get_a_digest_of_their_conferences(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    Talk::factory()
        .submitted()
        .count(2)
        .recycle(&conference)
        .create()
        .await?;
    let mail = mail::fake();

    app.job(SendOrganizerDigest {
        organizer_id: organizer.id,
    })
    .await
    .assert_succeeded();

    mail.assert_sent_where::<OrganizerDigest>(|sent| {
        let line = &sent.mailable().lines[0];
        sent.has_to(&organizer.email) && line.new_submissions == 2 && line.awaiting_review == 2
    });

    Ok(())
}
