//! Persistent pre-authentication state for the PostgreSQL HTTP login service.
use crate::{
    ATTEMPT_TTL, HttpResult, Id, LIMIT, Start, new_token,
    sessions::{SharedLogin, unavailable},
    status, token_id,
};
use axum::http::StatusCode;
use pqc_kit::device_auth::{Challenge, MAX_PENDING};

impl SharedLogin {
    pub async fn start(&self, input: Start) -> HttpResult<(String, Challenge)> {
        let token = new_token()?;
        let hash = token_id(&token)?;
        let mut nonce = [0; 32];
        aws_lc_rs::rand::fill(&mut nonce).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let mut tx = self.pool.begin().await.map_err(unavailable)?;
        // Serialize only admission of new attempts for this audience.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 437127))")
            .bind(&self.audience)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        let issued: i64 =
            sqlx::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
                .fetch_one(&mut *tx)
                .await
                .map_err(unavailable)?;
        let challenge = Challenge::from_issuance(
            nonce,
            input.key_id,
            issued
                .try_into()
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?,
            &input.account,
            &self.audience,
        )
        .map_err(status)?;
        sqlx::query("DELETE FROM pqc_login.attempts WHERE audience=$1 AND issued_at <= $2")
            .bind(&self.audience)
            .bind(issued - ATTEMPT_TTL.as_secs() as i64)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        let inserted = sqlx::query(
            "INSERT INTO pqc_login.attempts(audience, token_hash, account, key_id, nonce, issued_at)
            SELECT $1,$2,$3,$4,$5,$6 FROM pqc_login.attempts WHERE audience=$1
            HAVING count(*) < $7 AND count(*) FILTER (WHERE account=$3) < $8",
        )
            .bind(&self.audience).bind(hash.as_slice()).bind(&input.account).bind(input.key_id.as_slice())
            .bind(nonce.as_slice()).bind(issued).bind(LIMIT as i64).bind(MAX_PENDING as i64)
            .execute(&mut *tx).await.map_err(unavailable)?;
        if inserted.rows_affected() == 0 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        tx.commit().await.map_err(unavailable)?;
        Ok((token, challenge))
    }

    pub async fn challenge(&self, id: Id, nonce: Id) -> HttpResult<Challenge> {
        let (account, key, issued): (String, Vec<u8>, i64) = sqlx::query_as(
            "SELECT account, key_id, issued_at FROM pqc_login.attempts
             WHERE audience=$1 AND token_hash=$2 AND nonce=$3
               AND floor(extract(epoch FROM statement_timestamp()))::bigint - issued_at BETWEEN 0 AND $4::bigint - 1",
        )
            .bind(&self.audience).bind(id.as_slice()).bind(nonce.as_slice()).bind(ATTEMPT_TTL.as_secs() as i64)
            .fetch_optional(&self.pool).await.map_err(unavailable)?.ok_or(StatusCode::UNAUTHORIZED)?;
        Challenge::from_issuance(
            nonce,
            key.try_into()
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?,
            issued
                .try_into()
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?,
            &account,
            &self.audience,
        )
        .map_err(status)
    }
}
