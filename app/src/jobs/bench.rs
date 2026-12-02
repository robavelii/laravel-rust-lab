use laravel::queue::{Queueable, job};

/// A job that does nothing, so a queue benchmark measures only the queue itself...
#[derive(Queueable)]
pub struct BenchNoop {
    pub n: u64,
}

#[job(name = "bench.noop")]
impl BenchNoop {
    async fn handle(self) -> laravel::Result<()> {
        Ok(())
    }
}
