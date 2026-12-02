use app::models::{Conference, Review, Talk, User};
use laravel::db::Json as JsonColumn;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn only_the_organizer_sees_the_dashboard(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let other_organizer = User::factory().organizer().create().await?;
    let reviewer = User::factory().reviewer().create().await?;
    let url = format!("/api/v1/conferences/{}/dashboard", conference.slug);

    app.get(&url).await.assert_unauthorized();
    app.get(&url).acting_as(&other_organizer).await.assert_not_found();
    app.get(&url).acting_as(&reviewer).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_dashboard_summarises_the_cfp(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let elsewhere = Talk::factory().submitted().create().await?;

    let fresh = create!(Talk::factory().submitted() {
        tags: JsonColumn(vec!["rust".to_owned(), "async".to_owned()]),
    })
    .recycle(&conference)
    .await?;
    create!(Talk::factory().submitted() {
        tags: JsonColumn(vec!["rust".to_owned()]),
        submitted_at: laravel::now() - 3.days(),
    })
    .recycle(&conference)
    .await?;
    create!(Talk::factory() {
        tags: JsonColumn(vec!["rust".to_owned(), "wasm".to_owned()]),
    })
    .recycle(&conference)
    .await?;
    create!(Talk::factory().accepted() {
        tags: JsonColumn(Vec::<String>::new()),
        submitted_at: laravel::now() - 5.days(),
    })
    .recycle(&conference)
    .await?;

    create!(Review::factory() { score: 5 }).recycle(&fresh).await?;
    create!(Review::factory() { score: 2 }).recycle(&fresh).await?;
    create!(Review::factory() { score: 1 }).recycle(&elsewhere).await?;

    app.get(format!("/api/v1/conferences/{}/dashboard", conference.slug))
        .acting_as(&organizer)
        .await
        .assert_ok()
        .assert_json(json!({
            "talks_by_status": { "draft": 1, "submitted": 2, "accepted": 1 },
            "reviews": 2,
            "average_score": 3.5,
            "top_tags": [
                { "tag": "rust", "talks": 3 },
                { "tag": "async", "talks": 1 },
                { "tag": "wasm", "talks": 1 },
            ],
            "submitted_last_24h": 1,
        }));

    Ok(())
}

#[laravel::test]
async fn an_empty_conference_has_an_empty_dashboard(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;

    app.get(format!("/api/v1/conferences/{}/dashboard", conference.slug))
        .acting_as(&organizer)
        .await
        .assert_ok()
        .assert_json(json!({
            "talks_by_status": {},
            "reviews": 0,
            "average_score": null,
            "top_tags": [],
            "submitted_last_24h": 0,
        }));

    Ok(())
}
