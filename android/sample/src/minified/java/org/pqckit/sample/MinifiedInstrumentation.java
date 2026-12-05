package org.pqckit.sample;

import android.app.Activity;
import android.app.Instrumentation;
import android.os.Bundle;
import android.util.Base64;
import android.util.Log;
import java.util.Arrays;
import org.pqckit.DeviceSignerStore;
import org.pqckit.PqcKit;

/** Runs inside the shrunk APK, so all Java-to-JNI calls follow the consumer's R8 rules. */
public final class MinifiedInstrumentation extends Instrumentation {
    private Bundle arguments;

    @Override public void onCreate(Bundle args) {
        super.onCreate(args);
        arguments = args;
        start();
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            DeviceSignerStore store = new DeviceSignerStore(getTargetContext());
            switch (arguments.getString("action", "fixtures")) {
                case "enroll":
                    byte[] seed = PqcKit.newSignerSeed();
                    try {
                        result.putString("publicKey", Base64.encodeToString(store.save(seed), Base64.NO_WRAP));
                    } finally {
                        Arrays.fill(seed, (byte) 0);
                    }
                    break;
                case "authenticate":
                    respond(store, decode("publicKey"), "live", result);
                    break;
                case "remove":
                    store.remove(decode("publicKey"));
                    break;
                case "fixtures":
                    checkFixtures(store, result);
                    break;
                default:
                    throw new IllegalArgumentException("Unknown instrumentation action");
            }
            finish(Activity.RESULT_OK, result);
        } catch (Exception | AssertionError | LinkageError failure) {
            result.putString("failure", Log.getStackTraceString(failure));
            finish(Activity.RESULT_CANCELED, result);
        }
    }

    private byte[] decode(String name) {
        return Base64.decode(arguments.getString(name), Base64.DEFAULT);
    }

    private void respond(DeviceSignerStore store, byte[] publicKey, String name, Bundle result)
            throws Exception {
        byte[] response = store.respond(publicKey, decode(name), "device-鍵", "files.example");
        result.putString(name, Base64.encodeToString(response, Base64.NO_WRAP));
    }

    private void checkFixtures(DeviceSignerStore store, Bundle result) throws Exception {
        byte[] document = {0, 1, -1, 0};
        if (!Arrays.equals(document, Profile1Example.roundTrip(document))) {
            throw new AssertionError("Encrypted and signed document did not round-trip");
        }
        byte[] fixtureSeed = decode("seed");
        byte[] publicKey;
        try {
            publicKey = store.save(fixtureSeed);
        } finally {
            Arrays.fill(fixtureSeed, (byte) 0);
        }
        try {
            for (String name : new String[]{"frozen", "live"}) {
                respond(store, publicKey, name, result);
            }
        } finally {
            store.remove(publicKey);
        }
    }
}
