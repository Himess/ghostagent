use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::response::Html;
use axum::routing::get;
use ghostagent_core::metrics::Metrics;
use tower_http::cors::CorsLayer;

/// Shared dashboard state.
pub type DashboardState = Arc<Metrics>;

/// Build the Axum router for the dashboard.
pub fn build_router(metrics: Metrics) -> Router {
    let state: DashboardState = Arc::new(metrics);

    Router::new()
        .route("/", get(index_handler))
        .route("/api/status", get(status_handler))
        .route("/api/history", get(history_handler))
        .route("/api/health", get(health_handler))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn health_handler() -> &'static str {
    "ok"
}

async fn status_handler(
    State(metrics): State<DashboardState>,
) -> Json<ghostagent_core::metrics::AgentStatus> {
    Json(metrics.get_status())
}

async fn history_handler(
    State(metrics): State<DashboardState>,
) -> Json<Vec<ghostagent_core::metrics::TickSummary>> {
    Json(metrics.get_history())
}

async fn index_handler() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}
