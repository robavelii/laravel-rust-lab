use app::models::{Conference, Talk, TalkStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn new_talk() -> serde_json::Value {
    json!({
        "title": "Zero-cost async in practice",
        "summary": "What the compiler does with your futures.",
        "level": "intermediate",
        "format": "talk",
        "tags": ["rust", "async"],
    })
}

#[laravel::test]
async fn speakers_can_draft_a_talk_while_the_cfp_is_open(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    let conference = Conference::factory().create().await?;

    app.post(format!("/api/v1/conferences/{}/talks", conference.slug))
        .acting_as(&speaker)
        .json(new_talk())
        .await
        .assert_created()
        .assert_json(json!({
            "speaker_id": speaker.id,
            "conference_id": conference.id,
            "status": "draft",
            "tags": ["rust", "async"],
        }));

    Ok(())
}

#[laravel::test]
async fn talks_cannot_be_drafted_after_the_cfp_closes(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    let conference = Conference::factory().cfp_closed().create().await?;

    app.post(format!("/api/v1/conferences/{}/talks", conference.slug))
        .acting_as(&speaker)
        .json(new_talk())
        .await
        .assert_forbidden();

    app.assert_database_count("talks", 0).await;

    Ok(())
}

#[laravel::test]
async fn talk_input_is_validated(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    let conference = Conference::factory().create().await?;

    app.post(format!("/api/v1/conferences/{}/talks", conference.slug))
        .acting_as(&speaker)
        .json(json!({ "title": "", "summary": "x", "level": "expert", "format": "talk", "tags": ["a", "a"] }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["title", "level", "tags"]);

    Ok(())
}

#[laravel::test]
async fn speakers_can_edit_only_the_fields_they_send(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;

    app.patch(format!("/api/v1/talks/{}", talk.id))
        .acting_as(&speaker)
        .json(json!({ "title": "A better title", "tags": ["one"] }))
        .await
        .assert_ok()
        .assert_json(json!({ "title": "A better title", "summary": talk.summary, "tags": ["one"] }));

    Ok(())
}

#[laravel::test]
async fn other_speakers_cannot_see_or_touch_a_talk(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().create().await?;
    let stranger = User::factory().create().await?;
    let url = format!("/api/v1/talks/{}", talk.id);

    app.get(&url).acting_as(&stranger).await.assert_not_found();
    app.patch(&url)
        .acting_as(&stranger)
        .json(json!({ "title": "Mine now" }))
        .await
        .assert_not_found();
    app.delete(&url).acting_as(&stranger).await.assert_not_found();

    app.assert_model_exists(&talk).await;

    Ok(())
}

#[laravel::test]
async fn submitting_and_withdrawing_moves_the_talk_through_its_states(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let url = format!("/api/v1/talks/{}/submission", talk.id);

    app.post(&url)
        .acting_as(&speaker)
        .await
        .assert_ok()
        .assert_json(json!({ "status": "submitted" }));

    app.post(&url).acting_as(&speaker).await.assert_forbidden();

    app.delete(&url)
        .acting_as(&speaker)
        .await
        .assert_ok()
        .assert_json(json!({ "status": "withdrawn" }));

    app.patch(format!("/api/v1/talks/{}", talk.id))
        .acting_as(&speaker)
        .json(json!({ "title": "Too late" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_draft_cannot_be_submitted_after_the_cfp_closes(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().cfp_closed().create().await?;
    let talk = Talk::factory().recycle(&conference).create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;

    app.post(format!("/api/v1/talks/{}/submission", talk.id))
        .acting_as(&speaker)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn only_drafts_can_be_deleted(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    let draft = Talk::factory().recycle(&speaker).create().await?;
    let submitted = Talk::factory().submitted().recycle(&speaker).create().await?;

    app.delete(format!("/api/v1/talks/{}", submitted.id))
        .acting_as(&speaker)
        .await
        .assert_forbidden();

    app.delete(format!("/api/v1/talks/{}", draft.id))
        .acting_as(&speaker)
        .await
        .assert_no_content();

    app.assert_model_missing(&draft).await;

    Ok(())
}

#[laravel::test]
async fn organizers_and_reviewers_see_filtered_submissions(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let reviewer = User::factory().reviewer().create().await?;
    let speaker = User::factory().create().await?;

    Talk::factory().count(2).recycle(&conference).create().await?;
    Talk::factory()
        .submitted()
        .count(3)
        .recycle(&conference)
        .create()
        .await?;

    let url = format!("/api/v1/conferences/{}/talks?status=submitted", conference.slug);

    app.get(&url)
        .acting_as(&organizer)
        .await
        .assert_ok()
        .assert_json_path("total", 3);
    app.get(&url)
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_json_path("total", 3);
    app.get(&url).acting_as(&speaker).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_public_program_lists_only_accepted_talks_without_private_fields(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;

    Talk::factory()
        .accepted()
        .count(2)
        .recycle(&conference)
        .create()
        .await?;
    Talk::factory()
        .submitted()
        .count(3)
        .recycle(&conference)
        .create()
        .await?;
    create!(Talk::factory() { status: TalkStatus::Rejected })
        .recycle(&conference)
        .await?;

    app.get(format!("/api/v1/conferences/{}/program", conference.slug))
        .await
        .assert_ok()
        .assert_json_path("total", 2)
        .assert_json_missing_path("data.0.status")
        .assert_json_missing_path("data.0.review_count")
        .assert_json_missing_path("data.0.score_total")
        .assert_json_missing_path("data.0.speaker.role")
        .assert_json(json!({ "data": [{ "speaker": {} }] }))
        .assert_json_missing_path("data.0.speaker.email");

    Ok(())
}

#[laravel::test]
async fn speakers_list_their_own_talks(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    Talk::factory().count(2).recycle(&speaker).create().await?;
    Talk::factory().count(4).create().await?;

    app.get("/api/v1/me/talks")
        .acting_as(&speaker)
        .await
        .assert_ok()
        .assert_json_path("total", 2);

    Ok(())
}
