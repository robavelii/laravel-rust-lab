use app::features;
use app::models::{Conference, Talk, TalkVote, User};
use laravel::feature;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_cannot_vote(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    feature::fake(features::public_voting, true);

    app.post(format!("/api/v1/talks/{}/votes", talk.id))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn voting_is_hidden_while_the_flag_is_off(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let user = User::factory().create().await?;

    app.post(format!("/api/v1/talks/{}/votes", talk.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.assert_database_count("talk_votes", 0).await;

    Ok(())
}

#[laravel::test]
async fn signed_in_users_can_upvote_a_programme_talk_once(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let user = User::factory().create().await?;
    let url = format!("/api/v1/talks/{}/votes", talk.id);
    feature::fake(features::public_voting, true);

    app.post(&url)
        .acting_as(&user)
        .await
        .assert_created()
        .assert_json(json!({ "talk_id": talk.id, "user_id": user.id, "votes": 1 }));

    app.post(&url)
        .acting_as(&user)
        .await
        .assert_unprocessable()
        .assert_invalid(&["talk"]);

    app.assert_database_count("talk_votes", 1).await;

    Ok(())
}

#[laravel::test]
async fn only_programme_talks_take_votes(app: Application) -> laravel::Result<()> {
    let submitted = Talk::factory().submitted().create().await?;
    let user = User::factory().create().await?;
    feature::fake(features::public_voting, true);

    app.post(format!("/api/v1/talks/{}/votes", submitted.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_programme_shows_votes_only_while_voting_is_on(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let talk = Talk::factory().accepted().recycle(&conference).create().await?;
    TalkVote::factory().count(2).recycle(&talk).create().await?;
    let url = format!("/api/v1/conferences/{}/program", conference.slug);

    app.get(&url)
        .await
        .assert_ok()
        .assert_json_path("data.0.id", talk.id)
        .assert_json_missing_path("data.0.votes")
        .assert_json_missing_path("data.0.speaker.avatar_url");

    app.command(&format!("podium:voting {} --on", conference.slug))
        .await
        .assert_successful()
        .assert_error_output_contains("is on");

    app.get(&url).await.assert_ok().assert_json_path("data.0.votes", 2);

    app.command(&format!("podium:voting {} --off", conference.slug))
        .await
        .assert_successful()
        .assert_error_output_contains("is off");

    app.get(&url).await.assert_ok().assert_json_missing_path("data.0.votes");

    Ok(())
}

#[laravel::test]
async fn voting_is_toggled_per_conference(app: Application) -> laravel::Result<()> {
    let open = Conference::factory().create().await?;
    let closed = Conference::factory().create().await?;
    let user = User::factory().create().await?;
    let open_talk = Talk::factory().accepted().recycle(&open).create().await?;
    let closed_talk = Talk::factory().accepted().recycle(&closed).create().await?;

    app.command(&format!("podium:voting {} --on", open.slug))
        .await
        .assert_successful();

    app.post(format!("/api/v1/talks/{}/votes", open_talk.id))
        .acting_as(&user)
        .await
        .assert_created();
    app.post(format!("/api/v1/talks/{}/votes", closed_talk.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_voting_command_reports_the_state_and_rejects_unknown_conferences(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;

    app.command(&format!("podium:voting {}", conference.slug))
        .await
        .assert_successful()
        .assert_error_output_contains("is off");

    app.command("podium:voting no-such-conf --on").await.assert_exit_code(1);

    Ok(())
}

#[laravel::test]
async fn simultaneous_votes_count_once(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let user = User::factory().create().await?;
    let url = format!("/api/v1/talks/{}/votes", talk.id);
    feature::fake(features::public_voting, true);

    let vote = || app.post(&url).acting_as(&user);
    let (first, second) = tokio::join!(vote(), vote());
    let mut codes = [first.status().as_u16(), second.status().as_u16()];
    codes.sort();

    assert_eq!(codes, [201, 422]);
    app.assert_database_count("talk_votes", 1).await;

    Ok(())
}
