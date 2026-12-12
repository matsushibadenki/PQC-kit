#ifndef PQC_KIT_WINDOWS_LOGIN_INTERNAL_H
#define PQC_KIT_WINDOWS_LOGIN_INTERNAL_H

#include "pqc_kit_windows.h"

/* Private entry point shared by the Hello adapter and its regression test. */
#ifdef __cplusplus
extern "C" {
#endif
typedef pqc_kit_status (*pqc_windows_verify_user)(HWND, const wchar_t *);
pqc_kit_status pqc_windows_respond_after_verification(HWND owner, const wchar_t *prompt,
    pqc_kit_bytes challenge, pqc_kit_bytes account, pqc_kit_bytes audience,
    pqc_kit_bytes key_id, pqc_windows_verify_user verify_user, pqc_kit_buffer **out);
#ifdef __cplusplus
}
#endif
#endif
