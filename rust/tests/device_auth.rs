use pqc_kit::{
    Signer, VerifierKeyring,
    device_auth::{AuthError, Challenge, DeviceVerifier, LoginSession, Response},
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
    let login = LoginSession::generate().unwrap();
    let old_login_response = verifier
        .issue_for_session(old_id, &login)
        .unwrap()
        .respond(&old, ACCOUNT, FILES)
        .unwrap();
    verifier
        .replace_keys(VerifierKeyring::new([kept.public_key()]).unwrap())
        .unwrap();
    assert!(matches!(verifier.issue(old_id), Err(AuthError::Rejected)));
    assert_eq!(verifier.verify(&old_response), Err(AuthError::Rejected));
    assert_eq!(verifier.verify(&kept_response), Ok(()));
    verifier.replace_keys(both()).unwrap();
    assert_eq!(
        verifier.verify_for_session(&old_login_response, &login),
        Err(AuthError::Rejected)
    );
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

#[derive(serde::Deserialize)]
struct ChallengeVector {
    challenge: Challenge,
    signing_bytes_hex: String,
}

fn frozen_vector() -> ChallengeVector {
    serde_json::from_str(include_str!("vectors/device-auth-v1.json")).unwrap()
}

#[test]
fn frozen_challenge_matches_independent_encoding_and_signature() {
    let vector = frozen_vector();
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

#[test]
fn session_bound_responses_only_work_in_the_issuing_login() {
    let device = Signer::generate().unwrap();
    let verifier = verifier(&device, FILES);
    let key_id = signer_key_id(&device.public_key()).unwrap();
    let first = LoginSession::generate().unwrap();
    let second = LoginSession::generate().unwrap();
    let respond = |session| {
        verifier
            .issue_for_session(key_id, session)
            .unwrap()
            .respond(&device, ACCOUNT, FILES)
            .unwrap()
    };
    let first_response = respond(&first);
    let second_response = respond(&second);
    assert_eq!(
        verifier.verify_for_session(&first_response, &second),
        Err(AuthError::Rejected)
    );
    assert_eq!(
        verifier.verify_for_session(&second_response, &first),
        Err(AuthError::Rejected)
    );
    assert_eq!(verifier.verify(&first_response), Err(AuthError::Rejected));

    let mut invalid = first_response.clone();
    invalid.signature.clear();
    assert_eq!(
        verifier.verify_for_session(&invalid, &first),
        Err(AuthError::Rejected)
    );
    assert_eq!(
        verifier.verify_for_session(&first_response, &first.clone()),
        Ok(())
    );
    assert_eq!(
        verifier.verify_for_session(&first_response, &first),
        Err(AuthError::Rejected)
    );
    assert_eq!(
        verifier.verify_for_session(&second_response, &second),
        Ok(())
    );

    let unbound = issue(&verifier, &device)
        .respond(&device, ACCOUNT, FILES)
        .unwrap();
    assert_eq!(
        verifier.verify_for_session(&unbound, &first),
        Err(AuthError::Rejected)
    );
    assert_eq!(verifier.verify(&unbound), Ok(()));
}

#[test]
fn concurrent_logins_accept_one_submission_in_the_issuing_session() {
    let signer = Signer::generate().unwrap();
    let verifier = verifier(&signer, FILES);
    let owner = LoginSession::generate().unwrap();
    let other = LoginSession::generate().unwrap();
    let key_id = signer_key_id(&signer.public_key()).unwrap();
    let response = verifier
        .issue_for_session(key_id, &owner)
        .unwrap()
        .respond(&signer, ACCOUNT, FILES)
        .unwrap();
    let barrier = Barrier::new(16);
    thread::scope(|scope| {
        let mut workers = Vec::new();
        for index in 0..16 {
            let is_owner = index % 2 == 0;
            let session = if is_owner { &owner } else { &other };
            let (barrier, verifier, response) = (&barrier, &verifier, &response);
            workers.push(scope.spawn(move || {
                barrier.wait();
                (is_owner, verifier.verify_for_session(response, session))
            }));
        }
        let mut accepted = 0;
        for worker in workers {
            match worker.join().unwrap() {
                (true, Ok(())) => accepted += 1,
                (_, Err(AuthError::Rejected)) => (),
                result => panic!("unexpected login verification outcome {result:?}"),
            }
        }
        assert_eq!(accepted, 1);
    });
}

#[test]
fn ending_login_invalidates_all_its_challenges_and_clones() {
    let device = Signer::generate().unwrap();
    let verifier = verifier(&device, FILES);
    let key_id = signer_key_id(&device.public_key()).unwrap();
    let login = LoginSession::generate().unwrap();
    let request = login.clone();
    let other = LoginSession::generate().unwrap();
    let response = |session| {
        verifier
            .issue_for_session(key_id, session)
            .unwrap()
            .respond(&device, ACCOUNT, FILES)
            .unwrap()
    };
    let first = response(&login);
    let second = response(&request);
    let still_active = response(&other);
    let unbound = issue(&verifier, &device)
        .respond(&device, ACCOUNT, FILES)
        .unwrap();
    request.end();
    login.end();

    assert!(matches!(
        verifier.issue_for_session(key_id, &request),
        Err(AuthError::Rejected)
    ));
    assert_eq!(
        verifier.verify_for_session(&first, &request),
        Err(AuthError::Rejected)
    );
    assert_eq!(
        verifier.verify_for_session(&second, &login),
        Err(AuthError::Rejected)
    );
    assert_eq!(verifier.verify_for_session(&still_active, &other), Ok(()));
    assert_eq!(verifier.verify(&unbound), Ok(()));
    assert_eq!(
        verifier.verify_for_session(&response(&other), &other),
        Ok(())
    );
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "runs the Swift package on macOS with CryptoKit PQC support"]
fn swift_client_exchange() {
    use std::{path::Path, process::Command};

    let swift = Path::new(env!("CARGO_MANIFEST_DIR")).join("../swift");
    // Build before issuance so cold build time is outside the live challenge's 120-second window.
    assert!(
        Command::new("swift")
            .args(["build", "--build-tests"])
            .current_dir(&swift)
            .status()
            .unwrap()
            .success()
    );
    check_client_exchange(|dir| {
        assert!(
            Command::new("swift")
                .args([
                    "test",
                    "--skip-build",
                    "--filter",
                    "DeviceAuthTests.testRustExchange"
                ])
                .current_dir(swift)
                .env("PQC_DEVICE_AUTH_EXCHANGE", dir)
                .status()
                .unwrap()
                .success()
        );
    });
}

#[test]
#[ignore = "build the Node addon before running the cross-language exchange"]
fn node_client_exchange() {
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/node-device-auth.cjs");
    check_client_exchange(|dir| {
        assert!(
            std::process::Command::new("node")
                .arg(script)
                .arg(dir)
                .status()
                .unwrap()
                .success()
        );
    });
}

#[test]
#[ignore = "run android/test-emulator.py with the installed arm64 Java sample"]
fn android_client_exchange() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use std::{env, fs, process::Command};

    let serial = env::var("PQC_ANDROID_SERIAL").unwrap();
    check_client_exchange(|dir| {
        let mut adb = Command::new("adb");
        adb.args(["-s", &serial, "shell", "am", "instrument", "-w"]);
        for name in ["frozen", "live"] {
            let json = fs::read(dir.join(format!("{name}.challenge"))).unwrap();
            adb.args(["-e", name, &STANDARD.encode(json)]);
        }
        let output = adb
            .arg("org.pqckit.sample.test/org.pqckit.sample.Profile1Instrumentation")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report = std::str::from_utf8(&output.stdout).unwrap();
        assert!(
            report
                .lines()
                .any(|line| line == "INSTRUMENTATION_CODE: -1"),
            "{report}"
        );
        for name in ["frozen", "live"] {
            let prefix = format!("INSTRUMENTATION_RESULT: {name}=");
            let encoded = report
                .lines()
                .find_map(|line| line.strip_prefix(&prefix))
                .unwrap();
            fs::write(
                dir.join(format!("{name}.response")),
                STANDARD.decode(encoded).unwrap(),
            )
            .unwrap();
        }
    });
}

fn check_client_exchange(run_client: impl FnOnce(&std::path::Path)) {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let account = "device-鍵";
    let public_key = include_bytes!("../../swift/Tests/PQCKitTests/Profile1/signer.pub");
    let keys = VerifierKeyring::new([public_key]).unwrap();
    let fixture = frozen_vector();
    let frozen = fixture.challenge;
    let expected_bytes = hex::decode(fixture.signing_bytes_hex).unwrap();
    let verifier = DeviceVerifier::new(account, FILES, keys).unwrap();
    let login = LoginSession::generate().unwrap();
    let live = verifier
        .issue_for_session(signer_key_id(public_key).unwrap(), &login)
        .unwrap();

    for (name, challenge) in [("frozen", &frozen), ("live", &live)] {
        fs::write(
            dir.path().join(format!("{name}.challenge")),
            serde_json::to_vec(challenge).unwrap(),
        )
        .unwrap();
    }
    run_client(dir.path());
    let response = |name: &str| -> Response {
        serde_json::from_slice(&fs::read(dir.path().join(format!("{name}.response"))).unwrap())
            .unwrap()
    };
    let frozen_response = response("frozen");
    assert_eq!(frozen_response.nonce, frozen.nonce);
    assert!(pqc_kit::verify(
        public_key,
        &expected_bytes,
        &frozen_response.signature
    ));
    let live_response = response("live");
    assert_eq!(
        verifier.verify_for_session(&live_response, &LoginSession::generate().unwrap()),
        Err(AuthError::Rejected)
    );
    assert_eq!(verifier.verify_for_session(&live_response, &login), Ok(()));
    assert_eq!(
        verifier.verify_for_session(&live_response, &login),
        Err(AuthError::Rejected)
    );
}
