package org.pqckit;

import android.app.Activity;
import android.app.Instrumentation;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.OperationCanceledException;
import android.os.SystemClock;
import android.util.Base64;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONObject;

/** Keep the old ticket, proof and bearer in the instrumentation process across the operator's rotation. */
public final class LoginRotationCheck {
    private static final String ACCOUNT = "android-login";

    private static final class Reply {
        final String attempt;
        final byte[] data;

        Reply(String attempt, byte[] data) { this.attempt = attempt; this.data = data; }
        JSONObject json() throws Exception { return new JSONObject(new String(data, StandardCharsets.UTF_8)); }
    }

    private static Reply request(String origin, String path, String token, byte[] body, int expected) throws Exception {
        HttpURLConnection http = (HttpURLConnection) URI.create(origin + path).toURL().openConnection();
        try {
            http.setConnectTimeout(10000);
            http.setReadTimeout(10000);
            http.setInstanceFollowRedirects(false);
            http.setUseCaches(false);
            if (token != null) http.setRequestProperty("Authorization", "Bearer " + token);
            if (body != null) {
                http.setRequestMethod("POST");
                http.setDoOutput(true);
                http.setFixedLengthStreamingMode(body.length);
                http.setRequestProperty("Content-Type", "application/json");
                try (OutputStream out = http.getOutputStream()) { out.write(body); }
            }
            int status = http.getResponseCode();
            if (status != expected) throw new AssertionError(path + " returned " + status + ", expected " + expected);
            if (status != 200) return null;
            try (InputStream input = http.getInputStream()) {
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buf = new byte[1024];
                for (int n; (n = input.read(buf)) != -1;) out.write(buf, 0, n);
                return new Reply(http.getHeaderField("x-login-attempt"), out.toByteArray());
            }
        } finally { http.disconnect(); }
    }

    private static String redeem(DeviceSignerStore store, byte[] key, Reply challenge, String origin) throws Exception {
        byte[] proof = store.respond(key, challenge.data, ACCOUNT, origin);
        return request(origin, "/login/verify", challenge.attempt, proof, 200).json().getString("access_token");
    }

    private static void checkSession(String origin, String session) throws Exception {
        if (!ACCOUNT.equals(request(origin, "/me", session, null, 200).json().getString("account"))) {
            throw new AssertionError("Wrong legacy session account");
        }
    }

    private static Set<String> wrappingKeys() throws Exception {
        KeyStore keys = KeyStore.getInstance("AndroidKeyStore");
        keys.load(null);
        return new HashSet<>(Collections.list(keys.aliases()));
    }

    private static void cancelSave(Instrumentation test, DeviceSignerStore store, byte[] seed, Activity activity)
            throws Exception {
        LoginApprovalCheck.step(test, "cancel_enroll");
        try {
            store.saveForLogin(seed, activity, "Protect login key", new CancellationSignal());
        } catch (OperationCanceledException expected) {
            return;
        }
        throw new AssertionError("Cancelled save returned a replacement key");
    }

    private static void awaitOperator(Instrumentation test, File acknowledgement, String step, String value) throws Exception {
        Bundle status = new Bundle();
        status.putString(step, value);
        test.sendStatus(1, status);
        long deadline = SystemClock.elapsedRealtime() + 30000;
        while (!acknowledgement.isFile()) {
            if (SystemClock.elapsedRealtime() >= deadline) throw new AssertionError("Operator did not acknowledge " + step);
            Thread.sleep(50);
        }
    }

    public static void run(Instrumentation test, String origin, String run, byte[] seed) throws Exception {
        if (!run.matches("[0-9a-f]{32}")) throw new IllegalArgumentException("Invalid run ID");
        Activity activity = LoginApprovalCheck.launch(test);
        File failed = new File(activity.getFilesDir(), "rotate-failed-" + run);
        File committed = new File(activity.getFilesDir(), "rotated-" + run);
        DeviceSignerStore store = new DeviceSignerStore(activity);
        byte[] oldKey = PqcKit.signerPublicKey(seed);
        byte[] replacement = null;
        try {
            store.remove(oldKey);
            if (!Arrays.equals(oldKey, store.save(seed))) throw new AssertionError("Legacy key mismatch");
            Arrays.fill(seed, (byte) 0);
            JSONArray id = new JSONArray();
            for (byte b : MessageDigest.getInstance("SHA-256").digest(oldKey)) id.put(b & 255);
            byte[] start = new JSONObject().put("account", ACCOUNT).put("key_id", id)
                    .toString().getBytes(StandardCharsets.UTF_8);
            Reply first = request(origin, "/login/challenge", null, start, 200);
            String session = redeem(store, oldKey, first, origin);
            checkSession(origin, session);
            // Each challenge can be redeemed only once. Issue them all before showing the first prompt.
            Reply afterCancel = request(origin, "/login/challenge", null, start, 200);
            Reply beforeCommit = request(origin, "/login/challenge", null, start, 200);
            Reply afterFailedRotation = request(origin, "/login/challenge", null, start, 200);
            Reply afterCommit = request(origin, "/login/challenge", null, start, 200);
            Set<String> previousKeys = wrappingKeys();
            byte[] newSeed = PqcKit.newSignerSeed();
            String sessionAfterCancel;
            try {
                replacement = PqcKit.signerPublicKey(newSeed);
                cancelSave(test, store, newSeed, activity);
                checkSession(origin, session);
                sessionAfterCancel = redeem(store, oldKey, afterCancel, origin);
                checkSession(origin, sessionAfterCancel);
                if (!wrappingKeys().equals(previousKeys)) throw new AssertionError("Cancelled save left a wrapping key");
                LoginApprovalCheck.step(test, "enroll");
                byte[] saved = store.saveForLogin(newSeed, activity, "Protect login key", new CancellationSignal());
                if (!Arrays.equals(saved, replacement)) throw new AssertionError("Retry saved a different signer");
            } finally { Arrays.fill(newSeed, (byte) 0); }
            if (Arrays.equals(oldKey, replacement)) throw new AssertionError("Expected a distinct replacement");
            checkSession(origin, session);
            String sessionBeforeCommit = redeem(store, oldKey, beforeCommit, origin);
            checkSession(origin, sessionBeforeCommit);
            awaitOperator(test, failed, "rotate_to", Base64.encodeToString(replacement, Base64.NO_WRAP));
            for (String token : new String[]{session, sessionAfterCancel, sessionBeforeCommit}) {
                checkSession(origin, token);
            }
            String sessionAfterFailure = redeem(store, oldKey, afterFailedRotation, origin);
            checkSession(origin, sessionAfterFailure);
            // The operator retries with its saved public record. The candidate seed has already been cleared.
            awaitOperator(test, committed, "retry_rotation", "ready");

            // Keep the old local key until the server has rejected its otherwise valid proof and bearer.
            byte[] proof = store.respond(oldKey, afterCommit.data, ACCOUNT, origin);
            request(origin, "/login/verify", afterCommit.attempt, proof, 401);
            for (String token : new String[]{session, sessionAfterCancel, sessionBeforeCommit, sessionAfterFailure}) {
                request(origin, "/me", token, null, 401);
            }
            request(origin, "/login/challenge", null, start, 401);
            LoginApprovalCheck.checkLogins(test, activity, origin, replacement, "approve", "approve_again", "cancel_again");
        } finally {
            Arrays.fill(seed, (byte) 0);
            test.runOnMainSync(activity::finish);
            failed.delete();
            committed.delete();
            store.remove(oldKey);
            if (replacement != null) store.remove(replacement);
        }
    }
}
