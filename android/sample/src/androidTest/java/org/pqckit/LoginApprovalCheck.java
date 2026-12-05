package org.pqckit;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.OperationCanceledException;
import java.net.HttpURLConnection;
import java.net.URI;
import java.security.GeneralSecurityException;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.atomic.AtomicInteger;

public final class LoginApprovalCheck {
    static void step(Instrumentation test, String step) {
        Bundle status = new Bundle();
        status.putString("login_step", step);
        test.sendStatus(1, status);
    }

    public static void run(Instrumentation test, String origin, byte[] seed) throws Exception {
        Activity activity = launch(test);
        DeviceSignerStore store = new DeviceSignerStore(activity);
        byte[] publicKey = PqcKit.signerPublicKey(seed);
        try {
            store.remove(publicKey);
            // A legacy wrapping key cannot silently satisfy the per-use requirement.
            store.save(seed);
            try {
                store.saveForLogin(seed, activity, "Protect login key", new CancellationSignal());
                throw new AssertionError("Accepted legacy wrapping key");
            } catch (GeneralSecurityException expected) {
                store.remove(publicKey);
            }
            step(test, "enroll");
            if (!Arrays.equals(publicKey, store.saveForLogin(seed, activity, "Protect login key", new CancellationSignal()))) {
                throw new AssertionError("Enrollment key mismatch");
            }
            Arrays.fill(seed, (byte) 0);
            checkLogins(test, activity, origin, publicKey, "cancel", "approve", "cancel_again");
        } finally {
            Arrays.fill(seed, (byte) 0);
            test.runOnMainSync(activity::finish);
            store.remove(publicKey);
        }
    }

    static Activity launch(Instrumentation test) {
        return test.startActivitySync(new Intent()
                .setClassName(test.getTargetContext(), "org.pqckit.sample.LoginTestActivity")
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    static void checkLogins(Instrumentation test, Activity activity, String origin, byte[] publicKey,
                            String... decisions) throws Exception {
        AtomicInteger signatures = new AtomicInteger();
        AtomicReference<byte[]> signedChallenge = new AtomicReference<>();
        DeviceSignerStore store = new DeviceSignerStore(activity, (key, json, account, audience) -> {
            signatures.incrementAndGet();
            signedChallenge.set(json);
            return PqcKit.respond(key, json, account, audience);
        });
        KeystoreLoginClient client = new KeystoreLoginClient(store, "android-login", URI.create(origin), publicKey);
        for (String decision : decisions) {
            step(test, decision);
            int before = signatures.get();
            try {
                KeystoreLoginClient.Grant grant = client.login(activity, "Approve device login", new CancellationSignal());
                if (!decision.startsWith("approve") || signatures.get() != before + 1) {
                    throw new AssertionError("Unexpected signature or grant");
                }
                // Attempt an independent unprompted decryption immediately after the approved operation.
                try {
                    store.respond(publicKey, signedChallenge.get(), "android-login", origin);
                    throw new AssertionError("Reused previous Keystore authorization");
                } catch (GeneralSecurityException expected) {
                    if (signatures.get() != before + 1) throw new AssertionError("Reached JNI without approval");
                }
                HttpURLConnection me = (HttpURLConnection) URI.create(origin + "/me").toURL().openConnection();
                try {
                    me.setInstanceFollowRedirects(false);
                    me.setConnectTimeout(10000);
                    me.setReadTimeout(10000);
                    me.setRequestProperty("Authorization", "Bearer " + grant.accessToken);
                    if (me.getResponseCode() != 200) throw new AssertionError("Unusable grant");
                } finally { me.disconnect(); }
            } catch (OperationCanceledException expected) {
                if (decision.startsWith("approve") || signatures.get() != before) {
                    throw new AssertionError("Unexpected cancellation or signature");
                }
            }
        }
    }
}
