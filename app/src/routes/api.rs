use laravel::auth::Authenticate;
use laravel::prelude::*;
use laravel::routing::{Action, resource};
use serde_json::json;

use crate::http::guards::ApiTokens;
use crate::http::handlers::{
    auth_tokens, conferences, me, my_talks, registrations, talk_confirmations, talk_decisions, talk_reviews,
    talk_slides, talk_submissions, talks,
};
use crate::routes::channels;

pub fn routes(route: &mut Router) {
    route.get("/ping", async || Json(json!({ "ok": true })));
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.prefix("/v1").group(|route| {
        route.post("/auth/register", registrations::store);
        route.post("/auth/tokens", auth_tokens::store);

        route.get("/conferences", conferences::index);
        route.get("/conferences/{conference}", conferences::show);
        route.get("/conferences/{conference}/program", conferences::program::index);

        route.middleware(Authenticate::via::<ApiTokens>()).group(|route| {
            route.delete("/auth/tokens/current", auth_tokens::destroy);
            route.get("/me", me::show);
            route.get("/me/talks", my_talks::index);

            resource!(conferences::{store, update});
            resource!(conferences::talks).shallow().except([Action::Show]);

            route.get("/talks/{talk}", talks::show);
            route.patch("/talks/{talk}", talks::update);
            route.delete("/talks/{talk}", talks::destroy);
            route.post("/talks/{talk}/submission", talk_submissions::store);
            route.delete("/talks/{talk}/submission", talk_submissions::destroy);
            route.get("/talks/{talk}/reviews", talk_reviews::index);
            route.post("/talks/{talk}/reviews", talk_reviews::store);
            route.post("/talks/{talk}/decision", talk_decisions::store);
            route.post("/talks/{talk}/confirmation", talk_confirmations::store);

            route.get("/conferences/{conference}/leaderboard", conferences::leaderboard::show);
            route.get("/talks/{talk}/slides", talk_slides::show);
            route.post("/talks/{talk}/slides", talk_slides::store);
            route.post("/broadcasting/auth", channels::api()).scope_bindings();
        });
    });
}
