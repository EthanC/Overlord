//! Request identity.
//!
//! Overlord currently has a single implicit user and no authentication. Every
//! handler that touches user data takes a [`CurrentUser`] and scopes queries by
//! its id, so adding authentication means changing only this extractor (e.g.
//! resolving a session cookie or bearer token to a user, and rejecting with
//! 401 otherwise).

use axum::{extract::FromRequestParts, http::request::Parts};
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

#[derive(Debug, Clone, Copy)]
pub struct CurrentUser {
    pub id: Uuid,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self {
            id: state.default_user,
        })
    }
}
