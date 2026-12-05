package org.pqckit;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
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
import javax.crypto.spec.GCMParameterSpec;

/** App-private storage for enrolled device signers. Call the synchronous methods on a worker thread. */
public final class DeviceSignerStore {
    private static final String PROVIDER = "AndroidKeyStore";
    private static final String PREFIX = "org.pqckit.device-signer.v1.";
    private static final String CIPHER = "AES/GCM/NoPadding";
    private static final int SEED_BYTES = 64;
    private static final int IV_BYTES = 12;
    private static final int TAG_BYTES = 16;
    private final File directory;

    public DeviceSignerStore(Context context) {
        directory = context.getNoBackupFilesDir();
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

    private static SecretKey newKey(String alias) throws GeneralSecurityException {
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER);
        generator.init(new KeyGenParameterSpec.Builder(alias,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setKeySize(256).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
        return generator.generateKey();
    }

    /** Save a 64-byte signing seed and return the public key to register with the service. */
    public byte[] save(byte[] signerSeed) throws IOException, GeneralSecurityException {
        if (signerSeed.length != SEED_BYTES) throw new GeneralSecurityException("Invalid signing seed length");
        byte[] seed = signerSeed.clone();
        try {
            byte[] publicKey = PqcKit.signerPublicKey(seed);
            String alias = alias(publicKey);
            // Serialize key creation across store instances and application processes.
            synchronized (DeviceSignerStore.class) {
                try (FileOutputStream lock = new FileOutputStream(new File(directory, PREFIX + "lock"), true);
                     FileLock ignored = lock.getChannel().lock()) {
                    saveLocked(seed, alias);
                }
            }
            return publicKey;
        } finally {
            Arrays.fill(seed, (byte) 0);
        }
    }

    private void saveLocked(byte[] seed, String alias) throws IOException, GeneralSecurityException {
        File record = new File(directory, alias);
        Key key = keyStore().getKey(alias, null);
        if (record.exists()) {
            byte[] saved = decrypt(alias, key);
            try {
                if (!MessageDigest.isEqual(saved, seed)) throw new GeneralSecurityException("Stored signer mismatch");
            } finally {
                Arrays.fill(saved, (byte) 0);
            }
            return;
        }

        Cipher cipher = Cipher.getInstance(CIPHER);
        // A key can already exist if an earlier save stopped before publishing its record.
        cipher.init(Cipher.ENCRYPT_MODE, key == null ? newKey(alias) : key);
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

    private byte[] decrypt(String alias, Key key) throws IOException, GeneralSecurityException {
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
        cipher.updateAAD(alias.getBytes(StandardCharsets.US_ASCII));
        return cipher.doFinal(encrypted);
    }

    /** Restore the enrolled signer for one challenge and clear its temporary seed after use. */
    public byte[] respond(byte[] enrolledPublicKey, byte[] challengeJson, String account, String audience)
            throws IOException, GeneralSecurityException {
        String alias = alias(enrolledPublicKey);
        byte[] seed = decrypt(alias, keyStore().getKey(alias, null));
        try {
            return PqcKit.respond(seed, challengeJson, account, audience);
        } finally {
            Arrays.fill(seed, (byte) 0);
        }
    }
}
