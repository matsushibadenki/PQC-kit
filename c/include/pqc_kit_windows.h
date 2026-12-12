#ifndef PQC_KIT_WINDOWS_H
#define PQC_KIT_WINDOWS_H

#include <windows.h>
#include "pqc_kit.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Generate a dedicated login key. Return only the public key; the encrypted
 * seed is saved for the current Windows user. Keep the public key or its
 * full SHA-256 ID with the application's trusted enrollment settings.
 */
pqc_kit_status pqc_kit_windows_create_login_key(pqc_kit_buffer **public_key);

/* Idempotent local deletion. Revoke the public key at the server separately. */
pqc_kit_status pqc_kit_windows_remove_login_key(pqc_kit_bytes key_id);

/* Call on a background thread from the interactive Windows user session.
 * Keep the application's active owner window and its message loop alive
 * for the duration of the call. Use a locally configured prompt.
 * Submit out only on PQC_KIT_OK, on the issuing HTTP login attempt.
 */
pqc_kit_status pqc_kit_windows_respond(HWND owner, const wchar_t *prompt,
    pqc_kit_bytes challenge, pqc_kit_bytes account, pqc_kit_bytes audience,
    pqc_kit_bytes key_id, pqc_kit_buffer **out);

#ifdef __cplusplus
}
#endif
#endif
