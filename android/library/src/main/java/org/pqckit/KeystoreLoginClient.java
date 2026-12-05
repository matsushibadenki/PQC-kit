package org.pqckit;

import android.app.Activity;
import android.os.CancellationSignal;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Device login for API 30+. Supply an account, public key and service origin from trusted local configuration. */
public final class KeystoreLoginClient {
    private final DeviceSignerStore store;
    private final String account;
    private final URI origin;
    private final byte[] publicKey;
    private final byte[] keyId;

    public KeystoreLoginClient(DeviceSignerStore store, String account, URI origin, byte[] publicKey)
            throws GeneralSecurityException {
        if (origin.getHost() == null || origin.getRawUserInfo() != null || origin.getRawQuery() != null
                || origin.getRawFragment() != null || !"".equals(origin.getRawPath())
                || !("https".equals(origin.getScheme()) || ("http".equals(origin.getScheme())
                        && "127.0.0.1".equals(origin.getHost())))
                || origin.toString().getBytes(StandardCharsets.UTF_8).length > 255 || account.isEmpty()
                || account.getBytes(StandardCharsets.UTF_8).length > 255 || publicKey.length != 1984) {
            throw new IllegalArgumentException("Invalid login configuration");
        }
        this.store = store;
        this.account = account;
        this.origin = origin;
        this.publicKey = publicKey.clone();
        this.keyId = MessageDigest.getInstance("SHA-256").digest(this.publicKey);
    }

    public static final class Grant {
        public final String accessToken;
        public final long expiresIn;
        private Grant(String token, long seconds) { accessToken = token; expiresIn = seconds; }
    }

    /** Call on a worker with a foreground activity and a fresh signal. Cancel the signal when leaving the flow. */
    public Grant login(Activity activity, String localizedTitle, CancellationSignal cancellation)
            throws IOException, GeneralSecurityException {
        PerUseApproval approval = new PerUseApproval(activity, localizedTitle, cancellation);
        try {
            JSONArray id = new JSONArray();
            for (byte b : keyId) id.put(b & 255);
            byte[] request = new JSONObject().put("account", account).put("key_id", id)
                    .toString().getBytes(StandardCharsets.UTF_8);
            Reply challenge = post("/login/challenge", request, null);
            String attempt = token(challenge.attempt);
            PqcKit.validateLoginChallenge(challenge.body, keyId, account, origin.toString());
            byte[] proof = store.respond(publicKey, challenge.body, account, origin.toString(), approval);
            cancellation.throwIfCanceled();
            Reply reply = post("/login/verify", proof, attempt);
            JSONObject grant = new JSONObject(new String(reply.body, StandardCharsets.UTF_8));
            long seconds = grant.getLong("expires_in");
            if (seconds <= 0) throw new IOException("Invalid session lifetime");
            return new Grant(token(grant.getString("access_token")), seconds);
        } catch (JSONException e) {
            throw new IOException("Invalid login response");
        }
    }

    private static String token(String value) throws IOException {
        if (value == null || !value.matches("[0-9a-f]{64}")) throw new IOException("Invalid login token");
        return value;
    }

    private static final class Reply {
        final String attempt;
        final byte[] body;
        Reply(String attempt, byte[] body) { this.attempt = attempt; this.body = body; }
    }

    private Reply post(String path, byte[] body, String attempt) throws IOException {
        HttpURLConnection connection = (HttpURLConnection) origin.resolve(path).toURL().openConnection();
        try {
            connection.setConnectTimeout(10000);
            connection.setReadTimeout(10000);
            connection.setInstanceFollowRedirects(false);
            connection.setUseCaches(false);
            connection.setRequestMethod("POST");
            connection.setDoOutput(true);
            connection.setFixedLengthStreamingMode(body.length);
            connection.setRequestProperty("Content-Type", "application/json");
            if (attempt != null) connection.setRequestProperty("Authorization", "Bearer " + attempt);
            try (OutputStream out = connection.getOutputStream()) { out.write(body); }
            int status = connection.getResponseCode();
            if (status != 200) throw new IOException("Login HTTP status " + status);
            try (InputStream in = connection.getInputStream()) {
                ByteArrayOutputStream result = new ByteArrayOutputStream();
                byte[] buffer = new byte[1024];
                for (int n; (n = in.read(buffer)) != -1;) {
                    if (result.size() + n > 8192) throw new IOException("Oversized login response");
                    result.write(buffer, 0, n);
                }
                return new Reply(connection.getHeaderField("x-login-attempt"), result.toByteArray());
            }
        } finally {
            connection.disconnect();
        }
    }
}
