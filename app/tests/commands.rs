use app::jobs::{ExpireDrafts, MarkCfpClosed};
use app::models::Conference;
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_close_cfp_command_closes_a_conference(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let queue = queue::fake();

    app.command(&format!("podium:close-cfp {}", conference.slug))
        .await
        .assert_successful()
        .assert_error_output_contains("Closing the CFP");

    queue.assert_chained::<(MarkCfpClosed, ExpireDrafts)>();

    Ok(())
}

#[laravel::test]
async fn the_close_cfp_command_rejects_unknown_conferences(app: Application) {
    app.command("podium:close-cfp no-such-conf").await.assert_exit_code(1);
}
