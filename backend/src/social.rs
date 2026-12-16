use crate::{auth::current, App};
use axum::{extract::{Multipart, Path, State}, http::{header, HeaderMap, StatusCode}, response::IntoResponse, Json};
use serde_json::{json, Value};

type Err_ = (StatusCode, &'static str);
type Done = Result<StatusCode, Err_>;
type List = Result<Json<Vec<Value>>, Err_>;
const BAD: Err_ = (StatusCode::BAD_REQUEST, "Send a JPG, PNG or WebP photo under 2 MB.");

fn oops(e: sqlx::Error) -> Err_ {
    tracing::error!("{e}");
    (StatusCode::INTERNAL_SERVER_ERROR, "Server error. Try again.")
}

fn mime(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) { Some("image/jpeg") }
    else if b.starts_with(b"\x89PNG\r\n\x1a\n") { Some("image/png") }
    else if b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" { Some("image/webp") }
    else { None }
}

pub async fn create(State(app): State<App>, h: HeaderMap, mut form: Multipart) -> Done {
    let user = current(&app, &h).await?;
    let (mut caption, mut photo) = (String::new(), None);
    while let Some(field) = form.next_field().await.map_err(|_| BAD)? {
        match field.name().unwrap_or("").to_owned().as_str() {
            "caption" => caption = field.text().await.map_err(|_| BAD)?,
            "photo" => photo = Some(field.bytes().await.map_err(|_| BAD)?),
            _ => {}
        }
    }
    let photo = photo.ok_or(BAD)?;
    let kind = mime(&photo).ok_or(BAD)?;
    if caption.chars().count() > 2000 { return Err((StatusCode::BAD_REQUEST, "Caption is too long.")); }
    sqlx::query("INSERT INTO posts (user_id, caption, mime, photo) VALUES ($1,$2,$3,$4)")
        .bind(user).bind(caption).bind(kind).bind(photo.to_vec())
        .execute(&app.db).await.map_err(oops)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list(app: &App, viewer: i64, filter: &str, arg: &str) -> List {
    let sql = format!(
        "SELECT p.id, u.username, p.caption,
           (SELECT count(*) FROM likes WHERE post_id = p.id),
           EXISTS(SELECT 1 FROM likes WHERE post_id = p.id AND user_id = $1)
         FROM posts p JOIN users u ON u.id = p.user_id WHERE {filter} ORDER BY p.id DESC LIMIT 50");
    let rows: Vec<(i64, String, String, i64, bool)> = sqlx::query_as(&sql)
        .bind(viewer).bind(arg).fetch_all(&app.db).await.map_err(oops)?;
    Ok(Json(rows.into_iter().map(|(id, user, caption, likes, liked)|
        json!({"id": id, "user": user, "caption": caption, "likes": likes, "liked": liked})).collect()))
}

pub async fn feed(State(app): State<App>, h: HeaderMap) -> List {
    let me = current(&app, &h).await?;
    list(&app, me, "$2 = '' AND (p.user_id = $1 OR p.user_id IN (SELECT followee FROM follows WHERE follower = $1))", "").await
}

pub async fn user_posts(State(app): State<App>, h: HeaderMap, Path(name): Path<String>) -> List {
    let me = current(&app, &h).await?;
    list(&app, me, "u.username = $2", &name.to_ascii_uppercase()).await
}

pub async fn media(State(app): State<App>, h: HeaderMap, Path(id): Path<i64>) -> Result<impl IntoResponse, Err_> {
    current(&app, &h).await?;
    let (kind, photo): (String, Vec<u8>) = sqlx::query_as("SELECT mime, photo FROM posts WHERE id = $1")
        .bind(id).fetch_optional(&app.db).await.map_err(oops)?
        .ok_or((StatusCode::NOT_FOUND, "Photo not found."))?;
    Ok(([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "private, max-age=3600".into())], photo))
}

async fn change(app: &App, h: &HeaderMap, sql: &str, target: &str) -> Done {
    let me = current(app, h).await?;
    sqlx::query(sql).bind(me).bind(target).execute(&app.db).await.map_err(oops)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn follow(State(app): State<App>, h: HeaderMap, Path(n): Path<String>) -> Done {
    change(&app, &h, "INSERT INTO follows SELECT $1, id FROM users WHERE username = upper($2) AND id <> $1 ON CONFLICT DO NOTHING", &n).await
}
pub async fn unfollow(State(app): State<App>, h: HeaderMap, Path(n): Path<String>) -> Done {
    change(&app, &h, "DELETE FROM follows WHERE follower = $1 AND followee = (SELECT id FROM users WHERE username = upper($2))", &n).await
}
pub async fn like(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Done {
    change(&app, &h, "INSERT INTO likes SELECT $1, id FROM posts WHERE id::text = $2 ON CONFLICT DO NOTHING", &id).await
}
pub async fn unlike(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Done {
    change(&app, &h, "DELETE FROM likes WHERE user_id = $1 AND post_id::text = $2", &id).await
}
pub async fn remove(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Done {
    change(&app, &h, "DELETE FROM posts WHERE user_id = $1 AND id::text = $2", &id).await
}
pub async fn delete_account(State(app): State<App>, h: HeaderMap) -> Done {
    change(&app, &h, "DELETE FROM users WHERE id = $1 AND $2 = ''", "").await
}
