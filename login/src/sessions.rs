//! Storage for authenticated sessions. Login attempts have their own, shorter lifetime.
use super::{HttpResult, Id, LIMIT, SESSION_TTL, Tickets, new_token, token_id};
use axum::http::StatusCode;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{collections::HashMap, sync::Mutex, time::Duration};

#[derive(Clone)]
pub struct Principal {
    pub account: String,
    pub key_id: Id,
}

pub enum Sessions {
    Memory(Mutex<Tickets<Principal>>),
    Postgres { pool: PgPool, audience: String },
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
        Ok(Self::Postgres { pool, audience })
    }

    pub async fn issue(&self, principal: Principal) -> HttpResult<String> {
        let (pool, audience) = match self {
            Self::Memory(tickets) => {
                return tickets
                    .lock()
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                    .insert(principal, SESSION_TTL);
            }
            Self::Postgres { pool, audience } => (pool, audience),
        };
        let token = new_token()?;
        let hash = token_id(&token)?;
        let mut tx = pool.begin().await.map_err(unavailable)?;
        // Serialize issuers for this audience so the shared limit also holds under concurrency.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 437126))")
            .bind(audience)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        sqlx::query("DELETE FROM pqc_login.sessions WHERE audience = $1 AND expires_at <= statement_timestamp()")
            .bind(audience).execute(&mut *tx).await.map_err(unavailable)?;
        let result = sqlx::query(
            "INSERT INTO pqc_login.sessions(audience, token_hash, account, key_id, expires_at)
            SELECT $1, $2, $3, $4, clock_timestamp() + $5 * interval '1 second'
            WHERE (SELECT count(*) FROM pqc_login.sessions WHERE audience = $1) < $6",
        )
        .bind(audience)
        .bind(hash.as_slice())
        .bind(principal.account)
        .bind(principal.key_id.as_slice())
        .bind(SESSION_TTL.as_secs_f64())
        .bind(LIMIT as i64)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
        if result.rows_affected() == 0 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        tx.commit().await.map_err(unavailable)?;
        Ok(token)
    }

    pub async fn lookup(&self, id: Id) -> HttpResult<Principal> {
        match self {
            Self::Memory(tickets) => Ok(tickets
                .lock()
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                .get(&id)?
                .clone()),
            Self::Postgres { pool, audience } => {
                let (account, key): (String, Vec<u8>) = sqlx::query_as(
                    "SELECT account, key_id FROM pqc_login.sessions WHERE audience = $1
                     AND token_hash = $2 AND expires_at > clock_timestamp()",
                )
                .bind(audience)
                .bind(id.as_slice())
                .fetch_optional(pool)
                .await
                .map_err(unavailable)?
                .ok_or(StatusCode::UNAUTHORIZED)?;
                Ok(Principal {
                    account,
                    key_id: key
                        .try_into()
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                })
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
            Self::Postgres { pool, audience } => {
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

fn unavailable(_: sqlx::Error) -> StatusCode {
    StatusCode::SERVICE_UNAVAILABLE
}
