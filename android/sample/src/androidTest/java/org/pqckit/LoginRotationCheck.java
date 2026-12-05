package org.pqckit;

import android.app.Activity;
import android.app.Instrumentation;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.OperationCanceledException;
import android.os.SystemClock;
import android.provider.Settings;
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

/** Exercise login rotation across two app processes against the same running Rust service. */
public final class LoginRotationCheck {
    private static final String ACCOUNT = "android-login";

    private static final class Reply {
        final String attempt;
        final byte[] data;

        Reply(String attempt, byte[] data) { this.attempt = attempt; this.data = data; }
        JSONObject checkpoint() throws Exception {
            return new JSONObject().put("attempt", attempt).put("challenge", new String(data, StandardCharsets.UTF_8));
        }
        static Reply restore(JSONObject state) throws Exception {
            return new Reply(state.getString("attempt"), state.getString("challenge").getBytes(StandardCharsets.UTF_8));
        }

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

    private static int bootCount(Activity activity) throws Settings.SettingNotFoundException {
        return Settings.Global.getInt(activity.getContentResolver(), Settings.Global.BOOT_COUNT);
    }

    public static void prepare(Instrumentation test, String origin, String run, byte[] seed) throws Exception {
        Activity activity = LoginApprovalCheck.launch(test);
        RotationCheckpoint checkpoint = new RotationCheckpoint(activity, run);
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
            checkpoint.write(new JSONObject().put("origin", origin)
                    .put("boot", bootCount(activity)).put("pid", android.os.Process.myPid())
                    .put("oldKey", Base64.encodeToString(oldKey, Base64.NO_WRAP))
                    .put("newKey", Base64.encodeToString(replacement, Base64.NO_WRAP))
                    .put("sessions", new JSONArray(Arrays.asList(session, sessionAfterCancel, sessionBeforeCommit)))
                    .put("start", new String(start, StandardCharsets.UTF_8))
                    .put("beforeRetry", afterFailedRotation.checkpoint()).put("afterCommit", afterCommit.checkpoint()));
            Bundle status = new Bundle();
            status.putString("rotate_to", Base64.encodeToString(replacement, Base64.NO_WRAP));
            test.sendStatus(1, status);
            // The host terminates this process by force-stop or device reboot after rollback.
            Thread.sleep(30000);
            throw new AssertionError("Preparation process survived the restart deadline");
        } finally {
            Arrays.fill(seed, (byte) 0);
            test.runOnMainSync(activity::finish);
            checkpoint.remove();
            store.remove(oldKey);
            if (replacement != null) store.remove(replacement);
        }
    }

    public static void resume(Instrumentation test, String origin, String run) throws Exception {
        Activity activity = LoginApprovalCheck.launch(test);
        JSONObject state = new RotationCheckpoint(activity, run).take();
        if (state.getInt("boot") == bootCount(activity) && state.getInt("pid") == android.os.Process.myPid()) {
            throw new AssertionError("Expected a new process");
        }
        if (!origin.equals(state.getString("origin"))) {
            throw new AssertionError("Expected the original login service");
        }
        File committed = new File(activity.getFilesDir(), "rotated-" + run);
        DeviceSignerStore store = new DeviceSignerStore(activity);
        byte[] oldKey = Base64.decode(state.getString("oldKey"), Base64.NO_WRAP);
        byte[] replacement = Base64.decode(state.getString("newKey"), Base64.NO_WRAP);
        try {
            JSONArray sessions = state.getJSONArray("sessions");
            for (int i = 0; i < sessions.length(); i++) checkSession(origin, sessions.getString(i));
            Reply beforeRetry = Reply.restore(state.getJSONObject("beforeRetry"));
            String sessionAfterRestart = redeem(store, oldKey, beforeRetry, origin);
            checkSession(origin, sessionAfterRestart);
            sessions.put(sessionAfterRestart);
            awaitOperator(test, committed, "retry_rotation", Base64.encodeToString(replacement, Base64.NO_WRAP));
            Reply afterCommit = Reply.restore(state.getJSONObject("afterCommit"));
            byte[] start = state.getString("start").getBytes(StandardCharsets.UTF_8);

            // Keep the old local key until the server has rejected its otherwise valid proof and bearer.
            byte[] proof = store.respond(oldKey, afterCommit.data, ACCOUNT, origin);
            request(origin, "/login/verify", afterCommit.attempt, proof, 401);
            for (int i = 0; i < sessions.length(); i++) {
                request(origin, "/me", sessions.getString(i), null, 401);
            }
            request(origin, "/login/challenge", null, start, 401);
            LoginApprovalCheck.checkLogins(test, activity, origin, replacement, "approve", "approve_again", "cancel_again");
        } finally {
            test.runOnMainSync(activity::finish);
            committed.delete();
            store.remove(oldKey);
            store.remove(replacement);
        }
    }
}
