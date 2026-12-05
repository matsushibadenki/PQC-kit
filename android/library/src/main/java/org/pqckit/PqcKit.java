package org.pqckit;

import java.security.GeneralSecurityException;
import java.security.SecureRandom;

/** Profile 1 binary operations backed by the Rust core. All methods are synchronous. */
public final class PqcKit {
    static { System.loadLibrary("pqc_kit_android"); }

    private static final SecureRandom RANDOM = new SecureRandom();
    private PqcKit() {}

    /** Creates a secret 32-byte recipient seed. */
    public static byte[] newRecipientSeed() { return randomSeed(32); }

    /** Creates a secret 64-byte signing seed. */
    public static byte[] newSignerSeed() { return randomSeed(64); }

    private static byte[] randomSeed(int size) {
        byte[] seed = new byte[size];
        RANDOM.nextBytes(seed);
        return seed;
    }

    public static native byte[] recipientPublicKey(byte[] seed) throws GeneralSecurityException;
    public static native byte[] signerPublicKey(byte[] seed) throws GeneralSecurityException;
    public static native byte[] seal(byte[] recipientPublicKey, byte[] plaintext) throws GeneralSecurityException;
    public static native byte[] open(byte[] recipientSeed, byte[] envelope) throws GeneralSecurityException;
    public static native byte[] sign(byte[] signerSeed, byte[] message) throws GeneralSecurityException;
    public static native boolean verify(byte[] signerPublicKey, byte[] message, byte[] signature);

    static native void validateLoginChallenge(byte[] challenge, byte[] keyId, String account, String audience)
            throws GeneralSecurityException;

    /** Sign a v1 challenge using the enrolled device seed and trusted local account and audience. */
    public static native byte[] respond(byte[] signerSeed, byte[] challengeJson, String expectedAccount,
                                        String expectedAudience) throws GeneralSecurityException;
}
