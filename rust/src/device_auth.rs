//! Experimental challenge–response for a single enrolled account and service.
//! Share one verifier across requests. Challenge state is process-local.
use crate::{Signer, VerifierKeyring, signer_key_id};
use aws_lc_rs::rand;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fmt,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const PURPOSE: &[u8] = b"PQC-Kit/device-auth\0";
const VERSION: u8 = 1;
const TTL: u64 = 120;
const MAX_PENDING: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthError {
    InvalidContext,
    Rejected,
    Capacity,
    Unavailable,
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidContext => "invalid device authentication context",
            Self::Rejected => "device authentication rejected",
            Self::Capacity => "too many outstanding device challenges",
            Self::Unavailable => "device authentication unavailable",
        })
    }
}
impl std::error::Error for AuthError {}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub version: u8,
    pub nonce: [u8; 32],
    pub key_id: [u8; 32],
    pub issued_at: u64,
    pub expires_at: u64,
    pub account: String,
    pub audience: String,
}

fn valid_name(value: &str) -> bool {
    (1..=255).contains(&value.len())
}

impl Challenge {
    /// Profile 1 message bytes. Timestamps are Unix seconds and lengths count UTF-8 bytes.
    pub fn signing_bytes(&self) -> Result<Vec<u8>, AuthError> {
        if self.version != VERSION
            || !valid_name(&self.account)
            || !valid_name(&self.audience)
            || self.expires_at.checked_sub(self.issued_at) != Some(TTL)
        {
            return Err(AuthError::InvalidContext);
        }
        let mut bytes = PURPOSE.to_vec();
        bytes.push(self.version);
        bytes.extend_from_slice(&self.nonce);
        bytes.extend_from_slice(&self.key_id);
        bytes.extend_from_slice(&self.issued_at.to_be_bytes());
        bytes.extend_from_slice(&self.expires_at.to_be_bytes());
        for name in [&self.account, &self.audience] {
            bytes.push(name.len() as u8);
            bytes.extend_from_slice(name.as_bytes());
        }
        Ok(bytes)
    }

    /// Supply locally configured context and a signing key dedicated to device authentication.
    pub fn respond(
        &self,
        signer: &Signer,
        expected_account: &str,
        expected_audience: &str,
    ) -> Result<Response, AuthError> {
        if self.account != expected_account
            || self.audience != expected_audience
            || signer_key_id(&signer.public_key()).map_err(|_| AuthError::Unavailable)?
                != self.key_id
        {
            return Err(AuthError::Rejected);
        }
        Ok(Response {
            nonce: self.nonce,
            signature: signer
                .sign(&self.signing_bytes()?)
                .map_err(|_| AuthError::Unavailable)?,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub nonce: [u8; 32],
    pub signature: Vec<u8>,
}

struct Pending {
    challenge: Challenge,
    started: Instant,
}

impl Pending {
    fn expired(&self, now: u64) -> bool {
        now >= self.challenge.expires_at || self.started.elapsed() >= Duration::from_secs(TTL)
    }
}

struct State {
    keys: VerifierKeyring,
    pending: HashMap<[u8; 32], Pending>,
}

/// One relying service's verification state for one account.
pub struct DeviceVerifier {
    account: String,
    audience: String,
    state: Mutex<State>,
}

fn unix_seconds() -> Result<u64, AuthError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|t| t.as_secs())
        .map_err(|_| AuthError::Unavailable)
}

impl DeviceVerifier {
    pub fn new(account: &str, audience: &str, keys: VerifierKeyring) -> Result<Self, AuthError> {
        if !valid_name(account) || !valid_name(audience) {
            return Err(AuthError::InvalidContext);
        }
        Ok(Self {
            account: account.to_owned(),
            audience: audience.to_owned(),
            state: Mutex::new(State {
                keys,
                pending: HashMap::new(),
            }),
        })
    }

    fn state(&self) -> Result<MutexGuard<'_, State>, AuthError> {
        self.state.lock().map_err(|_| AuthError::Unavailable)
    }

    /// Apply the host's latest enrollment policy and invalidate challenges for removed keys.
    pub fn replace_keys(&self, keys: VerifierKeyring) -> Result<(), AuthError> {
        let mut state = self.state()?;
        state
            .pending
            .retain(|_, p| keys.contains(&p.challenge.key_id));
        state.keys = keys;
        Ok(())
    }

    pub fn issue(&self, key_id: [u8; 32]) -> Result<Challenge, AuthError> {
        let mut state = self.state()?;
        if !state.keys.contains(&key_id) {
            return Err(AuthError::Rejected);
        }
        let now = unix_seconds()?;
        state.pending.retain(|_, p| !p.expired(now));
        if state.pending.len() >= MAX_PENDING {
            return Err(AuthError::Capacity);
        }
        let mut nonce = [0; 32];
        rand::fill(&mut nonce).map_err(|_| AuthError::Unavailable)?;
        if state.pending.contains_key(&nonce) {
            return Err(AuthError::Unavailable);
        }
        let challenge = Challenge {
            version: VERSION,
            nonce,
            key_id,
            issued_at: now,
            expires_at: now.checked_add(TTL).ok_or(AuthError::Unavailable)?,
            account: self.account.clone(),
            audience: self.audience.clone(),
        };
        state.pending.insert(
            nonce,
            Pending {
                challenge: challenge.clone(),
                started: Instant::now(),
            },
        );
        Ok(challenge)
    }

    /// Success consumes the nonce. Validation, key changes and consumption serialize per account.
    pub fn verify(&self, response: &Response) -> Result<(), AuthError> {
        self.verify_with_clock(response, unix_seconds)
    }

    fn verify_with_clock(
        &self,
        response: &Response,
        clock: impl FnOnce() -> Result<u64, AuthError>,
    ) -> Result<(), AuthError> {
        let mut state = self.state()?;
        let pending = state
            .pending
            .get(&response.nonce)
            .ok_or(AuthError::Rejected)?;
        let challenge = &pending.challenge;
        let valid = state.keys.verify(
            &challenge.key_id,
            &challenge.signing_bytes()?,
            &response.signature,
        );
        // Check expiry at commit time, including time spent waiting or verifying.
        let now = clock()?;
        if pending.expired(now) {
            state.pending.remove(&response.nonce);
            return Err(AuthError::Rejected);
        }
        if !valid || now < challenge.issued_at {
            return Err(AuthError::Rejected);
        }
        state.pending.remove(&response.nonce);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_is_exclusive_at_commit() {
        let signer = Signer::generate().unwrap();
        let key = signer.public_key();
        let verifier =
            DeviceVerifier::new("alice", "files", VerifierKeyring::new([&key]).unwrap()).unwrap();
        let issue = || {
            let challenge = verifier.issue(signer_key_id(&key).unwrap()).unwrap();
            let response = challenge.respond(&signer, "alice", "files").unwrap();
            (challenge.expires_at, response)
        };
        let (deadline, response) = issue();
        assert_eq!(
            verifier.verify_with_clock(&response, || Ok(deadline - 1)),
            Ok(())
        );
        for delta in [0, 1] {
            let (deadline, response) = issue();
            assert_eq!(
                verifier.verify_with_clock(&response, || Ok(deadline + delta)),
                Err(AuthError::Rejected)
            );
            // A clock correction cannot restore the expired challenge.
            assert_eq!(verifier.verify(&response), Err(AuthError::Rejected));
        }
    }
}
