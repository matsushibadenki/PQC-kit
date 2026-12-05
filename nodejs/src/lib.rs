use napi::{
    Env, Error, Result, Task,
    bindgen_prelude::{AsyncTask, Buffer, ClassInstance, ToNapiValue, TypeName, Utf16String},
};
use napi_derive::napi;
use pqc_kit::device_auth::Challenge;
use std::sync::Arc;
use zeroize::Zeroizing;

type Job<T> = Box<dyn FnOnce() -> Result<T> + Send>;

// The worker consumes the captured inputs, including the zeroizing message buffers.
pub struct CryptoTask<T>(Option<Job<T>>);

impl<T: Send + ToNapiValue + TypeName + 'static> Task for CryptoTask<T> {
    type Output = T;
    type JsValue = T;

    fn compute(&mut self) -> Result<T> {
        let job = self
            .0
            .take()
            .ok_or_else(|| Error::from_reason("task already executed"))?;
        job()
    }

    fn resolve(&mut self, _: Env, output: T) -> Result<T> {
        Ok(output)
    }
}

fn work<T: Send + ToNapiValue + TypeName + 'static>(
    compute: impl FnOnce() -> Result<T> + Send + 'static,
) -> AsyncTask<CryptoTask<T>> {
    AsyncTask::new(CryptoTask(Some(Box::new(compute))))
}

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

    #[napi]
    pub fn open_async(&self, envelope: &[u8]) -> AsyncTask<CryptoTask<Buffer>> {
        let key = self.0.clone();
        let envelope = envelope.to_vec();
        work(move || key.open(&envelope).map(Into::into).map_err(failure))
    }
}

#[napi]
pub fn seal(public_key: &[u8], plaintext: &[u8]) -> Result<Buffer> {
    pqc_kit::seal(public_key, plaintext)
        .map(Into::into)
        .map_err(failure)
}

#[napi]
pub fn seal_async(public_key: &[u8], plaintext: &[u8]) -> AsyncTask<CryptoTask<Buffer>> {
    let key = public_key.to_vec();
    let plaintext = Zeroizing::new(plaintext.to_vec());
    work(move || seal(&key, &plaintext))
}

#[napi]
pub struct RecipientKeyring(Arc<pqc_kit::RecipientKeyring>);

#[napi]
impl RecipientKeyring {
    #[napi(constructor)]
    pub fn new(current: &Recipient, previous: Vec<ClassInstance<'_, Recipient>>) -> Self {
        Self(Arc::new(pqc_kit::RecipientKeyring::new(
            current.0.clone(),
            previous.iter().map(|key| key.0.clone()),
        )))
    }

    #[napi(getter)]
    pub fn public_key(&self) -> Buffer {
        self.0.public_key().into()
    }

    #[napi]
    pub fn open(&self, envelope: &[u8]) -> Result<Buffer> {
        self.0.open(envelope).map(Into::into).map_err(failure)
    }

    #[napi]
    pub fn open_async(&self, envelope: &[u8]) -> AsyncTask<CryptoTask<Buffer>> {
        let key = Arc::clone(&self.0);
        let envelope = envelope.to_vec();
        work(move || key.open(&envelope).map(Into::into).map_err(failure))
    }
}

#[napi]
pub struct Signer(Arc<pqc_kit::Signer>);

fn device_response(
    signer: &pqc_kit::Signer,
    json: &[u8],
    account: Utf16String,
    audience: Utf16String,
) -> Result<Buffer> {
    let challenge = Challenge::from_json(json)
        .map_err(|_| Error::from_reason("invalid device challenge JSON"))?;
    // Reject unpaired JS surrogates instead of replacing them in a trusted identity.
    let context = |value: &Utf16String| {
        String::from_utf16(value)
            .map_err(|_| Error::from_reason("invalid device authentication context"))
    };
    let response = challenge
        .respond(signer, &context(&account)?, &context(&audience)?)
        .map_err(|e| Error::from_reason(e.to_string()))?;
    serde_json::to_vec(&response)
        .map(Into::into)
        .map_err(|e| Error::from_reason(e.to_string()))
}

#[napi]
impl Signer {
    #[napi(factory)]
    pub fn generate() -> Result<Self> {
        pqc_kit::Signer::generate()
            .map(Arc::new)
            .map(Self)
            .map_err(failure)
    }

    #[napi(factory)]
    pub fn from_seed(seed: &[u8]) -> Result<Self> {
        pqc_kit::Signer::from_seed(seed)
            .map(Arc::new)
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
    pub fn sign(&self, message: &[u8]) -> Result<Buffer> {
        self.0.sign(message).map(Into::into).map_err(failure)
    }

    #[napi]
    pub fn sign_async(&self, message: &[u8]) -> AsyncTask<CryptoTask<Buffer>> {
        let signer = Arc::clone(&self.0);
        let message = Zeroizing::new(message.to_vec());
        work(move || signer.sign(&message).map(Into::into).map_err(failure))
    }

    #[napi]
    pub fn respond(
        &self,
        challenge_json: &[u8],
        expected_account: Utf16String,
        expected_audience: Utf16String,
    ) -> Result<Buffer> {
        device_response(&self.0, challenge_json, expected_account, expected_audience)
    }

    #[napi]
    pub fn respond_async(
        &self,
        challenge_json: &[u8],
        expected_account: Utf16String,
        expected_audience: Utf16String,
    ) -> AsyncTask<CryptoTask<Buffer>> {
        let signer = Arc::clone(&self.0);
        let json = challenge_json.to_vec();
        work(move || device_response(&signer, &json, expected_account, expected_audience))
    }
}

#[napi]
pub fn verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    pqc_kit::verify(public_key, message, signature)
}

#[napi]
pub fn verify_async(
    public_key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> AsyncTask<CryptoTask<bool>> {
    let key = public_key.to_vec();
    let message = Zeroizing::new(message.to_vec());
    let signature = signature.to_vec();
    work(move || Ok(verify(&key, &message, &signature)))
}

#[napi]
pub fn signer_key_id(public_key: &[u8]) -> Result<Buffer> {
    pqc_kit::signer_key_id(public_key)
        .map(|id| id.to_vec().into())
        .map_err(failure)
}

#[napi]
pub struct VerifierKeyring(Arc<pqc_kit::VerifierKeyring>);

#[napi]
impl VerifierKeyring {
    #[napi(constructor)]
    pub fn new(public_keys: Vec<Buffer>) -> Result<Self> {
        pqc_kit::VerifierKeyring::new(public_keys)
            .map(Arc::new)
            .map(Self)
            .map_err(failure)
    }

    #[napi]
    pub fn verify(&self, key_id: &[u8], message: &[u8], signature: &[u8]) -> bool {
        self.0.verify(key_id, message, signature)
    }

    #[napi]
    pub fn verify_async(
        &self,
        key_id: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> AsyncTask<CryptoTask<bool>> {
        let keys = Arc::clone(&self.0);
        let id = key_id.to_vec();
        let message = Zeroizing::new(message.to_vec());
        let signature = signature.to_vec();
        work(move || Ok(keys.verify(&id, &message, &signature)))
    }
}
