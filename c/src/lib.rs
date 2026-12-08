//! C ABI. Callers must uphold the pointer and ownership contract in pqc_kit.h.
use pqc_kit::{
    Error, Recipient, Signer,
    device_auth::{AuthError, Challenge},
};
use std::{
    panic::{UnwindSafe, catch_unwind},
    ptr, slice,
};
use zeroize::Zeroizing;

#[repr(C)]
struct Bytes {
    data: *const u8,
    len: usize,
}

impl Bytes {
    // The caller keeps the input alive and immutable for the duration of the call.
    unsafe fn as_slice(&self) -> Result<&[u8], Status> {
        if self.len == 0 {
            return Ok(&[]);
        }
        if self.data.is_null() || self.len > isize::MAX as usize {
            return Err(Status::InvalidArgument);
        }
        Ok(unsafe { slice::from_raw_parts(self.data, self.len) })
    }
}

struct Buffer(Zeroizing<Vec<u8>>);

#[repr(i32)]
#[derive(Debug, Clone, Copy)]
enum Status {
    Ok = 0,
    InvalidArgument = 1,
    InvalidKey = 2,
    InvalidEnvelope = 3,
    CryptoFailure = 4,
    Rejected = 5,
    InvalidChallenge = 6,
    InternalError = 7,
}

impl From<Error> for Status {
    fn from(error: Error) -> Self {
        match error {
            Error::InvalidKey => Self::InvalidKey,
            Error::InvalidEnvelope => Self::InvalidEnvelope,
            Error::CryptoFailure => Self::CryptoFailure,
        }
    }
}

impl From<AuthError> for Status {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::InvalidContext => Self::InvalidChallenge,
            AuthError::Rejected => Self::Rejected,
            AuthError::Capacity | AuthError::Unavailable => Self::CryptoFailure,
        }
    }
}

fn run<T>(operation: impl FnOnce() -> Result<T, Status> + UnwindSafe) -> Result<T, Status> {
    catch_unwind(operation).unwrap_or(Err(Status::InternalError))
}

// Mutate the C output only after clearing it and successfully completing the operation.
unsafe fn store<T>(
    out: *mut *mut T,
    operation: impl FnOnce() -> Result<T, Status> + UnwindSafe,
) -> Status {
    if out.is_null() {
        return Status::InvalidArgument;
    }
    unsafe { out.write(ptr::null_mut()) };
    match run(operation) {
        Ok(value) => {
            unsafe { out.write(Box::into_raw(Box::new(value))) };
            Status::Ok
        }
        Err(error) => error,
    }
}

unsafe fn store_buffer(
    out: *mut *mut Buffer,
    operation: impl FnOnce() -> Result<Vec<u8>, Status> + UnwindSafe,
) -> Status {
    unsafe {
        store(out, || {
            operation().map(|bytes| Buffer(Zeroizing::new(bytes)))
        })
    }
}

unsafe fn release<T>(value: *mut T) {
    if !value.is_null() {
        drop(unsafe { Box::from_raw(value) });
    }
}

// Only borrowed within one call. The caller supplies a live handle.
unsafe fn borrow<'a, T>(value: *const T) -> Result<&'a T, Status> {
    unsafe { value.as_ref() }.ok_or(Status::InvalidArgument)
}

#[unsafe(no_mangle)]
extern "C" fn pqc_kit_abi_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_recipient_generate(out: *mut *mut Recipient) -> Status {
    unsafe { store(out, || Ok(Recipient::generate()?)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_recipient_from_seed(seed: Bytes, out: *mut *mut Recipient) -> Status {
    unsafe { store(out, || Ok(Recipient::from_seed(seed.as_slice()?)?)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_recipient_export_seed(
    key: *const Recipient,
    out: *mut *mut Buffer,
) -> Status {
    unsafe { store_buffer(out, || Ok(borrow(key)?.export_seed().to_vec())) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_recipient_public_key(
    key: *const Recipient,
    out: *mut *mut Buffer,
) -> Status {
    unsafe { store_buffer(out, || Ok(borrow(key)?.public_key())) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_recipient_free(key: *mut Recipient) {
    unsafe { release(key) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_signer_generate(out: *mut *mut Signer) -> Status {
    unsafe { store(out, || Ok(Signer::generate()?)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_signer_from_seed(seed: Bytes, out: *mut *mut Signer) -> Status {
    unsafe { store(out, || Ok(Signer::from_seed(seed.as_slice()?)?)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_signer_export_seed(
    key: *const Signer,
    out: *mut *mut Buffer,
) -> Status {
    unsafe { store_buffer(out, || Ok(borrow(key)?.export_seed().to_vec())) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_signer_public_key(
    key: *const Signer,
    out: *mut *mut Buffer,
) -> Status {
    unsafe { store_buffer(out, || Ok(borrow(key)?.public_key())) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_signer_free(key: *mut Signer) {
    unsafe { release(key) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_seal(
    public_key: Bytes,
    plaintext: Bytes,
    out: *mut *mut Buffer,
) -> Status {
    unsafe {
        store_buffer(out, || {
            Ok(pqc_kit::seal(
                public_key.as_slice()?,
                plaintext.as_slice()?,
            )?)
        })
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_open(
    key: *const Recipient,
    envelope: Bytes,
    out: *mut *mut Buffer,
) -> Status {
    unsafe { store_buffer(out, || Ok(borrow(key)?.open(envelope.as_slice()?)?)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_sign(
    key: *const Signer,
    message: Bytes,
    out: *mut *mut Buffer,
) -> Status {
    unsafe { store_buffer(out, || Ok(borrow(key)?.sign(message.as_slice()?)?)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_verify(public_key: Bytes, message: Bytes, signature: Bytes) -> Status {
    run(|| {
        let (public_key, message, signature) = unsafe {
            (
                public_key.as_slice()?,
                message.as_slice()?,
                signature.as_slice()?,
            )
        };
        if pqc_kit::verify(public_key, message, signature) {
            Ok(())
        } else {
            Err(Status::Rejected)
        }
    })
    .map_or_else(|error| error, |()| Status::Ok)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_signer_key_id(public_key: Bytes, out: *mut *mut Buffer) -> Status {
    unsafe {
        store_buffer(out, || {
            Ok(pqc_kit::signer_key_id(public_key.as_slice()?)?.to_vec())
        })
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_respond(
    key: *const Signer,
    challenge: Bytes,
    account: Bytes,
    audience: Bytes,
    out: *mut *mut Buffer,
) -> Status {
    unsafe {
        store_buffer(out, || {
            let signer = borrow(key)?;
            let account =
                str::from_utf8(account.as_slice()?).map_err(|_| Status::InvalidArgument)?;
            let audience =
                str::from_utf8(audience.as_slice()?).map_err(|_| Status::InvalidArgument)?;
            let challenge = Challenge::from_json(challenge.as_slice()?)?;
            let response = challenge.respond(signer, account, audience)?;
            serde_json::to_vec(&response).map_err(|_| Status::InternalError)
        })
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_buffer_view(buffer: *const Buffer) -> Bytes {
    match unsafe { buffer.as_ref() } {
        Some(buffer) if !buffer.0.is_empty() => Bytes {
            data: buffer.0.as_ptr(),
            len: buffer.0.len(),
        },
        _ => Bytes {
            data: ptr::null(),
            len: 0,
        },
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pqc_kit_buffer_free(buffer: *mut Buffer) {
    unsafe { release(buffer) }
}
