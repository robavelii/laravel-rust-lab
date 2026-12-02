use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct GitHub {
    /// The REST API's base URL.
    #[env("GITHUB_API_URL", default = "https://api.github.com")]
    pub api_url: String,

    /// An optional token, which lifts the anonymous limit of 60 requests an hour.
    #[env("GITHUB_TOKEN")]
    pub token: Option<String>,
}
