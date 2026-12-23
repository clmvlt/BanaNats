//! Protection du service local. Il donne accès aux identifiants NATS : une page web
//! quelconque ouverte dans le navigateur ne doit pas pouvoir l'appeler.

use std::{net::IpAddr, time::Instant};

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{AppState, error::ApiError};

/// Port de `trunk serve` pendant le développement de l'interface.
const DEV_PORT: &str = "5173";
/// Origines de la fenêtre de l'application selon le système.
const DESKTOP_ORIGINS: [&str; 3] = ["tauri://localhost", "http://tauri.localhost", "https://tauri.localhost"];

pub struct Policy {
    /// Écoute limitée à cette machine : seul un nom local est alors légitime.
    pub loopback: bool,
    pub desktop: bool,
}

pub async fn protect(State(app): State<AppState>, request: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let allowed_origin = match app.policy.check(&request) {
        Ok(origin) => origin,
        Err(reason) => return ApiError::new(StatusCode::FORBIDDEN, reason).into_response(),
    };
    let preflight =
        method == Method::OPTIONS && request.headers().contains_key(header::ACCESS_CONTROL_REQUEST_METHOD);
    let mut response =
        if preflight { StatusCode::NO_CONTENT.into_response() } else { next.run(request).await };
    if let Some(origin) = allowed_origin {
        allow_origin(response.headers_mut(), origin);
    }
    let millis = started.elapsed().as_millis() as u64;
    tracing::info!(%method, path, status = response.status().as_u16(), millis, "requête");
    response
}

fn allow_origin(headers: &mut HeaderMap, origin: HeaderValue) {
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    headers.append(header::VARY, HeaderValue::from_static("Origin"));
    headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, DELETE"));
    headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("content-type"));
}

impl Policy {
    fn check(&self, request: &Request) -> Result<Option<HeaderValue>, &'static str> {
        let host = request
            .headers()
            .get(header::HOST)
            .and_then(|host| host.to_str().ok())
            .or_else(|| request.uri().authority().map(|authority| authority.as_str()))
            .unwrap_or_default();
        // un nom de domaine étranger pointé sur 127.0.0.1 contournerait sinon l'origine
        if self.loopback && !is_loopback(host_name(host)) {
            return Err("hôte refusé");
        }
        let Some(origin) = request.headers().get(header::ORIGIN) else { return Ok(None) };
        let text = origin.to_str().unwrap_or_default();
        let (_, authority) = text.split_once("://").unwrap_or_default();
        let dev = authority.strip_suffix(DEV_PORT).and_then(|name| name.strip_suffix(':'));
        let accepted = authority.eq_ignore_ascii_case(host)
            || (self.desktop && DESKTOP_ORIGINS.contains(&text))
            || (self.loopback && matches!(dev, Some("localhost" | "127.0.0.1")));
        if accepted { Ok(Some(origin.clone())) } else { Err("origine refusée") }
    }
}

fn host_name(host: &str) -> &str {
    if let Some(ipv6) = host.strip_prefix('[') {
        return ipv6.split(']').next().unwrap_or_default();
    }
    host.rsplit_once(':').map_or(host, |(name, _)| name)
}

pub fn is_loopback(name: &str) -> bool {
    name.eq_ignore_ascii_case("localhost") || name.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(policy: Policy, host: &str, origin: Option<&str>) -> bool {
        let mut request = Request::builder().header("host", host);
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        policy.check(&request.body(axum::body::Body::empty()).unwrap()).is_ok()
    }

    const LOCAL: fn() -> Policy = || Policy { loopback: true, desktop: false };

    #[test]
    fn foreign_origins_are_refused() {
        assert!(check(LOCAL(), "127.0.0.1:31411", None));
        assert!(check(LOCAL(), "127.0.0.1:31411", Some("http://127.0.0.1:31411")));
        assert!(check(LOCAL(), "127.0.0.1:31411", Some("http://localhost:5173")));
        assert!(!check(LOCAL(), "127.0.0.1:31411", Some("https://exemple.com")));
        assert!(!check(LOCAL(), "127.0.0.1:31411", Some("http://exemple.com:5173")));
        assert!(!check(LOCAL(), "127.0.0.1:31411", Some("null")));
    }

    #[test]
    fn dns_rebinding_is_refused_on_loopback_only() {
        assert!(!check(LOCAL(), "exemple.com:31411", Some("http://exemple.com:31411")));
        assert!(check(LOCAL(), "[::1]:31411", None));
        let shared = Policy { loopback: false, desktop: false };
        assert!(check(shared, "nats.interne:31411", Some("https://nats.interne:31411")));
    }

    #[test]
    fn the_window_origin_is_only_trusted_by_the_desktop_app() {
        assert!(!check(LOCAL(), "127.0.0.1:31411", Some("tauri://localhost")));
        let desktop = Policy { loopback: true, desktop: true };
        assert!(check(desktop, "127.0.0.1:31411", Some("tauri://localhost")));
    }
}
