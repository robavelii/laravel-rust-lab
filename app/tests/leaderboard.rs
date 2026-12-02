use app::jobs::RecalculateTalkScore;
use app::models::{Conference, Review, Talk, User};
use laravel::cache;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn scored_talk(conference: &Conference, review_count: i32, score_total: i32) -> laravel::Result<Talk> {
    let mut talk = Talk::factory().submitted().recycle(conference).create().await?;

    update!(talk {
        review_count,
        score_total
    })
    .await?;

    Ok(talk)
}

fn talk_ids(json: &serde_json::Value) -> Vec<i64> {
    json.as_array()
        .unwrap()
        .iter()
        .map(|row| row["talk_id"].as_i64().unwrap())
        .collect()
}

#[laravel::test]
async fn talks_are_ranked_by_average_then_review_count_then_id(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let steady = scored_talk(&conference, 4, 16).await?;
    let early_tie = scored_talk(&conference, 2, 8).await?;
    let late_tie = scored_talk(&conference, 2, 8).await?;
    let best = scored_talk(&conference, 1, 5).await?;
    scored_talk(&conference, 0, 0).await?;
    Talk::factory().accepted().recycle(&conference).create().await?;
    scored_talk(&Conference::factory().create().await?, 3, 15).await?;

    let response = app
        .get(format!("/api/v1/conferences/{}/leaderboard", conference.slug))
        .acting_as(&organizer)
        .await;

    response.assert_ok();
    assert_eq!(
        talk_ids(&response.json()),
        [best.id, steady.id, early_tie.id, late_tie.id]
    );
    assert_eq!(response.json()[1]["average_score"], 4.0);
    assert_eq!(response.json()[1]["review_count"], 4);

    Ok(())
}

#[laravel::test]
async fn only_the_top_twenty_are_listed(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let reviewer = User::factory().reviewer().create().await?;
    for _ in 0..21 {
        scored_talk(&conference, 1, 3).await?;
    }

    let response = app
        .get(format!("/api/v1/conferences/{}/leaderboard", conference.slug))
        .acting_as(&reviewer)
        .await;

    response.assert_ok();
    assert_eq!(talk_ids(&response.json()).len(), 20);

    Ok(())
}

#[laravel::test]
async fn the_leaderboard_is_for_the_programme_committee(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let speaker = User::factory().create().await?;
    let other_organizer = User::factory().organizer().create().await?;
    let url = format!("/api/v1/conferences/{}/leaderboard", conference.slug);

    app.get(&url).await.assert_unauthorized();
    app.get(&url).acting_as(&speaker).await.assert_forbidden();
    app.get(&url).acting_as(&other_organizer).await.assert_forbidden();
    app.get("/api/v1/conferences/no-such-conference/leaderboard")
        .acting_as(&speaker)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_leaderboard_is_cached_until_a_score_changes(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = scored_talk(&conference, 1, 2).await?;
    let challenger = scored_talk(&conference, 1, 3).await?;
    let url = format!("/api/v1/conferences/{}/leaderboard", conference.slug);
    let key = Conference::leaderboard_cache_key(conference.id);

    let first = app.get(&url).acting_as(&organizer).await;
    assert_eq!(talk_ids(&first.json()), [challenger.id, talk.id]);
    assert!(cache::has(&key).await?);

    // A stale write the cache doesn't know about stays invisible...
    create!(Review::factory() { score: 5 }).recycle(&talk).await?;
    db_set_total(&talk, 1, 5).await?;
    let cached = app.get(&url).acting_as(&organizer).await;
    assert_eq!(talk_ids(&cached.json()), [challenger.id, talk.id]);

    app.job(RecalculateTalkScore { talk_id: talk.id })
        .await
        .assert_succeeded();
    assert!(!cache::has(&key).await?);

    let fresh = app.get(&url).acting_as(&organizer).await;
    assert_eq!(talk_ids(&fresh.json()), [talk.id, challenger.id]);

    Ok(())
}

#[laravel::test]
async fn cached_standings_expire_after_a_minute(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let key = Conference::leaderboard_cache_key(conference.id);

    app.get(format!("/api/v1/conferences/{}/leaderboard", conference.slug))
        .acting_as(&organizer)
        .await
        .assert_ok();
    assert!(cache::has(&key).await?);

    app.travel(61.seconds());
    assert!(!cache::has(&key).await?);

    Ok(())
}

async fn db_set_total(talk: &Talk, review_count: i32, score_total: i32) -> laravel::Result<()> {
    let mut talk = Talk::find_or_fail(talk.id).await?;

    update!(talk {
        review_count,
        score_total
    })
    .await
}
