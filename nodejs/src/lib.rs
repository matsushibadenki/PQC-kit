use napi::{
    Error, Result,
    bindgen_prelude::{Buffer, ClassInstance},
};
use napi_derive::napi;

fn failure(error: pqc_kit::Error) -> Error {
    Error::from_reason(error.to_string())
}

#[napi]
pub struct Recipient(pqc_kit::Recipient);

#[napi]
impl Recipient {
    #[napi(factory)]
    pub fn generate() -> Result<Self> {
        pqc_kit::Recipient::generate().map(Self).map_err(failure)
    }

    #[napi(factory)]
    pub fn from_seed(seed: &[u8]) -> Result<Self> {
        pqc_kit::Recipient::from_seed(seed)
            .map(Self)
            .map_err(failure)
    }

    #[napi]
    pub fn export_seed(&self) -> Buffer {
        self.0.export_seed().to_vec().into()
    }

    #[napi(getter)]
    pub fn public_key(&self) -> Buffer {
        self.0.public_key().into()
    }

    #[napi]
    pub fn open(&self, envelope: &[u8]) -> Result<Buffer> {
        self.0.open(envelope).map(Into::into).map_err(failure)
    }
}

#[napi]
pub fn seal(public_key: &[u8], plaintext: &[u8]) -> Result<Buffer> {
    pqc_kit::seal(public_key, plaintext)
        .map(Into::into)
        .map_err(failure)
}

#[napi]
pub struct RecipientKeyring(pqc_kit::RecipientKeyring);

#[napi]
impl RecipientKeyring {
    #[napi(constructor)]
    pub fn new(current: &Recipient, previous: Vec<ClassInstance<'_, Recipient>>) -> Self {
        Self(pqc_kit::RecipientKeyring::new(
            current.0.clone(),
            previous.iter().map(|key| key.0.clone()),
        ))
    }

    #[napi(getter)]
    pub fn public_key(&self) -> Buffer {
        self.0.public_key().into()
    }

    #[napi]
    pub fn open(&self, envelope: &[u8]) -> Result<Buffer> {
        self.0.open(envelope).map(Into::into).map_err(failure)
    }
}

#[napi]
pub struct Signer(pqc_kit::Signer);

#[napi]
impl Signer {
    #[napi(factory)]
    pub fn generate() -> Result<Self> {
        pqc_kit::Signer::generate().map(Self).map_err(failure)
    }

    #[napi(factory)]
    pub fn from_seed(seed: &[u8]) -> Result<Self> {
        pqc_kit::Signer::from_seed(seed).map(Self).map_err(failure)
    }

    #[napi]
    pub fn export_seed(&self) -> Buffer {
        self.0.export_seed().to_vec().into()
    }

    #[napi(getter)]
    pub fn public_key(&self) -> Buffer {
        self.0.public_key().into()
    }

    #[napi]
    pub fn sign(&self, message: &[u8]) -> Result<Buffer> {
        self.0.sign(message).map(Into::into).map_err(failure)
    }
}

#[napi]
pub fn verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    pqc_kit::verify(public_key, message, signature)
}
