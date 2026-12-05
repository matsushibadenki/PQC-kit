package org.pqckit;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import java.io.File;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.spec.GCMParameterSpec;
import org.json.JSONObject;

/** One-use, test-only handoff of HTTP credentials across force-stop. Never contains a signer seed. */
final class RotationCheckpoint {
    private final String alias;
    private final File file;
    private final KeyStore keys;

    RotationCheckpoint(Context context, String run) throws Exception {
        if (!run.matches("[0-9a-f]{32}")) throw new IllegalArgumentException("Invalid rotation run");
        alias = "org.pqckit.test.rotation." + run;
        file = new File(context.getNoBackupFilesDir(), alias);
        keys = KeyStore.getInstance("AndroidKeyStore");
        keys.load(null);
    }

    void write(JSONObject state) throws Exception {
        KeyGenerator generator = KeyGenerator.getInstance("AES", "AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setKeySize(256).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(Cipher.ENCRYPT_MODE, generator.generateKey());
        byte[] clear = state.toString().getBytes(StandardCharsets.UTF_8);
        try {
            byte[] encrypted = cipher.doFinal(clear);
            byte[] iv = cipher.getIV();
            if (iv.length != 12) throw new AssertionError("Unexpected checkpoint IV size");
            Files.write(file.toPath(), ByteBuffer.allocate(iv.length + encrypted.length).put(iv).put(encrypted).array());
        } finally { Arrays.fill(clear, (byte) 0); }
    }

    JSONObject take() throws Exception {
        try {
            byte[] data = Files.readAllBytes(file.toPath());
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, keys.getKey(alias, null), new GCMParameterSpec(128, data, 0, 12));
            byte[] clear = cipher.doFinal(data, 12, data.length - 12);
            try { return new JSONObject(new String(clear, StandardCharsets.UTF_8)); }
            finally { Arrays.fill(clear, (byte) 0); }
        } finally { remove(); }
    }

    void remove() throws Exception {
        keys.deleteEntry(alias);
        Files.deleteIfExists(file.toPath());
    }
}
