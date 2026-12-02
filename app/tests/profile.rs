use app::jobs::FetchGitHubAvatar;
use app::models::User;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_cannot_edit_a_profile(app: Application) {
    app.patch("/api/v1/me")
        .json(json!({ "name": "Nobody" }))
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn users_can_change_only_the_fields_they_send(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { bio: "Rustacean." }).await?;
    let queue = queue::fake();

    app.patch("/api/v1/me")
        .acting_as(&user)
        .json(json!({ "name": "Ada Lovelace" }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "Ada Lovelace", "bio": "Rustacean.", "github_username": null }));

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn profile_input_is_validated(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.patch("/api/v1/me")
        .acting_as(&user)
        .json(json!({ "name": "", "github_username": "not a/username" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name", "github_username"]);

    app.patch("/api/v1/me")
        .acting_as(&user)
        .json(json!({ "github_username": "x".repeat(40) }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["github_username"]);

    Ok(())
}

#[laravel::test]
async fn setting_a_github_username_queues_an_avatar_lookup(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let queue = queue::fake();

    app.patch("/api/v1/me")
        .acting_as(&user)
        .json(json!({ "github_username": "octocat" }))
        .await
        .assert_ok()
        .assert_json(json!({ "github_username": "octocat", "avatar_url": null }));

    queue.assert_pushed_where::<FetchGitHubAvatar>(|job| job.user_id == user.id && job.username == "octocat");

    Ok(())
}

#[laravel::test]
async fn clearing_the_github_username_drops_the_avatar(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        github_username: "octocat",
        avatar_url: "https://avatars.githubusercontent.com/u/583231",
    })
    .await?;
    let queue = queue::fake();

    app.patch("/api/v1/me")
        .acting_as(&user)
        .json(json!({ "github_username": null }))
        .await
        .assert_ok()
        .assert_json(json!({ "github_username": null, "avatar_url": null }));

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn resending_the_same_username_does_not_look_it_up_again(app: Application) -> laravel::Result<()> {
    let avatar = "https://avatars.githubusercontent.com/u/583231";
    let user = create!(User::factory() {
        github_username: "octocat",
        avatar_url: avatar,
    })
    .await?;
    let queue = queue::fake();

    app.patch("/api/v1/me")
        .acting_as(&user)
        .json(json!({ "github_username": "octocat" }))
        .await
        .assert_ok()
        .assert_json(json!({ "avatar_url": avatar }));

    queue.assert_nothing_pushed();

    Ok(())
}
