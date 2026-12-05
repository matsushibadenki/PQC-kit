//! Device login API. Only the operator can supply enrollment records.
mod attempts;
mod enrollment;
mod sessions;
use aws_lc_rs::{digest, rand};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRequestParts, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    middleware::{self, Next},
    response::IntoResponse,
    routing::{get, post},
};
use pqc_kit::{
    VerifierKeyring,
    device_auth::{AuthError, CHALLENGE_TTL_SECONDS, DeviceVerifier, LoginSession, Response},
};
use serde::{Deserialize, Serialize};
use sessions::Sessions;
use std::{
    collections::HashMap,
    env,
    error::Error,
    ffi::OsString,
    fs,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{net::TcpListener, sync::Semaphore};

const LIMIT: usize = 4096;
const ATTEMPT_TTL: Duration = Duration::from_secs(CHALLENGE_TTL_SECONDS);
const SESSION_TTL: Duration = Duration::from_secs(15 * 60);
type Id = [u8; 32];
type HttpResult<T> = Result<T, StatusCode>;

fn new_token() -> HttpResult<String> {
    let mut raw = [0u8; 32];
    rand::fill(&mut raw).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(hex::encode(raw))
}

fn token_id(token: &str) -> HttpResult<Id> {
    let bytes: Id = hex::FromHex::from_hex(token).map_err(|_| StatusCode::UNAUTHORIZED)?;
    Ok(digest::digest(&digest::SHA256, &bytes)
        .as_ref()
        .try_into()
        .unwrap())
}

fn bearer(headers: &HeaderMap) -> HttpResult<Id> {
    let mut values = headers.get_all(header::AUTHORIZATION).iter();
    let token = values
        .next()
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if values.next().is_some() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    token_id(token)
}

struct BearerId(Id);

impl<S: Send + Sync> FromRequestParts<S> for BearerId {
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> HttpResult<Self> {
        bearer(&parts.headers).map(Self)
    }
}

struct Tickets<T>(HashMap<Id, (Instant, T)>);

impl<T> Tickets<T> {
    fn insert(&mut self, value: T, ttl: Duration) -> HttpResult<String> {
        let now = Instant::now();
        self.0.retain(|_, (end, _)| *end > now);
        if self.0.len() >= LIMIT {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        let token = new_token()?;
        match self.0.entry(token_id(&token)?) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert((now + ttl, value));
            }
            _ => return Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
        Ok(token)
    }

    fn get(&self, id: &Id) -> HttpResult<&T> {
        self.0
            .get(id)
            .filter(|(end, _)| *end > Instant::now())
            .map(|(_, value)| value)
            .ok_or(StatusCode::UNAUTHORIZED)
    }
}

#[derive(Clone)]
struct Attempt {
    account: String,
    login: LoginSession,
}

struct Service {
    accounts: HashMap<String, DeviceVerifier>,
    attempts: Mutex<Tickets<Attempt>>,
    sessions: Sessions,
    workers: Arc<Semaphore>,
}
type App = State<Arc<Service>>;

fn status(error: AuthError) -> StatusCode {
    match error {
        AuthError::Rejected | AuthError::InvalidContext => StatusCode::UNAUTHORIZED,
        AuthError::Capacity => StatusCode::TOO_MANY_REQUESTS,
        AuthError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    account: String,
    key_id: Id,
}

async fn start(State(app): App, Json(input): Json<Start>) -> HttpResult<impl IntoResponse> {
    if !(1..=255).contains(&input.account.len()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let (ticket, challenge) = match &app.sessions {
        Sessions::Postgres(db) => db.start(input).await?,
        Sessions::Memory(_) => {
            run_bounded(app, move |app| {
                let verifier = app
                    .accounts
                    .get(&input.account)
                    .ok_or(StatusCode::UNAUTHORIZED)?;
                let login = LoginSession::generate().map_err(status)?;
                let challenge = verifier
                    .issue_for_session(input.key_id, &login)
                    .map_err(status)?;
                let ticket = app
                    .attempts
                    .lock()
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                    .insert(
                        Attempt {
                            account: input.account,
                            login: login.clone(),
                        },
                        ATTEMPT_TTL,
                    )
                    .inspect_err(|_| login.end())?;
                Ok((ticket, challenge))
            })
            .await?
        }
    };
    Ok(([("x-login-attempt", ticket)], Json(challenge)))
}

#[derive(Serialize)]
struct Granted {
    access_token: String,
    expires_in: u64,
}

async fn finish(
    State(app): App,
    BearerId(id): BearerId,
    Json(response): Json<Response>,
) -> HttpResult<Json<Granted>> {
    let access_token = match &app.sessions {
        Sessions::Postgres(db) => {
            let (challenge, public_key) = db.challenge(id, response.nonce).await?;
            let (checked, valid) = run_bounded(app.clone(), move |_| {
                let message = challenge.signing_bytes().map_err(status)?;
                Ok((
                    challenge,
                    pqc_kit::verify(&public_key, &message, &response.signature),
                ))
            })
            .await?;
            if !valid {
                db.failed_proof(id).await?;
                return Err(StatusCode::UNAUTHORIZED);
            }
            db.consume_and_grant(id, &checked).await?
        }
        Sessions::Memory(tickets) => {
            let attempt = app
                .attempts
                .lock()
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                .get(&id)?
                .clone();
            let account = run_bounded(app.clone(), move |app| {
                app.accounts[&attempt.account]
                    .verify_for_session(&response, &attempt.login)
                    .map_err(status)?;
                attempt.login.end();
                app.attempts
                    .lock()
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                    .0
                    .remove(&id);
                Ok(attempt.account)
            })
            .await?;
            tickets
                .lock()
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                .insert(account, SESSION_TTL)?
        }
    };
    Ok(Json(Granted {
        access_token,
        expires_in: SESSION_TTL.as_secs(),
    }))
}

// The verifier serializes work per account. Keep lock waits and signature checks off the HTTP runtime.
async fn run_bounded<T: Send + 'static>(
    app: Arc<Service>,
    work: impl FnOnce(&Service) -> HttpResult<T> + Send + 'static,
) -> HttpResult<T> {
    let permit = app
        .workers
        .clone()
        .try_acquire_owned()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work(&app)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

#[derive(Serialize)]
struct Identity {
    account: String,
}

async fn me(State(app): App, BearerId(id): BearerId) -> HttpResult<Json<Identity>> {
    let account = app.sessions.lookup(id).await?;
    Ok(Json(Identity { account }))
}

async fn logout(State(app): App, BearerId(id): BearerId) -> HttpResult<StatusCode> {
    app.sessions.logout(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Enrollment {
    account: String,
    public_key: String,
}

impl Enrollment {
    fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if let Some("enroll" | "revoke" | "rotate") = args.first().and_then(|v| v.to_str()) {
        return enrollment::manage(&args).await.map_err(|error| {
            // Database diagnostics can include row values. Keep only the SQLSTATE for operators.
            match error.downcast_ref::<sqlx::Error>() {
                Some(sqlx::Error::Database(db)) => format!(
                    "registry database operation failed (SQLSTATE {})",
                    db.code().as_deref().unwrap_or("unknown")
                )
                .into(),
                Some(_) => "registry database operation failed".into(),
                None => error,
            }
        });
    }
    let port: u16 = env::var("PQC_LOGIN_PORT")
        .unwrap_or_else(|_| "8787".into())
        .parse()?;
    let bind: std::net::IpAddr = env::var("PQC_LOGIN_BIND")
        .unwrap_or_else(|_| "127.0.0.1".into())
        .parse()?;
    let listener = TcpListener::bind((bind, port)).await?;
    let addr = listener.local_addr()?;
    let audience = env::var("PQC_LOGIN_AUDIENCE").unwrap_or_else(|_| format!("http://{addr}"));
    let sessions = match env::var("PQC_LOGIN_DATABASE_URL") {
        Ok(url) => Sessions::postgres(&url, audience.clone()).await?,
        Err(env::VarError::NotPresent) => Sessions::memory(),
        Err(e) => return Err(e.into()),
    };
    let mut accounts = HashMap::new();
    if matches!(sessions, Sessions::Memory(_)) {
        let mut keys: HashMap<String, Vec<Vec<u8>>> = HashMap::new();
        for path in args {
            let record = Enrollment::read(Path::new(&path))?;
            keys.entry(record.account)
                .or_default()
                .push(hex::decode(record.public_key)?);
        }
        if keys.is_empty() {
            return Err("usage: pqc-login ENROLLMENT.json [...]".into());
        }
        for (name, keys) in keys {
            let verifier = DeviceVerifier::new(&name, &audience, VerifierKeyring::new(keys)?)?;
            accounts.insert(name, verifier);
        }
    } else if !args.is_empty() {
        eprintln!(
            "PostgreSQL uses the shared device registry. Import trusted files once with pqc-login enroll FILE."
        );
    }
    let app = Router::new()
        .route(
            "/login/challenge",
            post(start).layer(DefaultBodyLimit::max(2 * 1024)),
        )
        .route(
            "/login/verify",
            post(finish).layer(DefaultBodyLimit::max(16 * 1024)),
        )
        .route("/me", get(me))
        .route("/logout", post(logout))
        .layer(middleware::from_fn(|request, next: Next| async move {
            let mut response = next.run(request).await;
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }))
        .with_state(Arc::new(Service {
            accounts,
            attempts: Mutex::new(Tickets(HashMap::new())),
            sessions,
            workers: Arc::new(Semaphore::new(8)),
        }));
    println!("Listening on http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expired_ticket_cannot_authorize_and_is_reclaimed() {
        let mut table = Tickets(HashMap::new());
        let old = token_id(&table.insert("alice", Duration::ZERO).unwrap()).unwrap();
        assert_eq!(table.get(&old), Err(StatusCode::UNAUTHORIZED));
        let new = token_id(&table.insert("bob", SESSION_TTL).unwrap()).unwrap();
        assert!(!table.0.contains_key(&old));
        assert_eq!(table.get(&new), Ok(&"bob"));
    }
}
