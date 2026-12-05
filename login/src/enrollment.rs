//! Operator-only commands. The running HTTP service needs only SELECT on the registry.
use crate::{Enrollment, Id};
use sqlx::Connection;
use sqlx::PgConnection;
use std::{env, error::Error, ffi::OsString, path::Path};

pub async fn manage(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let audience = env::var("PQC_LOGIN_AUDIENCE")?;
    if !(1..=255).contains(&audience.len()) {
        return Err("expected a service audience of 1 to 255 bytes".into());
    }
    let mut db = PgConnection::connect(&env::var("PQC_LOGIN_DATABASE_URL")?).await?;
    match args {
        [cmd, path] if cmd == "enroll" => {
            let record = Enrollment::read(Path::new(path))?;
            if !(1..=255).contains(&record.account.len()) {
                return Err("expected an account of 1 to 255 bytes".into());
            }
            let public_key = hex::decode(record.public_key)?;
            let id = pqc_kit::signer_key_id(&public_key)?;
            sqlx::query(
                "INSERT INTO pqc_login.enrollments AS e (audience, account, key_id, public_key)
                VALUES ($1,$2,$3,$4) ON CONFLICT (audience, account, key_id)
                DO UPDATE SET public_key=EXCLUDED.public_key WHERE e.public_key IS NULL",
            )
            .bind(&audience)
            .bind(&record.account)
            .bind(id.as_slice())
            .bind(public_key)
            .execute(&mut db)
            .await?;
            println!("{}", hex::encode(id));
        }
        [cmd, account, key] if cmd == "revoke" => {
            let account = account.to_str().ok_or("invalid account")?;
            let key: Id = hex::FromHex::from_hex(key.to_str().ok_or("invalid key ID")?)?;
            let mut tx = db.begin().await?;
            // Issuers hold one of these locks until commit. Take both in fixed order before
            // the cascading delete so admission, proof consumption and revocation are ordered.
            sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 437127))")
                .bind(&audience)
                .execute(&mut *tx)
                .await?;
            sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 437126))")
                .bind(&audience)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "DELETE FROM pqc_login.enrollments WHERE audience=$1 AND account=$2 AND key_id=$3",
            )
            .bind(&audience)
            .bind(account)
            .bind(key.as_slice())
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
        }
        _ => return Err("usage: pqc-login enroll FILE | revoke ACCOUNT KEY_ID_HEX".into()),
    }
    Ok(())
}
