//! Operator-only commands. The running HTTP service needs only SELECT on the registry.
use crate::{Enrollment, Id};
use sqlx::{Connection, PgConnection, Postgres, Transaction};
use std::{
    env,
    error::Error,
    ffi::{OsStr, OsString},
    path::Path,
};

const USAGE: &str = "usage: pqc-login enroll FILE [--confirm ACCOUNT AUDIENCE KEY_ID_HEX] | revoke ACCOUNT KEY_ID_HEX | rotate ACCOUNT OLD_KEY_ID_HEX NEW_FILE [--confirm ACCOUNT AUDIENCE KEY_ID_HEX]";

struct DeviceKey {
    account: String,
    id: Id,
    public_key: Vec<u8>,
}

impl DeviceKey {
    fn read(
        path: &Path,
        audience: &str,
        confirmation: &[OsString],
    ) -> Result<Self, Box<dyn Error>> {
        let record = Enrollment::read(path)?;
        if !(1..=255).contains(&record.account.len()) {
            return Err("expected an account of 1 to 255 bytes".into());
        }
        let public_key = hex::decode(record.public_key)?;
        let id = pqc_kit::signer_key_id(&public_key)?;
        match confirmation {
            [] => {}
            [flag, account, origin, expected] if flag == "--confirm" => {
                if account.to_str() != Some(&record.account)
                    || origin.to_str() != Some(audience)
                    || key_id(expected)? != id
                {
                    return Err("device confirmation mismatch".into());
                }
            }
            _ => return Err(USAGE.into()),
        }
        Ok(Self {
            account: record.account,
            id,
            public_key,
        })
    }
}

fn key_id(arg: &OsStr) -> Result<Id, Box<dyn Error>> {
    Ok(hex::FromHex::from_hex(
        arg.to_str().ok_or("invalid key ID")?,
    )?)
}

async fn registry_change<'a>(
    db: &'a mut PgConnection,
    audience: &str,
) -> Result<Transaction<'a, Postgres>, sqlx::Error> {
    let mut tx = db.begin().await?;
    // Order changes against challenge admission and session grants. Always take the locks in this order.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 437127))")
        .bind(audience)
        .execute(&mut *tx)
        .await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 437126))")
        .bind(audience)
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

async fn audit_change(
    tx: &mut Transaction<'_, Postgres>,
    audience: &str,
    account: &str,
    action: &str,
    old: Option<&Id>,
    new: Option<&Id>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO pqc_login.device_audit (audience, account, action, old_key_id, new_key_id)
                 VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(audience)
    .bind(account)
    .bind(action)
    .bind(old.map(Id::as_slice))
    .bind(new.map(Id::as_slice))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn manage(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let audience = env::var("PQC_LOGIN_AUDIENCE")?;
    if !(1..=255).contains(&audience.len()) {
        return Err("expected a service audience of 1 to 255 bytes".into());
    }
    let mut db = PgConnection::connect(&env::var("PQC_LOGIN_DATABASE_URL")?).await?;
    match args {
        [cmd, path, confirmation @ ..] if cmd == "enroll" => {
            let device = DeviceKey::read(Path::new(path), &audience, confirmation)?;
            let mut tx = registry_change(&mut db, &audience).await?;
            let changed = sqlx::query(
                "INSERT INTO pqc_login.enrollments AS e (audience, account, key_id, public_key)
                VALUES ($1,$2,$3,$4) ON CONFLICT (audience, account, key_id)
                DO UPDATE SET public_key=EXCLUDED.public_key WHERE e.public_key IS NULL",
            )
            .bind(&audience)
            .bind(&device.account)
            .bind(device.id.as_slice())
            .bind(device.public_key)
            .execute(&mut *tx)
            .await?;
            if changed.rows_affected() == 1 {
                audit_change(
                    &mut tx,
                    &audience,
                    &device.account,
                    "enroll",
                    None,
                    Some(&device.id),
                )
                .await?;
            }
            tx.commit().await?;
            println!("{}", hex::encode(device.id));
        }
        [cmd, account, key] if cmd == "revoke" => {
            let account = account.to_str().ok_or("invalid account")?;
            let key = key_id(key)?;
            let mut tx = registry_change(&mut db, &audience).await?;
            let removed = sqlx::query(
                "DELETE FROM pqc_login.enrollments WHERE audience=$1 AND account=$2 AND key_id=$3",
            )
            .bind(&audience)
            .bind(account)
            .bind(key.as_slice())
            .execute(&mut *tx)
            .await?;
            if removed.rows_affected() == 1 {
                audit_change(&mut tx, &audience, account, "revoke", Some(&key), None).await?;
            }
            tx.commit().await?;
        }
        [cmd, account, old_key, path, confirmation @ ..] if cmd == "rotate" => {
            let account = account.to_str().ok_or("invalid account")?;
            let old_id = key_id(old_key)?;
            let new = DeviceKey::read(Path::new(path), &audience, confirmation)?;
            if new.account != account {
                return Err("replacement account does not match".into());
            }
            if new.id == old_id {
                return Err("replacement must use a different key".into());
            }

            let mut tx = registry_change(&mut db, &audience).await?;
            let removed = sqlx::query(
                "DELETE FROM pqc_login.enrollments
                WHERE audience=$1 AND account=$2 AND key_id=$3 AND public_key IS NOT NULL",
            )
            .bind(&audience)
            .bind(account)
            .bind(old_id.as_slice())
            .execute(&mut *tx)
            .await?;
            if removed.rows_affected() != 1 {
                return Err("old key is not enrolled for this account and audience".into());
            }
            // A conflicting enrollment (including a migration placeholder) may own sessions.
            // Rolling back also restores every attempt and session deleted by the cascade.
            let inserted = sqlx::query(
                "INSERT INTO pqc_login.enrollments(audience, account, key_id, public_key)
                VALUES ($1,$2,$3,$4) ON CONFLICT (audience, account, key_id) DO NOTHING",
            )
            .bind(&audience)
            .bind(account)
            .bind(new.id.as_slice())
            .bind(new.public_key)
            .execute(&mut *tx)
            .await?;
            if inserted.rows_affected() != 1 {
                return Err("replacement key already exists for this account and audience".into());
            }
            audit_change(
                &mut tx,
                &audience,
                account,
                "rotate",
                Some(&old_id),
                Some(&new.id),
            )
            .await?;
            tx.commit().await?;
            println!("{}", hex::encode(new.id));
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
