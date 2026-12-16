use std::net::SocketAddr;
use std::process::ExitCode;

use parbe::config::Config;
use parbe::state::AppState;
use parbe_api::{Settings, build_app, logging};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
    let config = Config::from_env();
    let settings = Settings::from_env();
    logging::init(&config.app_env);

    let listener = match TcpListener::bind(("0.0.0.0", settings.port)).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!(error = %err, port = settings.port, "failed to bind");
            return ExitCode::FAILURE;
        }
    };
    tracing::info!(port = settings.port, "parbe-api listening");

    let state = AppState::from_config(&config);
    let app = build_app(state, &settings);
    // Connect info carries the peer address the rate limiter counts for requests with no verified token.
    if let Err(err) = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    {
        tracing::error!(error = %err, "server error");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
