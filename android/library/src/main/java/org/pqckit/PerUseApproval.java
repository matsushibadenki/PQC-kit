package org.pqckit;

import android.annotation.TargetApi;
import android.app.Activity;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.CancellationSignal;
import android.os.Looper;
import android.os.OperationCanceledException;
import java.security.GeneralSecurityException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import javax.crypto.Cipher;

/** A single outstanding Keystore operation. Created on a worker, OS callbacks run on the main thread. */
@TargetApi(30)
final class PerUseApproval {
    private final Activity activity;
    private final String title;
    final CancellationSignal cancellation;

    PerUseApproval(Activity activity, String title, CancellationSignal cancellation) {
        if (Build.VERSION.SDK_INT < 30) throw new UnsupportedOperationException("Android 11 required");
        if (Looper.myLooper() == Looper.getMainLooper()) throw new IllegalStateException("Use a worker thread");
        if (activity == null || title == null || title.trim().isEmpty() || cancellation == null) {
            throw new IllegalArgumentException("Activity, localized prompt title and cancellation signal required");
        }
        this.activity = activity;
        this.title = title;
        this.cancellation = cancellation;
        cancellation.throwIfCanceled();
    }

    void authorize(Cipher cipher) throws GeneralSecurityException {
        cancellation.throwIfCanceled();
        CompletableFuture<Void> authorized = new CompletableFuture<>();
        BiometricPrompt prompt = new BiometricPrompt.Builder(activity).setTitle(title)
                .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG
                        | BiometricManager.Authenticators.DEVICE_CREDENTIAL).build();
        BiometricPrompt.AuthenticationCallback callback = new BiometricPrompt.AuthenticationCallback() {
            @Override public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
                if (result.getCryptoObject() != null && result.getCryptoObject().getCipher() == cipher) {
                    authorized.complete(null);
                } else {
                    authorized.completeExceptionally(new GeneralSecurityException("Unrecognized operation"));
                }
            }

            @Override public void onAuthenticationError(int code, CharSequence description) {
                if (code == BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED
                        || code == BiometricPrompt.BIOMETRIC_ERROR_CANCELED) {
                    authorized.completeExceptionally(new OperationCanceledException());
                } else {
                    authorized.completeExceptionally(new GeneralSecurityException("Authentication error " + code));
                }
            }
        };
        CancellationSignal promptSignal = new CancellationSignal();
        cancellation.setOnCancelListener(() -> {
            authorized.completeExceptionally(new OperationCanceledException());
            promptSignal.cancel();
        });
        try {
            cancellation.throwIfCanceled();
            prompt.authenticate(new BiometricPrompt.CryptoObject(cipher), promptSignal, activity.getMainExecutor(), callback);
            authorized.get();
        } catch (InterruptedException e) {
            cancellation.cancel();
            Thread.currentThread().interrupt();
            throw new OperationCanceledException();
        } catch (ExecutionException e) {
            if (e.getCause() instanceof OperationCanceledException) throw (OperationCanceledException) e.getCause();
            throw new GeneralSecurityException("Device authentication failed", e.getCause());
        } finally {
            cancellation.setOnCancelListener(null);
        }
        cancellation.throwIfCanceled();
    }
}
