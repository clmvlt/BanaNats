//! Exposition du moteur sur le réseau : API, WebSocket et interface web.

use std::{net::SocketAddr, path::Path};

use axum::{Router, http::StatusCode, middleware};
use tokio::net::TcpListener;
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
};

use crate::{AppState, guard, routes};

pub const DEFAULT_PORT: u16 = 31411;

/// `ui` : dossier de l'interface web compilée, s'il y en a une.
pub fn service(app: AppState, ui: Option<&Path>) -> Router {
    let api = routes::router(app.clone());
    let router = match ui {
        Some(dir) => {
            let page = ServeFile::new(dir.join("index.html"));
            api.fallback_service(ServeDir::new(dir).fallback(page))
        }
        None => api.fallback(|| async { StatusCode::NOT_FOUND }),
    };
    router.layer(CompressionLayer::new()).layer(middleware::from_fn_with_state(app, guard::protect))
}

pub async fn serve(app: AppState, listener: TcpListener, ui: Option<&Path>) -> std::io::Result<()> {
    let service = service(app.clone(), ui).into_make_service_with_connect_info::<SocketAddr>();
    let result = axum::serve(listener, service).with_graceful_shutdown(shutdown()).await;
    app.pool.close().await;
    result
}

async fn shutdown() {
    let interrupt = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let Ok(mut terminate) = signal(SignalKind::terminate()) else { return interrupt.await };
        tokio::select! {
            () = interrupt => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    interrupt.await;
}
