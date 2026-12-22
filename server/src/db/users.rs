use sqlx::PgPool;
use uuid::Uuid;

/// Username of the implicit single user while authentication does not exist.
pub const DEFAULT_USERNAME: &str = "default";
const DEFAULT_DASHBOARD_NAME: &str = "Main";

/// Ensures the default user exists and owns at least one dashboard, returning
/// the user's id. Idempotent; called at startup.
pub async fn ensure_default(db: &PgPool) -> sqlx::Result<Uuid> {
    let mut tx = db.begin().await?;

    sqlx::query(
        "INSERT INTO users (id, username) VALUES ($1, $2) ON CONFLICT (username) DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(DEFAULT_USERNAME)
    .execute(&mut *tx)
    .await?;

    let user_id: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE username = $1")
        .bind(DEFAULT_USERNAME)
        .fetch_one(&mut *tx)
        .await?;

    let has_dashboard: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM dashboards WHERE user_id = $1)")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
    if !has_dashboard {
        super::dashboards::create(&mut *tx, user_id, DEFAULT_DASHBOARD_NAME, 0).await?;
    }

    tx.commit().await?;
    Ok(user_id)
}
