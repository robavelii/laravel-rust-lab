use app::models::{Conference, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn anyone_can_list_and_view_conferences(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;

    app.get("/api/v1/conferences")
        .await
        .assert_ok()
        .assert_json_path("data.0.slug", conference.slug.as_str());

    app.get(format!("/api/v1/conferences/{}", conference.slug))
        .await
        .assert_ok()
        .assert_json(json!({ "name": conference.name }));

    Ok(())
}

#[laravel::test]
async fn organizers_can_create_conferences(app: Application) -> laravel::Result<()> {
    let organizer = User::factory().organizer().create().await?;

    app.post("/api/v1/conferences")
        .acting_as(&organizer)
        .json(json!({
            "name": "RustConf",
            "slug": "RustConf-2027",
            "starts_on": "2027-06-01",
            "cfp_closes_at": "2027-03-01T00:00:00Z",
        }))
        .await
        .assert_created()
        .assert_json(json!({ "slug": "rustconf-2027", "organizer_id": organizer.id }));

    Ok(())
}

#[laravel::test]
async fn speakers_cannot_create_conferences(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;

    app.post("/api/v1/conferences")
        .acting_as(&speaker)
        .json(json!({ "name": "X", "slug": "x", "starts_on": "2027-06-01", "cfp_closes_at": "2027-03-01T00:00:00Z" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn conference_slugs_must_be_unique(app: Application) -> laravel::Result<()> {
    let existing = Conference::factory().create().await?;
    let organizer = User::factory().organizer().create().await?;

    app.post("/api/v1/conferences")
        .acting_as(&organizer)
        .json(json!({ "name": "Dup", "slug": existing.slug, "starts_on": "2027-06-01", "cfp_closes_at": "2027-03-01T00:00:00Z" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["slug"]);

    Ok(())
}

#[laravel::test]
async fn only_the_organizer_can_update_a_conference(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let other = User::factory().organizer().create().await?;
    let url = format!("/api/v1/conferences/{}", conference.slug);

    app.patch(&url)
        .acting_as(&other)
        .json(json!({ "name": "Hijacked" }))
        .await
        .assert_not_found();

    app.patch(&url)
        .acting_as(&organizer)
        .json(json!({ "name": "Renamed" }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "Renamed", "slug": conference.slug }));

    Ok(())
}
