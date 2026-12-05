package org.pqckit;

import android.app.Activity;
import android.content.Context;
import android.os.Build;
import android.os.CancellationSignal;
import android.os.OperationCanceledException;
import android.security.keystore.KeyInfo;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.system.ErrnoException;
import android.system.Os;
import android.system.OsConstants;
import android.util.Base64;

import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.channels.FileLock;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.Key;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.UnrecoverableKeyException;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.SecretKeyFactory;
import javax.crypto.spec.GCMParameterSpec;

/** App-private storage for enrolled device signers. Call the synchronous methods on a worker thread. */
public final class DeviceSignerStore {
    private static final String PROVIDER = "AndroidKeyStore";
    private static final String PREFIX = "org.pqckit.device-signer.v1.";
    private static final String CIPHER = "AES/GCM/NoPadding";
    private static final int SEED_BYTES = 64;
    private static final int IV_BYTES = 12;
    private static final int TAG_BYTES = 16;
    interface Respond {
        byte[] sign(byte[] seed, byte[] challenge, String account, String audience) throws GeneralSecurityException;
    }

    private final File directory;
    private final Respond responder;

    public DeviceSignerStore(Context context) {
        this(context, PqcKit::respond);
    }

    DeviceSignerStore(Context context, Respond responder) {
        directory = context.getNoBackupFilesDir();
        this.responder = responder;
    }

    private static String alias(byte[] publicKey) throws GeneralSecurityException {
        byte[] id = MessageDigest.getInstance("SHA-256").digest(publicKey);
        return PREFIX + Base64.encodeToString(id, Base64.URL_SAFE | Base64.NO_PADDING | Base64.NO_WRAP);
    }

    private static KeyStore keyStore() throws GeneralSecurityException, IOException {
        KeyStore store = KeyStore.getInstance(PROVIDER);
        store.load(null);
        return store;
    }

