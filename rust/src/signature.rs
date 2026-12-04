use crate::Error;
use aws_lc_rs::{
    digest, rand,
    signature::{self, Ed25519KeyPair, KeyPair, PqdsaKeyPair, UnparsedPublicKey},
};
use zeroize::Zeroizing;

const PREFIX: &[u8] = b"PQCS\x01\x01";
const ED_LEN: usize = 64;
const PQ_LEN: usize = 3309;

pub struct Signer {
    seed: Zeroizing<[u8; 64]>,
    ed: Ed25519KeyPair,
    pq: PqdsaKeyPair,
}

impl Signer {
    pub fn generate() -> Result<Self, Error> {
        let mut seed = Zeroizing::new([0; 64]);
        rand::fill(&mut seed[..])?;
        Self::from_seed(&seed[..])
    }

    pub fn from_seed(seed: &[u8]) -> Result<Self, Error> {
        let seed = Zeroizing::new(<[u8; 64]>::try_from(seed).map_err(|_| Error::InvalidKey)?);
        let ed = Ed25519KeyPair::from_seed_unchecked(&seed[..32]).map_err(|_| Error::InvalidKey)?;
        let pq = PqdsaKeyPair::from_seed(&signature::ML_DSA_65_SIGNING, &seed[32..])
            .map_err(|_| Error::InvalidKey)?;
        Ok(Self { seed, ed, pq })
    }

    pub fn export_seed(&self) -> Zeroizing<[u8; 64]> {
        self.seed.clone()
    }

    pub fn public_key(&self) -> Vec<u8> {
        [self.ed.public_key().as_ref(), self.pq.public_key().as_ref()].concat()
    }

    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        let data = transcript(&self.public_key(), message);
        let mut signature = Vec::with_capacity(PREFIX.len() + ED_LEN + PQ_LEN);
        signature.extend_from_slice(PREFIX);
        signature.extend_from_slice(self.ed.try_sign(&data)?.as_ref());
        let pq_offset = signature.len();
        signature.resize(pq_offset + PQ_LEN, 0);
        self.pq.sign(&data, &mut signature[pq_offset..])?;
        Ok(signature)
    }
}

fn transcript(public_key: &[u8], message: &[u8]) -> Zeroizing<Vec<u8>> {
    Zeroizing::new(
        [
            PREFIX,
            digest::digest(&digest::SHA256, public_key).as_ref(),
            message,
        ]
        .concat(),
    )
}

pub fn verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    if public_key.len() != 32 + 1952
        || signature.len() != PREFIX.len() + ED_LEN + PQ_LEN
        || !signature.starts_with(PREFIX)
    {
        return false;
    }
    let data = transcript(public_key, message);
    let (ed, pq) = signature[PREFIX.len()..].split_at(ED_LEN);
    UnparsedPublicKey::new(&signature::ED25519, &public_key[..32])
        .verify(&data, ed)
        .is_ok()
        && UnparsedPublicKey::new(&signature::ML_DSA_65, &public_key[32..])
            .verify(&data, pq)
            .is_ok()
}
