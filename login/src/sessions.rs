//! Storage for authenticated sessions. Login attempts have their own, shorter lifetime.
use super::{HttpResult, Id, LIMIT, SESSION_TTL, Tickets, new_token, token_id};
use axum::http::StatusCode;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{collections::HashMap, sync::Mutex, time::Duration};

pub enum Sessions {
    Memory(Mutex<Tickets<String>>),
    Postgres(SharedLogin),
}

pub struct SharedLogin {
    pub(super) pool: PgPool,
    pub(super) audience: String,
}

impl Sessions {
    pub fn memory() -> Self {
        Self::Memory(Mutex::new(Tickets(HashMap::new())))
    }

    pub async fn postgres(url: &str, audience: String) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .acquire_timeout(Duration::from_secs(5))
            .connect(url)
            .await?;
        sqlx::query("SELECT token_hash, audience, account, key_id, expires_at FROM pqc_login.sessions LIMIT 0")
            .execute(&pool).await?;
        sqlx::query("SELECT audience, token_hash, account, key_id, nonce, issued_at FROM pqc_login.attempts LIMIT 0")
            .execute(&pool).await?;
        sqlx::query(
            "SELECT audience, account, key_id, public_key FROM pqc_login.enrollments LIMIT 0",
        )
        .execute(&pool)
        .await?;
        sqlx::query("SELECT audience, request_limit, window_seconds FROM pqc_login.account_rate_policy LIMIT 0")
            .execute(&pool).await?;
        sqlx::query("SELECT audience, account, requests, expires_at FROM pqc_login.account_rate_windows LIMIT 0")
            .execute(&pool).await?;
        sqlx::query("SELECT audience, account, consecutive, last_failed_at FROM pqc_login.login_failures LIMIT 0")
            .execute(&pool).await?;
        Ok(Self::Postgres(SharedLogin { pool, audience }))
    }

    pub async fn lookup(&self, id: Id) -> HttpResult<String> {
        match self {
            Self::Memory(tickets) => Ok(tickets
                .lock()
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                .get(&id)?
                .clone()),
            Self::Postgres(SharedLogin { pool, audience }) => {
                let account: String = sqlx::query_scalar(
                    "SELECT account FROM pqc_login.sessions
                     JOIN pqc_login.enrollments e USING (audience, account, key_id)
                     WHERE audience = $1 AND e.public_key IS NOT NULL
                     AND token_hash = $2 AND expires_at > clock_timestamp()",
                )
                .bind(audience)
                .bind(id.as_slice())
                .fetch_optional(pool)
                .await
                .map_err(unavailable)?
                .ok_or(StatusCode::UNAUTHORIZED)?;
                Ok(account)
            }
        }
    }

    pub async fn logout(&self, id: Id) -> HttpResult<()> {
        match self {
            Self::Memory(tickets) => {
                let mut tickets = tickets
                    .lock()
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                tickets.get(&id)?;
                tickets.0.remove(&id);
            }
            Self::Postgres(SharedLogin { pool, audience }) => {
                let result = sqlx::query(
                    "DELETE FROM pqc_login.sessions WHERE audience = $1
                    AND token_hash = $2 AND expires_at > clock_timestamp()",
                )
                .bind(audience)
                .bind(id.as_slice())
                .execute(pool)
                .await
                .map_err(unavailable)?;
                if result.rows_affected() == 0 {
                    return Err(StatusCode::UNAUTHORIZED);
                }
            }
        }
        Ok(())
    }
}

pub(super) fn unavailable(_: sqlx::Error) -> StatusCode {
    StatusCode::SERVICE_UNAVAILABLE
}

impl SharedLogin {
    /// The signed challenge was loaded by attempt digest and verified against the shared public key.
    pub async fn consume_and_grant(
        &self,
        id: Id,
        challenge: &pqc_kit::device_auth::Challenge,
    ) -> HttpResult<String> {
        let token = new_token()?;
        let hash = token_id(&token)?;
        let mut tx = self.pool.begin().await.map_err(unavailable)?;
        // Serialize issuers for this audience so the shared limit also holds under concurrency.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 437126))")
            .bind(&self.audience)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        let consumed = sqlx::query(
            "DELETE FROM pqc_login.attempts WHERE audience=$1 AND token_hash=$2
            AND account=$3 AND key_id=$4 AND nonce=$5 AND issued_at=$6",
        )
        .bind(&self.audience)
        .bind(id.as_slice())
        .bind(&challenge.account)
        .bind(challenge.key_id.as_slice())
        .bind(challenge.nonce.as_slice())
        .bind(challenge.issued_at as i64)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
        if consumed.rows_affected() != 1 {
            return Err(StatusCode::UNAUTHORIZED);
        }
        sqlx::query("DELETE FROM pqc_login.sessions WHERE audience = $1 AND expires_at <= statement_timestamp()")
            .bind(&self.audience).execute(&mut *tx).await.map_err(unavailable)?;
        sqlx::query("DELETE FROM pqc_login.login_failures WHERE audience=$1 AND account=$2")
            .bind(&self.audience)
            .bind(&challenge.account)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        let granted_at: Option<i64> = sqlx::query_scalar(
            "INSERT INTO pqc_login.sessions(audience, token_hash, account, key_id, expires_at)
            SELECT $1, $2, $3, $4, clock_timestamp() + $5 * interval '1 second'
            WHERE (SELECT count(*) FROM pqc_login.sessions WHERE audience = $1) < $6
            RETURNING floor(extract(epoch FROM clock_timestamp()))::bigint",
        )
        .bind(&self.audience)
        .bind(hash.as_slice())
        .bind(&challenge.account)
        .bind(challenge.key_id.as_slice())
        .bind(SESSION_TTL.as_secs_f64())
        .bind(LIMIT as i64)
        .fetch_optional(&mut *tx)
        .await
        .map_err(unavailable)?;
        let granted_at = granted_at.ok_or(StatusCode::TOO_MANY_REQUESTS)?;
        // Includes the time spent verifying the signature and waiting on database locks.
        if !(challenge.issued_at as i64..challenge.expires_at as i64).contains(&granted_at) {
            return Err(StatusCode::UNAUTHORIZED);
        }
        tx.commit().await.map_err(unavailable)?;
        Ok(token)
    }
}