    private static SecretKey newKey(String alias, boolean requireApproval) throws GeneralSecurityException {
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER);
        KeyGenParameterSpec.Builder spec = new KeyGenParameterSpec.Builder(alias,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setKeySize(256).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE);
        if (requireApproval) {
            if (Build.VERSION.SDK_INT < 30) throw new GeneralSecurityException("Android 11 required");
            spec.setUserAuthenticationRequired(true).setUserAuthenticationParameters(0,
                    KeyProperties.AUTH_DEVICE_CREDENTIAL | KeyProperties.AUTH_BIOMETRIC_STRONG);
        }
        generator.init(spec.build());
        return generator.generateKey();
    }

    /** Save a 64-byte signing seed and return the public key to register with the service. */
    public byte[] save(byte[] signerSeed) throws IOException, GeneralSecurityException {
        return save(signerSeed, null);
    }

    /** Provision a login signer protected by per-operation device authentication (API 30+). */
    public byte[] saveForLogin(byte[] signerSeed, Activity activity, String title, CancellationSignal cancellation)
            throws IOException, GeneralSecurityException {
        return save(signerSeed, new PerUseApproval(activity, title, cancellation));
    }

    private byte[] save(byte[] signerSeed, PerUseApproval approval) throws IOException, GeneralSecurityException {
        if (signerSeed.length != SEED_BYTES) throw new GeneralSecurityException("Invalid signing seed length");
        byte[] seed = signerSeed.clone();
        try {
            byte[] publicKey = PqcKit.signerPublicKey(seed);
            String alias = alias(publicKey);
            withStoreLock(() -> saveLocked(seed, alias, approval));
            return publicKey;
        } finally {
            Arrays.fill(seed, (byte) 0);
        }
    }

    private interface StoreMutation {
        void run() throws IOException, GeneralSecurityException;
    }

    // All mutations share one stable lock file, including stores opened by other processes.
    private void withStoreLock(StoreMutation mutation) throws IOException, GeneralSecurityException {
        synchronized (DeviceSignerStore.class) {
            try (FileOutputStream lock = new FileOutputStream(new File(directory, PREFIX + "lock"), true);
                 FileLock ignored = lock.getChannel().lock()) {
                mutation.run();
            }
        }
    }

    /** Remove this public key's local credential. Repeating removal also cleans up a partial removal. */
    public void remove(byte[] enrolledPublicKey) throws IOException, GeneralSecurityException {
        String alias = alias(enrolledPublicKey);
        withStoreLock(() -> {
            KeyStore keys = keyStore();
            if (keys.containsAlias(alias)) keys.deleteEntry(alias);
            // Keep the published record until the staging file is gone. A failed cleanup
            // then leaves the credential unusable and a repeat save cannot silently replace it.
            removeIfPresent(new File(directory, alias + ".tmp"));
            removeIfPresent(new File(directory, alias));
        });
    }

    private static void removeIfPresent(File file) throws IOException {
        try {
            Os.remove(file.getPath());
        } catch (ErrnoException e) {
            if (e.errno != OsConstants.ENOENT) throw new IOException("Could not remove " + file.getName(), e);
        }
    }

    private void saveLocked(byte[] seed, String alias, PerUseApproval approval) throws IOException, GeneralSecurityException {
        File record = new File(directory, alias);
        KeyStore keys = keyStore();
        Key key = keys.getKey(alias, null);
        if (key != null && approval != null) requirePerUseKey(key);
        if (record.exists()) {
            byte[] saved = decrypt(alias, key, approval);
            try {
                if (!MessageDigest.isEqual(saved, seed)) throw new GeneralSecurityException("Stored signer mismatch");
            } finally {
                Arrays.fill(saved, (byte) 0);
            }
            return;
        }

        Cipher cipher = Cipher.getInstance(CIPHER);
        // A key can already exist if an earlier save stopped before publishing its record.
        cipher.init(Cipher.ENCRYPT_MODE, key == null ? newKey(alias, approval != null) : key);
        if (approval != null) {
            try {
                approval.authorize(cipher);
            } catch (OperationCanceledException cancelled) {
                // The record has not been published. Roll back only the key created by this save.
                if (key == null) {
                    try {
                        keys.deleteEntry(alias);
                    } catch (GeneralSecurityException cleanupFailure) {
                        cancelled.addSuppressed(cleanupFailure);
                    }
                }
                throw cancelled;
            }
        }
        cipher.updateAAD(alias.getBytes(StandardCharsets.US_ASCII));
        byte[] iv = cipher.getIV();
        byte[] encrypted = cipher.doFinal(seed);
        if (iv.length != IV_BYTES || encrypted.length != SEED_BYTES + TAG_BYTES) {
            throw new GeneralSecurityException("Unexpected AES-GCM parameters");
        }
        File staged = new File(directory, alias + ".tmp");
        try (FileOutputStream out = new FileOutputStream(staged)) {
            out.write(iv);
            out.write(encrypted);
            out.getFD().sync();
        }
        if (!staged.renameTo(record)) throw new IOException("Could not publish encrypted signer");
    }

    private static void requirePerUseKey(Key key) throws GeneralSecurityException {
        if (!(key instanceof SecretKey)) throw new UnrecoverableKeyException("Missing login key");
        KeyInfo info = (KeyInfo) SecretKeyFactory.getInstance(key.getAlgorithm(), PROVIDER)
                .getKeySpec((SecretKey) key, KeyInfo.class);
        if (!info.isUserAuthenticationRequired() || info.getUserAuthenticationValidityDurationSeconds() > 0) {
            throw new GeneralSecurityException("Login requires an authentication-per-use wrapping key");
        }
    }

    private byte[] decrypt(String alias, Key key, PerUseApproval approval) throws IOException, GeneralSecurityException {
        if (key == null) throw new UnrecoverableKeyException("Device signer wrapping key is missing");
        byte[] iv = new byte[IV_BYTES];
        byte[] encrypted = new byte[SEED_BYTES + TAG_BYTES];
        try (DataInputStream in = new DataInputStream(new FileInputStream(new File(directory, alias)))) {
            in.readFully(iv);
            in.readFully(encrypted);
            if (in.read() != -1) throw new IOException("Invalid encrypted signer length");
        }
        Cipher cipher = Cipher.getInstance(CIPHER);
        cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(TAG_BYTES * 8, iv));
        if (approval != null) approval.authorize(cipher);
        cipher.updateAAD(alias.getBytes(StandardCharsets.US_ASCII));
        return cipher.doFinal(encrypted);
    }

    /** Restore the enrolled signer for one challenge and clear its temporary seed after use. */
    public byte[] respond(byte[] enrolledPublicKey, byte[] challengeJson, String account, String audience)
            throws IOException, GeneralSecurityException {
        return respond(enrolledPublicKey, challengeJson, account, audience, null);
    }

    byte[] respond(byte[] enrolledPublicKey, byte[] challengeJson, String account, String audience,
                   PerUseApproval approval) throws IOException, GeneralSecurityException {
        String alias = alias(enrolledPublicKey);
        Key key = keyStore().getKey(alias, null);
        if (approval != null) requirePerUseKey(key);
        byte[] seed = decrypt(alias, key, approval);
        try {
            if (approval != null) approval.cancellation.throwIfCanceled();
            return responder.sign(seed, challengeJson, account, audience);
        } finally {
            Arrays.fill(seed, (byte) 0);
        }
    }
}
