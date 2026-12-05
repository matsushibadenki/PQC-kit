//! Stateless JNI adapter. Java owns its arrays; native copies are scoped to one call.
use jni::{
    JNIEnv,
    objects::{JByteArray, JClass, JString},
    sys::{jboolean, jbyteArray},
};
use pqc_kit::{
    Recipient, Signer,
    device_auth::{AuthError, Challenge},
};
use zeroize::Zeroizing;

enum Error {
    Jni(jni::errors::Error),
    Crypto(pqc_kit::Error),
    Auth(AuthError),
    Null,
}

impl From<jni::errors::Error> for Error {
    fn from(e: jni::errors::Error) -> Self {
        Self::Jni(e)
    }
}

impl From<pqc_kit::Error> for Error {
    fn from(e: pqc_kit::Error) -> Self {
        Self::Crypto(e)
    }
}

fn bytes(env: &JNIEnv, array: &JByteArray) -> Result<Zeroizing<Vec<u8>>, Error> {
    if array.is_null() {
        return Err(Error::Null);
    }
    Ok(Zeroizing::new(env.convert_byte_array(array)?))
}

fn raise(env: &mut JNIEnv, error: Error) {
    if env.exception_check().unwrap_or(true) {
        return;
    }
    match error {
        Error::Null => {
            let _ = env.throw_new("java/lang/NullPointerException", "null argument");
        }
        Error::Crypto(e) => {
            let _ = env.throw_new("java/security/GeneralSecurityException", e.to_string());
        }
        Error::Auth(e) => {
            let _ = env.throw_new("java/security/GeneralSecurityException", e.to_string());
        }
        Error::Jni(e) => {
            let _ = env.throw_new("java/lang/IllegalStateException", e.to_string());
        }
    }
}

fn output(mut env: JNIEnv, f: impl FnOnce(&mut JNIEnv) -> Result<Vec<u8>, Error>) -> jbyteArray {
    let result = f(&mut env).and_then(|value| {
        let value = Zeroizing::new(value);
        Ok(env.byte_array_from_slice(&value)?.into_raw())
    });
    result.unwrap_or_else(|e| {
        raise(&mut env, e);
        std::ptr::null_mut()
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_pqckit_PqcKit_recipientPublicKey(
    env: JNIEnv,
    _: JClass,
    seed: JByteArray,
) -> jbyteArray {
    output(env, |e| {
        Ok(Recipient::from_seed(&bytes(e, &seed)?)?.public_key())
    })
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_pqckit_PqcKit_signerPublicKey(
    env: JNIEnv,
    _: JClass,
    seed: JByteArray,
) -> jbyteArray {
    output(env, |e| {
        Ok(Signer::from_seed(&bytes(e, &seed)?)?.public_key())
    })
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_pqckit_PqcKit_seal(
    env: JNIEnv,
    _: JClass,
    key: JByteArray,
    message: JByteArray,
) -> jbyteArray {
    output(env, |e| {
        Ok(pqc_kit::seal(&bytes(e, &key)?, &bytes(e, &message)?)?)
    })
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_pqckit_PqcKit_open(
    env: JNIEnv,
    _: JClass,
    seed: JByteArray,
    envelope: JByteArray,
) -> jbyteArray {
    output(env, |e| {
        Ok(Recipient::from_seed(&bytes(e, &seed)?)?.open(&bytes(e, &envelope)?)?)
    })
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_pqckit_PqcKit_sign(
    env: JNIEnv,
    _: JClass,
    seed: JByteArray,
    message: JByteArray,
) -> jbyteArray {
    output(env, |e| {
        Ok(Signer::from_seed(&bytes(e, &seed)?)?.sign(&bytes(e, &message)?)?)
    })
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_pqckit_PqcKit_verify(
    mut env: JNIEnv,
    _: JClass,
    key: JByteArray,
    message: JByteArray,
    signature: JByteArray,
) -> jboolean {
    let check = || {
        Ok(pqc_kit::verify(
            &bytes(&env, &key)?,
            &bytes(&env, &message)?,
            &bytes(&env, &signature)?,
        ))
    };
    check()
        .unwrap_or_else(|e| {
            raise(&mut env, e);
            false
        })
        .into()
}

fn identity(env: &mut JNIEnv, value: &JString) -> Result<String, Error> {
    if value.is_null() {
        return Err(Error::Null);
    }
    let raw = env.get_string(value)?;
    // JNI supplies modified UTF-8. Reject unpaired Java surrogates without substitution.
    cesu8::from_java_cesu8(raw.to_bytes())
        .map(|s| s.into_owned())
        .map_err(|_| Error::Auth(AuthError::InvalidContext))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_pqckit_PqcKit_respond(
    env: JNIEnv,
    _: JClass,
    seed: JByteArray,
    json: JByteArray,
    account: JString,
    audience: JString,
) -> jbyteArray {
    output(env, |e| {
        let challenge = Challenge::from_json(&bytes(e, &json)?).map_err(Error::Auth)?;
        let account = identity(e, &account)?;
        let audience = identity(e, &audience)?;
        let signer = Signer::from_seed(&bytes(e, &seed)?)?;
        let response = challenge
            .respond(&signer, &account, &audience)
            .map_err(Error::Auth)?;
        serde_json::to_vec(&response).map_err(|_| Error::Auth(AuthError::Unavailable))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_pqckit_PqcKit_validateLoginChallenge(
    mut env: JNIEnv,
    _: JClass,
    json: JByteArray,
    id: JByteArray,
    account: JString,
    audience: JString,
) {
    let mut check = || {
        let challenge = Challenge::from_json(&bytes(&env, &json)?).map_err(Error::Auth)?;
        if challenge.key_id.as_slice() != bytes(&env, &id)?.as_slice()
            || challenge.account != identity(&mut env, &account)?
            || challenge.audience != identity(&mut env, &audience)?
        {
            return Err(Error::Auth(AuthError::Rejected));
        }
        challenge.signing_bytes().map_err(Error::Auth)?;
        Ok(())
    };
    if let Err(e) = check() {
        raise(&mut env, e);
    }
}
