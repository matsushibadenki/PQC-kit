package org.pqckit;

import android.app.Activity;
import android.app.Instrumentation;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.SystemClock;
import android.util.Base64;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;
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

    private static void awaitRotation(Instrumentation test, File committed, byte[] newPublicKey) throws Exception {
        Bundle status = new Bundle();
        status.putString("rotate_to", Base64.encodeToString(newPublicKey, Base64.NO_WRAP));
        test.sendStatus(1, status);
        long deadline = SystemClock.elapsedRealtime() + 30000;
        while (!committed.isFile()) {
            if (SystemClock.elapsedRealtime() >= deadline) throw new AssertionError("Rotation did not commit");
            Thread.sleep(50);
        }
    }

    public static void run(Instrumentation test, String origin, String run, byte[] seed) throws Exception {
        if (!run.matches("[0-9a-f]{32}")) throw new IllegalArgumentException("Invalid run ID");
        Activity activity = LoginApprovalCheck.launch(test);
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
            byte[] proof = store.respond(oldKey, first.data, ACCOUNT, origin);
            String session = request(origin, "/login/verify", first.attempt, proof, 200).json().getString("access_token");
            if (!ACCOUNT.equals(request(origin, "/me", session, null, 200).json().getString("account"))) {
                throw new AssertionError("Wrong legacy session account");
            }
            Reply pending = request(origin, "/login/challenge", null, start, 200);
            if (first.attempt.equals(pending.attempt)) throw new AssertionError("Expected a fresh ticket");
            byte[] newSeed = PqcKit.newSignerSeed();
            try {
                LoginApprovalCheck.step(test, "enroll");
                replacement = store.saveForLogin(newSeed, activity, "Protect login key", new CancellationSignal());
            } finally { Arrays.fill(newSeed, (byte) 0); }
            if (Arrays.equals(oldKey, replacement)) throw new AssertionError("Expected a distinct replacement");
            awaitRotation(test, committed, replacement);

            // Keep the old local key until the server has rejected its otherwise valid proof and bearer.
            proof = store.respond(oldKey, pending.data, ACCOUNT, origin);
            request(origin, "/login/verify", pending.attempt, proof, 401);
            request(origin, "/me", session, null, 401);
            request(origin, "/login/challenge", null, start, 401);
            LoginApprovalCheck.checkLogins(test, activity, origin, replacement, "approve", "approve_again", "cancel_again");
        } finally {
            Arrays.fill(seed, (byte) 0);
            test.runOnMainSync(activity::finish);
            committed.delete();
            store.remove(oldKey);
            if (replacement != null) store.remove(replacement);
        }
    }
}
