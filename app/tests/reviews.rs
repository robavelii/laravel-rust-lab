use app::models::{Conference, Review, Talk, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn reviewers_can_score_a_submitted_talk_once(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    let reviewer = User::factory().reviewer().create().await?;
    let url = format!("/api/v1/talks/{}/reviews", talk.id);

    app.post(&url)
        .acting_as(&reviewer)
        .json(json!({ "score": 4, "comment": "Strong outline." }))
        .await
        .assert_created()
        .assert_json(json!({ "talk_id": talk.id, "reviewer_id": reviewer.id, "score": 4 }));

    app.post(&url)
        .acting_as(&reviewer)
        .json(json!({ "score": 5 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["score"]);

    Ok(())
}

#[laravel::test]
async fn scores_must_be_between_one_and_five(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    let reviewer = User::factory().reviewer().create().await?;

    app.post(format!("/api/v1/talks/{}/reviews", talk.id))
        .acting_as(&reviewer)
        .json(json!({ "score": 9 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["score"]);

    Ok(())
}

#[laravel::test]
async fn only_reviewers_can_review_and_never_drafts(app: Application) -> laravel::Result<()> {
    let draft = Talk::factory().create().await?;
    let submitted = Talk::factory().submitted().create().await?;
    let reviewer = User::factory().reviewer().create().await?;
    let speaker = User::factory().create().await?;

    app.post(format!("/api/v1/talks/{}/reviews", submitted.id))
        .acting_as(&speaker)
        .json(json!({ "score": 3 }))
        .await
        .assert_forbidden();

    app.post(format!("/api/v1/talks/{}/reviews", draft.id))
        .acting_as(&reviewer)
        .json(json!({ "score": 3 }))
        .await
        .assert_forbidden();

    app.assert_database_count("reviews", 0).await;

    Ok(())
}

#[laravel::test]
async fn reviews_are_visible_to_reviewers_and_the_organizer_only(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = Talk::factory().submitted().recycle(&conference).create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let reviewer = User::factory().reviewer().create().await?;

    create!(Review::factory() { score: 5 })
        .recycle(&talk)
        .recycle(&reviewer)
        .await?;

    let url = format!("/api/v1/talks/{}/reviews", talk.id);

    app.get(&url)
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_json_count(1);
    app.get(&url)
        .acting_as(&organizer)
        .await
        .assert_ok()
        .assert_json_path("0.score", 5);
    app.get(&url).acting_as(&speaker).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn simultaneous_reviews_by_one_reviewer_land_once(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    let reviewer = User::factory().reviewer().create().await?;
    let url = format!("/api/v1/talks/{}/reviews", talk.id);

    let review = |score: i16| app.post(&url).acting_as(&reviewer).json(json!({ "score": score }));
    let (first, second) = tokio::join!(review(4), review(5));
    let mut codes = [first.status().as_u16(), second.status().as_u16()];
    codes.sort();

    assert_eq!(codes, [201, 422]);
    app.assert_database_count("reviews", 1).await;

    Ok(())
}
