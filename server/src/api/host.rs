//! DNS-rebinding guard for the API.
//!
//! Overlord has no authentication, so a malicious site must not be able to
//! talk to it. Browsers stop cross-origin reads, but a site can re-point its
//! own domain at Overlord's address; its requests are then "same-origin" and
//! carry the attacker's domain as `Host`. Rejecting unknown host names stops
//! that. IP addresses and `localhost` are always allowed (see
//! [`AllowedHosts::allows`](crate::config::AllowedHosts::allows)).

use axum::{
    extract::{Request, State},
    http::{HeaderName, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{error::AppError, state::AppState};

const X_FORWARDED_HOST: HeaderName = HeaderName::from_static("x-forwarded-host");

pub async fn guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let hosts = &state.config.allowed_hosts;
    let headers = request.headers();
    let host = match headers.get(header::HOST) {
        Some(value) => Some(value.to_str().unwrap_or("")),
        // HTTP/2 carries the host in the URI; clients without one (tools,
        // tests) are not browsers and cannot be rebinding victims.
        None => request.uri().host(),
    };
    // A proxy forwards the original host here; it must be allowed too.
    let forwarded = headers
        .get_all(X_FORWARDED_HOST)
        .into_iter()
        .flat_map(|value| value.to_str().unwrap_or("").split(','));
    if let Some(rejected) = host
        .into_iter()
        .chain(forwarded)
        .find(|name| !hosts.allows(name))
    {
        let shown: String = rejected.trim().chars().take(100).collect();
        return AppError::Forbidden(format!(
            "host '{shown}' is not allowed; add it to OVERLORD_ALLOWED_HOSTS"
        ))
        .into_response();
    }
    next.run(request).await
}
