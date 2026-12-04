use pqc_kit::{
    Signer, VerifierKeyring,
    device_auth::{AuthError, Challenge, DeviceVerifier, Response},
    signer_key_id,
};
use std::{sync::Barrier, thread};

const ACCOUNT: &str = "alice";
const FILES: &str = "files.example";
const MAIL: &str = "mail.example";

fn verifier(signer: &Signer, service: &str) -> DeviceVerifier {
    DeviceVerifier::new(
        ACCOUNT,
        service,
        VerifierKeyring::new([signer.public_key()]).unwrap(),
    )
    .unwrap()
}

fn issue(verifier: &DeviceVerifier, signer: &Signer) -> Challenge {
    verifier
        .issue(signer_key_id(&signer.public_key()).unwrap())
        .unwrap()
}

#[test]
fn rejects_a_different_service_on_both_ends() {
    let signer = Signer::generate().unwrap();
    let files = verifier(&signer, FILES);
    let mail = verifier(&signer, MAIL);
    let challenge = issue(&files, &signer);
    assert!(matches!(
        challenge.respond(&signer, ACCOUNT, MAIL),
        Err(AuthError::Rejected)
    ));
    let valid = challenge.respond(&signer, ACCOUNT, FILES).unwrap();
    assert_eq!(mail.verify(&valid), Err(AuthError::Rejected));

    // A real signature on another audience also fails with a known, live nonce.
    let changed = Challenge {
        audience: MAIL.into(),
        ..challenge.clone()
    };
    let other = changed.respond(&signer, ACCOUNT, MAIL).unwrap();
    assert_eq!(files.verify(&other), Err(AuthError::Rejected));
    let changed = Challenge {
        account: "another account".into(),
        ..challenge
    };
    let other = changed.respond(&signer, "another account", FILES).unwrap();
    assert_eq!(files.verify(&other), Err(AuthError::Rejected));
    assert_eq!(files.verify(&valid), Ok(()));
}

#[test]
fn replacing_enrollments_revokes_pending_responses_only_for_removed_keys() {
    let old = Signer::generate().unwrap();
    let kept = Signer::generate().unwrap();
    let old_id = signer_key_id(&old.public_key()).unwrap();
    let both = || VerifierKeyring::new([old.public_key(), kept.public_key()]).unwrap();
    let verifier = DeviceVerifier::new(ACCOUNT, FILES, both()).unwrap();
    let old_response = issue(&verifier, &old)
        .respond(&old, ACCOUNT, FILES)
        .unwrap();
    let kept_response = issue(&verifier, &kept)
        .respond(&kept, ACCOUNT, FILES)
        .unwrap();
    verifier
        .replace_keys(VerifierKeyring::new([kept.public_key()]).unwrap())
        .unwrap();
    assert!(matches!(verifier.issue(old_id), Err(AuthError::Rejected)));
    assert_eq!(verifier.verify(&old_response), Err(AuthError::Rejected));
    assert_eq!(verifier.verify(&kept_response), Ok(()));
    verifier.replace_keys(both()).unwrap();
    assert_eq!(verifier.verify(&old_response), Err(AuthError::Rejected));
    let fresh = issue(&verifier, &old)
        .respond(&old, ACCOUNT, FILES)
        .unwrap();
    assert_eq!(verifier.verify(&fresh), Ok(()));
}

#[test]
fn simultaneous_submissions_accept_exactly_one() {
    let signer = Signer::generate().unwrap();
    let verifier = verifier(&signer, FILES);
    let response = issue(&verifier, &signer)
        .respond(&signer, ACCOUNT, FILES)
        .unwrap();
    let gate = Barrier::new(16);
    thread::scope(|scope| {
        let workers: Vec<_> = (0..16)
            .map(|_| {
                scope.spawn(|| {
                    gate.wait();
                    verifier.verify(&response)
                })
            })
            .collect();
        let outcomes: Vec<_> = workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect();
        assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            outcomes
                .iter()
                .filter(|r| **r == Err(AuthError::Rejected))
                .count(),
            15
        );
    });
    assert_eq!(verifier.verify(&response), Err(AuthError::Rejected));
}

#[test]
fn frozen_challenge_matches_independent_encoding_and_signature() {
    #[derive(serde::Deserialize)]
    struct Vector {
        challenge: Challenge,
        signing_bytes_hex: String,
    }
    let vector: Vector = serde_json::from_str(include_str!("vectors/device-auth-v1.json")).unwrap();
    let bytes = vector.challenge.signing_bytes().unwrap();
    assert_eq!(hex::encode(&bytes), vector.signing_bytes_hex);
    let keys = VerifierKeyring::new([include_bytes!(
        "../../swift/Tests/PQCKitTests/Profile1/signer.pub"
    )])
    .unwrap();
    assert!(keys.verify(
        &vector.challenge.key_id,
        &bytes,
        include_bytes!("vectors/device-auth-v1.sig")
    ));
}

#[test]
fn serde_round_trip_through_public_api() {
    let signer = Signer::generate().unwrap();
    let verifier = verifier(&signer, FILES);
    let challenge = issue(&verifier, &signer);
    let wire = serde_json::to_vec(&challenge).unwrap();
    let received: Challenge = serde_json::from_slice(&wire).unwrap();
    let response = received.respond(&signer, ACCOUNT, FILES).unwrap();
    let wire = serde_json::to_vec(&response).unwrap();
    let received: Response = serde_json::from_slice(&wire).unwrap();
    assert_eq!(verifier.verify(&received), Ok(()));
}
