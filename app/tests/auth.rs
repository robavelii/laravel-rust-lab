use app::models::{PersonalAccessToken, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn people_can_register_and_receive_a_working_token(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/api/v1/auth/register")
        .json(json!({
            "name": "Ada",
            "email": "Ada@Example.com",
            "password": "correct-horse-battery",
            "password_confirmation": "correct-horse-battery",
            "device_name": "cli",
        }))
        .await;

    response
        .assert_created()
        .assert_json(json!({ "user": { "name": "Ada", "email": "ada@example.com", "role": "speaker" } }))
        .assert_json_missing_path("user.password");

    let token = response.json()["token"].as_str().unwrap().to_owned();

    app.get("/api/v1/me")
        .token(&token)
        .await
        .assert_ok()
        .assert_json(json!({ "email": "ada@example.com" }));

    Ok(())
}

#[laravel::test]
async fn registration_validates_its_input(app: Application) {
    app.post("/api/v1/auth/register")
        .json(json!({ "name": "", "email": "not-an-email", "password": "x", "device_name": "cli" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name", "email", "password"]);
}

#[laravel::test]
async fn users_can_log_in_for_a_token_and_log_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    let response = app
        .post("/api/v1/auth/tokens")
        .json(json!({ "email": user.email, "password": "password", "device_name": "phone" }))
        .await;

    response.assert_created();
    let token = response.json()["token"].as_str().unwrap().to_owned();

    app.get("/api/v1/me").token(&token).await.assert_ok();

    app.delete("/api/v1/auth/tokens/current")
        .token(&token)
        .await
        .assert_no_content();

    app.get("/api/v1/me").token(&token).await.assert_unauthorized();
    app.assert_database_count("personal_access_tokens", 0).await;

    Ok(())
}

#[laravel::test]
async fn wrong_passwords_are_rejected_and_throttled(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let attempt = json!({ "email": user.email, "password": "wrong", "device_name": "phone" });

    for _ in 0..5 {
        app.post("/api/v1/auth/tokens")
            .json(attempt.clone())
            .await
            .assert_unprocessable()
            .assert_invalid(&["email"]);
    }

    app.post("/api/v1/auth/tokens")
        .json(attempt)
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn tokens_are_stored_hashed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let (stored, plain) = PersonalAccessToken::issue(&user, "cli").await?;

    assert_ne!(stored.token_hash, plain);
    assert_eq!(stored.token_hash, PersonalAccessToken::hash(&plain));

    app.get("/api/v1/me")
        .token("not-a-real-token")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_reach_protected_endpoints(app: Application) {
    app.get("/api/v1/me").await.assert_unauthorized();
    app.get("/api/v1/me/talks").await.assert_unauthorized();
}
