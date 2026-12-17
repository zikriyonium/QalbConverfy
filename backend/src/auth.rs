use crate::App;
use argon2::{password_hash::{rand_core::OsRng, SaltString}, Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{extract::{Path, State}, http::{header, HeaderMap, StatusCode}, response::{IntoResponse, Response}, Json};
use rand::RngCore;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

type Res = Result<Response, (StatusCode, &'static str)>;
const RESERVED: [&str; 8] = ["LOGIN", "REGISTER", "ADMIN", "API", "HELP", "SETTINGS", "ASSETS", "HEALTH"];

#[derive(Deserialize)]
pub struct Register { email: String, username: String, password: String }
#[derive(Deserialize)]
pub struct Login { email: String, password: String }

fn oops<E: std::fmt::Display>(e: E) -> (StatusCode, &'static str) {
    tracing::error!("{e}");
    (StatusCode::INTERNAL_SERVER_ERROR, "Server error. Try again.")
}

fn username(raw: &str) -> Option<String> {
    let name = raw.trim().to_ascii_uppercase();
    let ok = (3..=20).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !RESERVED.contains(&name.as_str());
    ok.then_some(name)
}

async fn hash(password: String) -> Result<String, (StatusCode, &'static str)> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default().hash_password(password.as_bytes(), &salt).map(|h| h.to_string())
    })
    .await.map_err(oops)?.map_err(oops)
}

fn digest(token: &str) -> String { hex::encode(Sha256::digest(token.as_bytes())) }

fn token(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::COOKIE)?.to_str().ok()?
        .split(';').find_map(|c| c.trim().strip_prefix("qc_session="))
}

fn cookie(app: &App, value: &str, age: u32) -> String {
    let secure = if app.secure { "; Secure" } else { "" };
    format!("qc_session={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={age}{secure}")
}

async fn session(app: &App, user_id: i64) -> Res {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let value = hex::encode(bytes);
    sqlx::query("INSERT INTO sessions VALUES ($1, $2, now() + interval '30 days')")
        .bind(digest(&value)).bind(user_id)
        .execute(&app.db).await.map_err(oops)?;
    Ok(([(header::SET_COOKIE, cookie(app, &value, 2_592_000))], Json(json!({"ok": true}))).into_response())
}

pub async fn register(State(app): State<App>, Json(body): Json<Register>) -> Res {
    let email = body.email.trim().to_lowercase();
    let name = username(&body.username)
        .ok_or((StatusCode::BAD_REQUEST, "Username: 3-20 letters, numbers or _ (some names are reserved)."))?;
    if !email.contains('@') || email.len() > 254 || !(10..=128).contains(&body.password.len()) {
        return Err((StatusCode::BAD_REQUEST, "Enter a valid email and a password of 10-128 characters."));
    }
    let hashed = hash(body.password).await?;
    let id: i64 = sqlx::query_scalar("INSERT INTO users (email, username, password_hash) VALUES ($1,$2,$3) RETURNING id")
        .bind(email).bind(name).bind(hashed)
        .fetch_one(&app.db).await
        .map_err(|e| match e.as_database_error() {
            Some(d) if d.is_unique_violation() => (StatusCode::CONFLICT, "Email or username is already taken."),
            _ => oops(e),
        })?;
    session(&app, id).await
}

pub async fn login(State(app): State<App>, Json(body): Json<Login>) -> Res {
    const BAD: (StatusCode, &str) = (StatusCode::UNAUTHORIZED, "Wrong email or password.");
    if body.password.len() > 128 { return Err(BAD); }
    let row: Option<(i64, String)> = sqlx::query_as("SELECT id, password_hash FROM users WHERE email = $1")
        .bind(body.email.trim().to_lowercase())
        .fetch_optional(&app.db).await.map_err(oops)?;
    let Some((id, stored)) = row else {
        hash(body.password).await?; // keeps timing similar for unknown emails
        return Err(BAD);
    };
    let valid = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&stored)
            .is_ok_and(|h| Argon2::default().verify_password(body.password.as_bytes(), &h).is_ok())
    })
    .await.map_err(oops)?;
    if !valid { return Err(BAD); }
    session(&app, id).await
}

pub async fn logout(State(app): State<App>, headers: HeaderMap) -> Res {
    if let Some(t) = token(&headers) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(digest(t)).execute(&app.db).await.map_err(oops)?;
    }
    Ok(([(header::SET_COOKIE, cookie(&app, "", 0))], StatusCode::NO_CONTENT).into_response())
}

pub async fn me(State(app): State<App>, headers: HeaderMap) -> Res {
    const NO: (StatusCode, &str) = (StatusCode::UNAUTHORIZED, "Please log in.");
    let t = token(&headers).ok_or(NO)?;
    let name: String = sqlx::query_scalar(
        "SELECT u.username FROM users u JOIN sessions s ON s.user_id = u.id
         WHERE s.token_hash = $1 AND s.expires_at > now()")
        .bind(digest(t)).fetch_optional(&app.db).await.map_err(oops)?.ok_or(NO)?;
    Ok(Json(json!({"username": name})).into_response())
}

pub async fn profile(State(app): State<App>, headers: HeaderMap, Path(raw): Path<String>) -> Res {
    let viewer = current(&app, &headers).await.unwrap_or(0);
    let found: Option<(String, bool)> = sqlx::query_as(
        "SELECT username, EXISTS(SELECT 1 FROM follows WHERE follower = $2 AND followee = users.id)
         FROM users WHERE username = $1")
        .bind(raw.to_ascii_uppercase()).bind(viewer)
        .fetch_optional(&app.db).await.map_err(oops)?;
    let (name, following) = found.ok_or((StatusCode::NOT_FOUND, "No profile with this username."))?;
    Ok(Json(json!({"username": name, "following": following})).into_response())
}

#[cfg(test)]
mod tests {
    #[test]
    fn usernames() {
        assert_eq!(super::username("arman").as_deref(), Some("ARMAN"));
        assert!(super::username("admin").is_none());
        assert!(super::username("a b").is_none());
    }
}

pub async fn current(app: &App, headers: &HeaderMap) -> Result<i64, (StatusCode, &'static str)> {
    const NO: (StatusCode, &str) = (StatusCode::UNAUTHORIZED, "Please log in.");
    let t = token(headers).ok_or(NO)?;
    sqlx::query_scalar("SELECT user_id FROM sessions WHERE token_hash = $1 AND expires_at > now()")
        .bind(digest(t)).fetch_optional(&app.db).await.map_err(oops)?.ok_or(NO)
}
