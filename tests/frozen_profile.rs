use pqc_kit::{Recipient, Signer, seal, verify};

#[test]
fn frozen_profile_survives_recipient_rotation() {
    use pqc_kit::{Error, RecipientKeyring};
    macro_rules! fixture {
        ($name:literal) => {
            include_bytes!(concat!("../swift/Tests/PQCKitTests/Profile1/", $name))
        };
    }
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
    let ring = RecipientKeyring::new(current.clone(), [old.clone(), old]);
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
