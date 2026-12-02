use laravel::feature::{HasFeatures, ScopeKey, flag};

use crate::models::Conference;

impl HasFeatures for Conference {
    fn feature_key(&self) -> ScopeKey {
        ScopeKey::new("Conference", self.id)
    }
}

/// Public upvotes on a conference's programme. Off until an organiser runs `podium:voting {slug} --on`...
#[flag]
pub fn public_voting(_conference: &Conference) -> bool {
    false
}
