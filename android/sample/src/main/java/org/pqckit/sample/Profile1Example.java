package org.pqckit.sample;

import java.security.GeneralSecurityException;
import java.util.Arrays;
import org.pqckit.PqcKit;

public final class Profile1Example {
    private Profile1Example() {}

    public static byte[] roundTrip(byte[] document) throws GeneralSecurityException {
        byte[] recipient = PqcKit.newRecipientSeed();
        byte[] signer = PqcKit.newSignerSeed();
        try {
            byte[] envelope = PqcKit.seal(PqcKit.recipientPublicKey(recipient), document);
            byte[] signature = PqcKit.sign(signer, envelope);
            if (!PqcKit.verify(PqcKit.signerPublicKey(signer), envelope, signature)) {
                throw new GeneralSecurityException("Signature verification failed");
            }
            return PqcKit.open(recipient, envelope);
        } finally {
            Arrays.fill(recipient, (byte) 0);
            Arrays.fill(signer, (byte) 0);
        }
    }
}
