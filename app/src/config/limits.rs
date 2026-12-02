use laravel::config::Section;

/// Per-user write limits. `0` turns a limit off, as the benchmark container does...
#[derive(Debug, Clone, Section)]
pub struct RateLimits {
    /// Talks a speaker may draft or submit per minute.
    #[env("PODIUM_SUBMISSION_LIMIT_PER_MINUTE", default = 5)]
    pub submissions_per_minute: u32,

    /// Reviews a reviewer may post per minute.
    #[env("PODIUM_REVIEW_LIMIT_PER_MINUTE", default = 30)]
    pub reviews_per_minute: u32,
}
