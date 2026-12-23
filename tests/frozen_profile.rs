use pqc_kit::{
    Error, Recipient, RecipientKeyring, Signer, VerifierKeyring, seal, signer_key_id, verify,
};
use serde::Deserialize;

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("../swift/Tests/PQCKitTests/Profile1/", $name))
    };
}

#[derive(Deserialize)]
struct Conformance {
    #[serde(rename = "schemaVersion")]
    schema_version: u8,
    profile: u8,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    operation: Operation,
    expected: Expected,
    mutation: Mutation,
    at: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Operation {
    Open,
    Verify,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Expected {
    Plaintext,
    Valid,
    Reject,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Mutation {
    Original,
    Flip,
    Truncate,
    AppendZero,
    FlipMessage,
    TruncateKey,
}

#[test]
fn shared_profile1_conformance() {
    let corpus: Conformance = serde_json::from_slice(fixture!("conformance-v1.json")).unwrap();
    assert_eq!((corpus.schema_version, corpus.profile), (1, 1));
    assert!(!corpus.cases.is_empty());
    let recipient = Recipient::from_seed(fixture!("recipient.seed")).unwrap();
    for case in corpus.cases {
        let envelope = fixture!("envelope.bin").as_slice();
        let original = match case.operation {
            Operation::Open => envelope,
            Operation::Verify => fixture!("signature.bin"),
        };
        let mut input = original.to_vec();
        let mut message = envelope.to_vec();
        let mut key = fixture!("signer.pub").to_vec();
        match case.mutation {
            Mutation::Original => (),
            Mutation::Flip => input[case.at.unwrap()] ^= 1,
            Mutation::Truncate => input = input[..case.at.unwrap()].to_vec(),
            Mutation::AppendZero => input.push(0),
            Mutation::FlipMessage => message[case.at.unwrap()] ^= 1,
            Mutation::TruncateKey => key = key[..case.at.unwrap()].to_vec(),
        }
        match (case.operation, case.expected) {
            (Operation::Open, Expected::Plaintext) => {
                assert_eq!(
                    recipient.open(&input).as_deref(),
                    Ok(fixture!("plaintext.bin").as_slice()),
                    "{}",
                    case.id
                );
            }
            (Operation::Open, Expected::Reject) => {
                assert_eq!(
                    recipient.open(&input),
                    Err(Error::InvalidEnvelope),
                    "{}",
                    case.id
                );
            }
            (Operation::Verify, expected @ (Expected::Valid | Expected::Reject)) => assert_eq!(
                verify(&key, &message, &input),
                matches!(expected, Expected::Valid),
                "{}",
                case.id
            ),
            _ => panic!("invalid expected outcome for {}", case.id),
        }
    }
}

#[test]
#[ignore = "run android/test-emulator.py to obtain an installed Java consumer's reply"]
fn android_profile1_reply() {
    let dir = std::path::PathBuf::from(std::env::var_os("PQC_ANDROID_EXCHANGE").unwrap());
    let envelope = std::fs::read(dir.join("android.envelope")).unwrap();
    let signature = std::fs::read(dir.join("android.signature")).unwrap();
    assert_ne!(envelope, fixture!("envelope.bin").as_slice());
    assert!(verify(fixture!("signer.pub"), &envelope, &signature));
    let recipient = Recipient::from_seed(fixture!("recipient.seed")).unwrap();
    assert_eq!(
        recipient.open(&envelope).unwrap(),
        fixture!("plaintext.bin").as_slice()
    );
}

#[test]
fn frozen_profile_survives_recipient_rotation() {
    let old = Recipient::from_seed(fixture!("recipient.seed")).unwrap();
    let signer = Signer::from_seed(fixture!("signer.seed")).unwrap();
    let envelope = fixture!("envelope.bin");
    assert_eq!(old.public_key(), fixture!("recipient.pub").as_slice());
    assert_eq!(signer.public_key(), fixture!("signer.pub").as_slice());
    assert!(verify(
        fixture!("signer.pub"),
        envelope,
        fixture!("signature.bin")
    ));
    assert_eq!(
        old.open(envelope).unwrap(),
        fixture!("plaintext.bin").as_slice()
    );
    let current = Recipient::generate().unwrap();
    let retired = RecipientKeyring::new(current.clone(), []);
    let unsupported = include_bytes!("../swift/Tests/PQCKitTests/XWing/unsupported-suite.bin");
    assert_eq!(old.open(unsupported), Err(Error::InvalidEnvelope));
    let ring = RecipientKeyring::new(current.clone(), [old.clone(), old]);
    assert_eq!(ring.open(unsupported), Err(Error::InvalidEnvelope));
    assert_eq!(ring.public_key(), current.public_key());
    assert_eq!(
        ring.open(&seal(&ring.public_key(), b"new").unwrap())
            .unwrap(),
        b"new"
    );
    assert_eq!(
        ring.open(envelope).unwrap(),
        fixture!("plaintext.bin").as_slice()
    );
    assert_eq!(retired.open(envelope), Err(Error::InvalidEnvelope));
    let mut relabeled = envelope.to_vec();
    let current_envelope = seal(&ring.public_key(), b"").unwrap();
    relabeled[6..38].copy_from_slice(&current_envelope[6..38]);
    assert_eq!(ring.open(&relabeled), Err(Error::InvalidEnvelope));
    assert_eq!(ring.open(&envelope[..38]), Err(Error::InvalidEnvelope));
}

#[test]
fn frozen_signature_survives_only_while_its_key_is_trusted() {
    let old = fixture!("signer.pub").as_slice();
    let message = fixture!("envelope.bin");
    let signature = fixture!("signature.bin");
    let current = Signer::generate().unwrap();
    let key = current.public_key();
    let id = signer_key_id(old).unwrap();
    assert_eq!(
        hex::encode(id),
        "8cd10c2cc5ca933652c2d40496887e0f5d58901a65b0cdbaf2f73663488f1284"
    );
    let ring = VerifierKeyring::new([key.as_slice(), old, old]).unwrap();
    let current_id = signer_key_id(&key).unwrap();
    assert!(ring.verify(&current_id, message, &current.sign(message).unwrap()));
    assert!(ring.verify(&id, message, signature));
    for wrong in [&current_id[..], &id[..8], &[0; 32]] {
        assert!(!ring.verify(wrong, message, signature));
    }
    assert!(!ring.verify(&id, b"changed", signature));
    assert!(
        !VerifierKeyring::new([&key])
            .unwrap()
            .verify(&id, message, signature)
    );
    assert_eq!(signer_key_id(&old[..32]), Err(Error::InvalidKey));
    assert!(matches!(
        VerifierKeyring::new([old, &old[..32]]),
        Err(Error::InvalidKey)
    ));
}
