use app::jobs::FetchGitHubAvatar;
use app::models::User;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn speaker(username: &str) -> laravel::Result<User> {
    create!(User::factory() { github_username: username }).await
}

#[laravel::test]
async fn the_avatar_is_stored_from_the_github_profile(app: Application) -> laravel::Result<()> {
    let user = speaker("octocat").await?;
    let http = client::fake()
        .with(
            "api.github.com/users/octocat",
            json!({ "login": "octocat", "avatar_url": "https://avatars.githubusercontent.com/u/583231?v=4" }),
        )
        .prevent_stray_requests();

    app.job(FetchGitHubAvatar {
        user_id: user.id,
        username: "octocat".into(),
    })
    .await
    .assert_succeeded();

    http.assert_sent(|request| {
        request.url() == "https://api.github.com/users/octocat"
            && request.has_header("accept", "application/vnd.github+json")
            && request.header("user-agent").is_some()
    });
    assert_eq!(
        User::find_or_fail(user.id).await?.avatar_url.as_deref(),
        Some("https://avatars.githubusercontent.com/u/583231?v=4")
    );

    Ok(())
}

#[laravel::test]
async fn an_unknown_github_user_leaves_no_avatar(app: Application) -> laravel::Result<()> {
    let user = speaker("no-such-person").await?;
    let http = client::fake().with("api.github.com/*", 404).prevent_stray_requests();

    app.job(FetchGitHubAvatar {
        user_id: user.id,
        username: "no-such-person".into(),
    })
    .await
    .assert_succeeded();

    http.assert_sent_count(1);
    assert_eq!(User::find_or_fail(user.id).await?.avatar_url, None);

    Ok(())
}

#[laravel::test]
async fn github_outages_are_retried_then_fail_the_attempt(app: Application) -> laravel::Result<()> {
    let user = speaker("octocat").await?;
    let http = client::fake().with("api.github.com/*", 503).prevent_stray_requests();

    app.job(FetchGitHubAvatar {
        user_id: user.id,
        username: "octocat".into(),
    })
    .await
    .assert_failed();

    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test]
async fn a_flaky_connection_recovers_within_the_retries(app: Application) -> laravel::Result<()> {
    let user = speaker("octocat").await?;
    let http = client::fake()
        .with(
            "api.github.com/*",
            client::sequence()
                .push(client::failed_connection())
                .push(json!({ "avatar_url": "https://avatars.example/octocat" })),
        )
        .prevent_stray_requests();

    app.job(FetchGitHubAvatar {
        user_id: user.id,
        username: "octocat".into(),
    })
    .await
    .assert_succeeded();

    http.assert_sent_count(2);
    assert_eq!(
        User::find_or_fail(user.id).await?.avatar_url.as_deref(),
        Some("https://avatars.example/octocat")
    );

    Ok(())
}

#[laravel::test]
async fn a_stale_lookup_is_skipped(app: Application) -> laravel::Result<()> {
    let user = speaker("new-name").await?;
    let http = client::fake().prevent_stray_requests();

    app.job(FetchGitHubAvatar {
        user_id: user.id,
        username: "old-name".into(),
    })
    .await
    .assert_succeeded();

    http.assert_nothing_sent();

    Ok(())
}
