package org.pqckit.sample;

import android.app.Activity;
import android.app.Instrumentation;
import android.os.Bundle;
import android.util.Base64;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.io.File;
import java.io.RandomAccessFile;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.UnrecoverableKeyException;
import java.util.Arrays;
import javax.crypto.AEADBadTagException;
import org.pqckit.DeviceSignerStore;
import org.pqckit.PqcKit;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Profile1Instrumentation extends Instrumentation {
    private Bundle arguments;

    @Override public void onCreate(Bundle args) {
        super.onCreate(args);
        arguments = args;
        start();
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            if (arguments.containsKey("profileConformance")) {
                checkConformance(result);
            } else if (arguments.containsKey("rotationRun")) {
                String origin = arguments.getString("loginOrigin");
                String run = arguments.getString("rotationRun");
                if (arguments.containsKey("resumeRotation")) {
                    org.pqckit.LoginRotationCheck.resume(this, origin, run);
                } else {
                    org.pqckit.LoginRotationCheck.prepare(this, origin, run, fixture("signer.seed"));
                }
                result.putString("login_rotation", "passed");
            } else if (arguments.containsKey("loginOrigin")) {
                org.pqckit.LoginApprovalCheck.run(this, arguments.getString("loginOrigin"), fixture("signer.seed"));
                result.putString("login_approval", "passed");
            } else if (arguments.containsKey("live")) {
                checkDeviceLogin(result);
            } else {
                checkProfile();
                DeviceSignerStore store = new DeviceSignerStore(getTargetContext());
                byte[] enrolled = store.save(fixture("signer.seed"));
                check(Arrays.equals(enrolled, fixture("signer.pub")), "saved signer identity");
                check(Arrays.equals(enrolled, store.save(fixture("signer.seed"))), "repeat enrollment");
                beginInterruptedRemoval(store);
                result.putString("removal", "interrupted");
                result.putString("enrollment", "saved");
                result.putString("profile1", "passed");
            }
            finish(Activity.RESULT_OK, result);
        } catch (Exception | AssertionError e) {
            result.putString("failure", Log.getStackTraceString(e));
            finish(Activity.RESULT_CANCELED, result);
        }
    }

    private byte[] fixture(String name) throws IOException {
        try (InputStream in = getContext().getAssets().open(name)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            for (int n; (n = in.read(buf)) != -1;) out.write(buf, 0, n);
            return out.toByteArray();
        }
    }

    private static void check(boolean ok, String operation) {
        if (!ok) throw new AssertionError(operation);
    }

    private void checkConformance(Bundle result) throws Exception {
        byte[] raw = fixture("conformance-v1.json");
        JSONObject corpus = new JSONObject(new String(raw, StandardCharsets.UTF_8));
        check(corpus.getInt("schemaVersion") == 1 && corpus.getInt("profile") == 1, "Profile 1 corpus");
        byte[] seed = fixture("recipient.seed");
        byte[] envelope = fixture("envelope.bin");
        byte[] signature = fixture("signature.bin");
        byte[] plaintext = fixture("plaintext.bin");
        byte[] publicKey = fixture("signer.pub");
        JSONArray cases = corpus.getJSONArray("cases");
        JSONArray passed = new JSONArray();
        for (int i = 0; i < cases.length(); i++) {
            JSONObject item = cases.getJSONObject(i);
            String id = item.getString("id");
            String operation = item.getString("operation");
            String expected = item.getString("expected");
            boolean open = operation.equals("open");
            byte[] input = (open ? envelope : signature).clone();
            byte[] message = envelope.clone();
            byte[] key = publicKey;
            switch (item.getString("mutation")) {
                case "original": break;
                case "flip": input[item.getInt("at")] ^= 1; break;
                case "truncate": input = Arrays.copyOf(input, item.getInt("at")); break;
                case "appendZero": input = Arrays.copyOf(input, input.length + 1); break;
                case "flipMessage": message[item.getInt("at")] ^= 1; break;
                case "truncateKey": key = Arrays.copyOf(key, item.getInt("at")); break;
                default: throw new AssertionError("Unknown mutation in " + id);
            }
            if (open && expected.equals("plaintext")) {
                check(Arrays.equals(PqcKit.open(seed, input), plaintext), id);
            } else if (open && expected.equals("reject")) {
                try {
                    PqcKit.open(seed, input);
                    throw new AssertionError("Unexpected plaintext in " + id);
                } catch (GeneralSecurityException error) {
                    check("invalid or unauthenticated envelope".equals(error.getMessage()), id);
                }
            } else if (operation.equals("verify") && (expected.equals("valid") || expected.equals("reject"))) {
                check(PqcKit.verify(key, message, input) == expected.equals("valid"), id);
            } else {
                throw new AssertionError("Unknown operation or expected outcome in " + id);
            }
            passed.put(id);
        }
        result.putString("profile1_cases", passed.toString());
        result.putString("profile1_digest",
            Base64.encodeToString(MessageDigest.getInstance("SHA-256").digest(raw), Base64.NO_WRAP));
    }

    private void checkDeviceLogin(Bundle result) throws Exception {
        String account = "device-鍵";
        String audience = "files.example";
        byte[] seed = fixture("signer.seed");
        byte[] live = Base64.decode(arguments.getString("live"), Base64.DEFAULT);
        byte[] frozen = Base64.decode(arguments.getString("frozen"), Base64.DEFAULT);
        expectRejection(seed, live, "other", audience);
        expectRejection(seed, live, account, "other.example");
        expectRejection(PqcKit.newSignerSeed(), live, account, audience);
        expectRejection(seed, "[]".getBytes(StandardCharsets.UTF_8), account, audience);

        String template = new String(frozen, StandardCharsets.UTF_8);
        byte[] accented = template.replace(account, "café").getBytes(StandardCharsets.UTF_8);
        expectRejection(seed, accented, "cafe\u0301", audience);
        byte[] replacement = template.replace(account, "���").getBytes(StandardCharsets.UTF_8);
        expectRejection(seed, replacement, "\ud800", audience);
        String supplementary = "device-🚀";
        PqcKit.respond(seed, template.replace(account, supplementary).getBytes(StandardCharsets.UTF_8),
                       supplementary, audience);

        result.putString("frozen", Base64.encodeToString(PqcKit.respond(seed, frozen, account, audience), Base64.NO_WRAP));
        DeviceSignerStore store = new DeviceSignerStore(getTargetContext());
        byte[] publicKey = fixture("signer.pub");
        retryInterruptedRemoval(store, live, account, audience);
        byte[] response = store.respond(publicKey, live, account, audience);
        checkStoredSignerFailures(store, publicKey, live, account, audience);
        result.putString("live", Base64.encodeToString(response, Base64.NO_WRAP));
    }

    private static String signerAlias(byte[] publicKey) throws GeneralSecurityException {
        byte[] id = MessageDigest.getInstance("SHA-256").digest(publicKey);
        return "org.pqckit.device-signer.v1." + Base64.encodeToString(id,
                Base64.URL_SAFE | Base64.NO_PADDING | Base64.NO_WRAP);
    }

    // A second, reproducible test credential. The original enrollment signs the live Rust challenge.
    private byte[] removalTestSeed() throws IOException {
        byte[] seed = fixture("signer.seed");
        seed[0] ^= 1;
        return seed;
    }

    private void beginInterruptedRemoval(DeviceSignerStore store) throws Exception {
        byte[] seed = removalTestSeed();
        byte[] publicKey = PqcKit.signerPublicKey(seed);
        String alias = signerAlias(publicKey);
        File dir = getTargetContext().getNoBackupFilesDir();
        File record = new File(dir, alias);
        File staged = new File(dir, alias + ".tmp");
        // Reset only this test credential if the previous test run stopped at the injected fault.
        File blocker = new File(staged, "test-blocker");
        if (blocker.exists()) check(blocker.delete(), "reset cleanup fault");
        store.remove(publicKey);

        store.save(seed);
        check(staged.createNewFile(), "stage file for normal removal");
        store.remove(publicKey);
        KeyStore keys = KeyStore.getInstance("AndroidKeyStore");
        keys.load(null);
        check(!keys.containsAlias(alias) && !record.exists() && !staged.exists(), "complete removal");

        store.save(seed);
        check(staged.mkdir() && blocker.createNewFile(), "inject staging cleanup failure");
        try {
            store.remove(publicKey);
            throw new AssertionError("cleanup failure was not reported");
        } catch (IOException expected) {
            check(!keys.containsAlias(alias) && record.isFile() && staged.isDirectory(),
                    "interrupted after key deletion");
        }
    }

    private void retryInterruptedRemoval(DeviceSignerStore store, byte[] live, String account,
                                        String audience) throws Exception {
        byte[] publicKey = PqcKit.signerPublicKey(removalTestSeed());
        String alias = signerAlias(publicKey);
        File dir = getTargetContext().getNoBackupFilesDir();
        File record = new File(dir, alias);
        File staged = new File(dir, alias + ".tmp");
        check(record.isFile() && staged.isDirectory(), "partial removal survived process restart");
        expectMissingSigner(store, publicKey, live, account, audience);
        check(new File(staged, "test-blocker").delete(), "release injected cleanup fault");
        store.remove(publicKey);
        store.remove(publicKey);
        check(!record.exists() && !staged.exists(), "retry removed encrypted record");
        expectMissingSigner(store, publicKey, live, account, audience);
    }

    private static void expectMissingSigner(DeviceSignerStore store, byte[] publicKey,
                                            byte[] live, String account, String audience) throws Exception {
        try {
            store.respond(publicKey, live, account, audience);
            throw new AssertionError("removed signer produced a response");
        } catch (UnrecoverableKeyException expected) {
            // Key lookup failed before the challenge could be signed.
        }
    }

    private void checkStoredSignerFailures(DeviceSignerStore store, byte[] publicKey,
                                           byte[] live, String account, String audience) throws Exception {
        String alias = signerAlias(publicKey);
        File record = new File(getTargetContext().getNoBackupFilesDir(), alias);
        KeyStore keys = KeyStore.getInstance("AndroidKeyStore");
        keys.load(null);
        check(keys.getKey(alias, null).getEncoded() == null, "wrapping key must be non-exportable");
        try (RandomAccessFile file = new RandomAccessFile(record, "rw")) {
            long offset = file.length() - 1;
            file.seek(offset);
            int original = file.readUnsignedByte();
            file.seek(offset);
            file.write(original ^ 1);
            try {
                store.respond(publicKey, live, account, audience);
                throw new AssertionError("modified record accepted");
            } catch (AEADBadTagException expected) {
                // GCM rejected the modified tag.
            } finally {
                file.seek(offset);
                file.write(original);
            }
        }
        store.respond(publicKey, live, account, audience);
        keys.deleteEntry(alias);
        try {
            store.respond(publicKey, live, account, audience);
            throw new AssertionError("missing wrapping key accepted");
        } catch (UnrecoverableKeyException expected) {
            check(!keys.containsAlias(alias), "restore recreated missing key");
        } finally {
            store.remove(publicKey);
        }
    }

    private static void expectRejection(byte[] seed, byte[] challenge, String account, String audience) {
        try {
            PqcKit.respond(seed, challenge, account, audience);
            throw new AssertionError("Unexpected device response");
        } catch (GeneralSecurityException expected) {
            // No signed response was returned.
        }
    }

    private void checkProfile() throws Exception {
        byte[] recipient = fixture("recipient.seed");
        byte[] signer = fixture("signer.seed");
        byte[] pub = fixture("signer.pub");
        byte[] envelope = fixture("envelope.bin");
        byte[] signature = fixture("signature.bin");
        byte[] message = fixture("plaintext.bin");
        check(Arrays.equals(PqcKit.recipientPublicKey(recipient), fixture("recipient.pub")), "recipient key");
        check(Arrays.equals(PqcKit.signerPublicKey(signer), pub), "signer key");
        check(Arrays.equals(PqcKit.open(recipient, envelope), message), "frozen envelope");
        check(PqcKit.verify(pub, envelope, signature), "frozen signature");
        // Return independently randomized artifacts for verification by the host's Rust core.
        byte[] reply = PqcKit.seal(fixture("recipient.pub"), message);
        try (OutputStream out = getTargetContext().openFileOutput("android.envelope", 0)) {
            out.write(reply);
        }
        try (OutputStream out = getTargetContext().openFileOutput("android.signature", 0)) {
            out.write(PqcKit.sign(signer, reply));
        }
        for (int i : new int[]{6, 70}) {
            signature[i] ^= 1;
            check(!PqcKit.verify(pub, envelope, signature), "modified signature component");
            signature[i] ^= 1;
        }
        envelope[envelope.length - 1] ^= 1;
        try {
            PqcKit.open(recipient, envelope);
            throw new AssertionError("modified envelope accepted");
        } catch (GeneralSecurityException expected) { /* authenticated decryption failed */ }

        check(Arrays.equals(Profile1Example.roundTrip(message), message), "fresh binary document");
        check(Profile1Example.roundTrip(new byte[0]).length == 0, "empty document");
        try {
            PqcKit.sign(new byte[63], message);
            throw new AssertionError("short signing seed accepted");
        } catch (GeneralSecurityException expected) { /* invalid key */ }
        try {
            PqcKit.verify(pub, null, signature);
            throw new AssertionError("null message accepted");
        } catch (NullPointerException expected) { /* null differs from an empty message */ }
    }
}
