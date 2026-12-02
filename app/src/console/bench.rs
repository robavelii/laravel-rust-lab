use std::time::Instant;

use laravel::broadcast;
use laravel::console::{Console, command};
use laravel::queue;
use serde_json::json;

use crate::jobs::BenchNoop;

/// Push no-op jobs onto a queue for the S5 queue-throughput benchmark.
#[command("bench:enqueue")]
pub async fn enqueue(
    /// How many jobs to push.
    #[arg(long, default_value_t = 10_000)]
    count: u64,
    /// The queue connection, such as `database` or `redis`.
    #[arg(long)]
    connection: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let started = Instant::now();

    for chunk_start in (0..count).step_by(1_000) {
        let jobs = (chunk_start..(chunk_start + 1_000).min(count)).map(|n| BenchNoop { n });
        let mut pending = queue::bulk(jobs);
        if let Some(connection) = &connection {
            pending = pending.on_connection(connection.clone());
        }
        pending.await?;
    }

    let seconds = started.elapsed().as_secs_f64();
    console.line(format!(
        "enqueued {count} jobs in {seconds:.2}s ({:.0} jobs/s)",
        count as f64 / seconds
    ));

    Ok(())
}

/// Publish timestamped messages on the public `bench` channel for the S6 fan-out benchmark.
#[command("bench:broadcast")]
pub async fn publish(
    /// How many messages to publish.
    #[arg(long, default_value_t = 60)]
    count: u64,
    /// Milliseconds between messages.
    #[arg(long, default_value_t = 1_000)]
    interval_ms: u64,
    console: &mut Console,
) -> laravel::Result<()> {
    for seq in 0..count {
        let sent_at_ms = laravel::now().timestamp().as_millisecond();

        broadcast::public("bench")
            .send_now("tick", json!({ "seq": seq, "sent_at_ms": sent_at_ms }))
            .await?;

        tokio::time::sleep(std::time::Duration::from_millis(interval_ms)).await;
    }

    console.line(format!("published {count} messages"));

    Ok(())
}
