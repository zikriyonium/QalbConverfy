#![forbid(unsafe_code)]
mod auth;
mod social;

use axum::{routing::{get, post}, Router};
use sqlx::postgres::PgPoolOptions;

#[derive(Clone)]
pub struct App {
    pub db: sqlx::PgPool,
    pub secure: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;
    sqlx::migrate!().run(&db).await?;
    let secure = std::env::var("COOKIE_SECURE").map_or(true, |v| v != "false");

    let router = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/users/:name", get(auth::profile))
        .route("/api/me", get(auth::me).delete(social::delete_account))
        .route("/api/posts", post(social::create))
        .route("/api/posts/:id", axum::routing::delete(social::remove))
        .route("/api/posts/:id/like", post(social::like).delete(social::unlike))
        .route("/api/media/:id", get(social::media))
        .route("/api/feed", get(social::feed))
        .route("/api/users/:name/posts", get(social::user_posts))
        .route("/api/users/:name/follow", post(social::follow).delete(social::unfollow))
        .with_state(App { db, secure });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            use tokio::signal::unix::{signal, SignalKind};
            if let Ok(mut term) = signal(SignalKind::terminate()) {
                term.recv().await;
            }
        })
        .await?;
    Ok(())
}
