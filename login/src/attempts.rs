//! Persistent pre-authentication state for the PostgreSQL HTTP login service.
use crate::{
    ATTEMPT_TTL, HttpResult, Id, LIMIT, Start, new_token,
    sessions::{SharedLogin, unavailable},
    status, token_id,
};
use axum::http::StatusCode;
use pqc_kit::device_auth::{Challenge, MAX_PENDING};

const ENROLLED_KEY: &str = "SELECT EXISTS (SELECT FROM pqc_login.enrollments
             WHERE audience=$1 AND account=$2 AND key_id=$3 AND public_key IS NOT NULL)";

impl SharedLogin {
    // Commit the debit before doing signature work or opening the issuance transaction.
    // Failed proofs still consume a request.
    async fn admit_account(&self, account: &str) -> HttpResult<()> {
        let debit = sqlx::query(
            "WITH policy AS (
                SELECT COALESCE(p.request_limit, 60) AS quota, COALESCE(p.window_seconds, 60) AS seconds
                FROM (VALUES ($1::text)) v(audience)
                LEFT JOIN pqc_login.account_rate_policy p USING (audience)
             )
             INSERT INTO pqc_login.account_rate_windows AS w (audience, account, expires_at, requests)
             SELECT $1, $2, statement_timestamp() + seconds * interval '1 second', 1 FROM policy
             ON CONFLICT (audience, account) DO UPDATE SET
                requests = CASE WHEN w.expires_at <= statement_timestamp() THEN 1 ELSE w.requests + 1 END,
                expires_at = CASE WHEN w.expires_at <= statement_timestamp() THEN EXCLUDED.expires_at ELSE w.expires_at END
             WHERE w.expires_at <= statement_timestamp() OR w.requests < (SELECT quota FROM policy)",
        )
        .bind(&self.audience)
        .bind(account)
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        if debit.rows_affected() == 0 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        Ok(())
    }

    pub async fn start(&self, input: Start) -> HttpResult<(String, Challenge)> {
        // A claimed account name alone must not allocate a counter or lock out its owner.
        let known: bool = sqlx::query_scalar(ENROLLED_KEY)
            .bind(&self.audience)
            .bind(&input.account)
            .bind(input.key_id.as_slice())
            .fetch_one(&self.pool)
            .await
            .map_err(unavailable)?;
        if !known {
            return Err(StatusCode::UNAUTHORIZED);
        }
        self.admit_account(&input.account).await?;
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
        // The operator may have revoked the key between the debit and this transaction.
        let enrolled: bool = sqlx::query_scalar(ENROLLED_KEY)
            .bind(&self.audience)
            .bind(&input.account)
            .bind(input.key_id.as_slice())
            .fetch_one(&mut *tx)
            .await
            .map_err(unavailable)?;
        if !enrolled {
            return Err(StatusCode::UNAUTHORIZED);
        }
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
        // Reclaim inactive accounts in small batches. Skip windows being debited elsewhere.
        sqlx::query(
            "DELETE FROM pqc_login.account_rate_windows WHERE (audience, account) IN (
                SELECT audience, account FROM pqc_login.account_rate_windows
                WHERE audience=$1 AND expires_at <= statement_timestamp()
                ORDER BY expires_at LIMIT 32 FOR UPDATE SKIP LOCKED)",
        )
        .bind(&self.audience)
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

    // Use the grant lock in shared mode: failed submissions can increment concurrently,
    // while a successful consumption or revocation cannot interleave with attribution.
    pub async fn failed_proof(&self, id: Id) -> HttpResult<()> {
        let mut tx = self.pool.begin().await.map_err(unavailable)?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared(hashtextextended($1, 437126))")
            .bind(&self.audience)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        sqlx::query(
            "INSERT INTO pqc_login.login_failures AS f (audience, account, consecutive)
             SELECT audience, account, 1 FROM pqc_login.attempts
             WHERE audience=$1 AND token_hash=$2 AND
                 floor(extract(epoch FROM statement_timestamp()))::bigint - issued_at BETWEEN 0 AND $3::bigint - 1
             ON CONFLICT (audience, account) DO UPDATE SET
                 consecutive = least(f.consecutive, 2147483646) + 1, last_failed_at = clock_timestamp()",
        )
        .bind(&self.audience)
        .bind(id.as_slice())
        .bind(ATTEMPT_TTL.as_secs() as i64)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)
    }

    pub async fn challenge(&self, id: Id, nonce: Id) -> HttpResult<(Challenge, Vec<u8>)> {
        let (account, key, issued, public_key, nonce_matches): (String, Vec<u8>, i64, Vec<u8>, bool) = sqlx::query_as(
            "SELECT account, key_id, issued_at, e.public_key, nonce=$3 FROM pqc_login.attempts
             JOIN pqc_login.enrollments e USING (audience, account, key_id)
             WHERE audience=$1 AND token_hash=$2 AND e.public_key IS NOT NULL
               AND floor(extract(epoch FROM statement_timestamp()))::bigint - issued_at BETWEEN 0 AND $4::bigint - 1",
        )
            .bind(&self.audience).bind(id.as_slice()).bind(nonce.as_slice()).bind(ATTEMPT_TTL.as_secs() as i64)
            .fetch_optional(&self.pool).await.map_err(unavailable)?.ok_or(StatusCode::UNAUTHORIZED)?;
        self.admit_account(&account).await?;
        if !nonce_matches {
            self.failed_proof(id).await?;
            return Err(StatusCode::UNAUTHORIZED);
        }
        let challenge = Challenge::from_issuance(
            nonce,
            key.try_into()
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?,
            issued
                .try_into()
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?,
            &account,
            &self.audience,
        )
        .map_err(status)?;
        Ok((challenge, public_key))
    }
}
