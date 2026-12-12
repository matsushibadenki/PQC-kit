/* Shared C11/C++17 driver for the installed Windows adapter. */
#include "../windows/login_internal.h"
#include <stdio.h>
#include <string.h>

static pqc_kit_bytes windows_bytes(const char *value)
{
    pqc_kit_bytes bytes = { (const uint8_t *)value, strlen(value) };
    return bytes;
}

static int decode_id(const char *hex, uint8_t id[32])
{
    const char digits[] = "0123456789abcdef";
    if (strlen(hex) != 64) return 0;
    for (size_t i = 0; i < 32; ++i) {
        const char *high = strchr(digits, hex[2 * i]);
        const char *low = strchr(digits, hex[2 * i + 1]);
        if (!high || !low) return 0;
        id[i] = (uint8_t)((high - digits) * 16 + (low - digits));
    }
    return 1;
}

static int approval_calls;
static pqc_kit_status decision;
#ifdef __cplusplus
extern "C"
#endif
pqc_kit_status scripted_hello(HWND owner, const wchar_t *prompt)
{
    (void)owner;
    (void)prompt;
    ++approval_calls;
    return decision;
}

struct hello_login {
    HWND owner;
    pqc_kit_bytes challenge;
    pqc_kit_bytes account;
    pqc_kit_bytes audience;
    pqc_kit_bytes id;
    pqc_kit_buffer *proof;
    pqc_kit_status status;
};

static DWORD WINAPI run_hello(void *context)
{
    struct hello_login *login = (struct hello_login *)context;
    login->status = pqc_kit_windows_respond(login->owner, L"Approve PQC Kit test device login",
        login->challenge, login->account, login->audience, login->id, &login->proof);
    return 0;
}

static int interactive_hello(struct hello_login *login)
{
    login->owner = CreateWindowExW(0, L"STATIC", L"PQC Kit Windows Hello test",
        WS_OVERLAPPEDWINDOW | WS_VISIBLE | SS_CENTER, CW_USEDEFAULT, CW_USEDEFAULT, 360, 140,
        NULL, NULL, GetModuleHandleW(NULL), NULL);
    if (!login->owner) return 0;
    SetForegroundWindow(login->owner);
    HANDLE worker = CreateThread(NULL, 0, run_hello, login, 0, NULL);
    if (!worker) {
        DestroyWindow(login->owner);
        return 0;
    }
    while (MsgWaitForMultipleObjects(1, &worker, FALSE, INFINITE, QS_ALLINPUT) == WAIT_OBJECT_0 + 1) {
        MSG message;
        while (PeekMessageW(&message, NULL, 0, 0, PM_REMOVE)) {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    WaitForSingleObject(worker, INFINITE);
    CloseHandle(worker);
    DestroyWindow(login->owner);
    return 1;
}

static int windows_login(int argc, char **argv)
{
    const char *mode = argv[1];
    if (argc == 2 && strcmp(mode, "--windows-enroll") == 0) {
        pqc_kit_buffer *pub = NULL;
        if (pqc_kit_windows_create_login_key(&pub) != PQC_KIT_OK) return 1;
        pqc_kit_bytes key = pqc_kit_buffer_view(pub);
        for (size_t i = 0; i < key.len; ++i) printf("%02x", (unsigned int)key.data[i]);
        putchar('\n');
        pqc_kit_buffer_free(pub);
        return 0;
    }
    uint8_t raw_id[32];
    if (argc < 3 || !decode_id(argv[2], raw_id)) return 2;
    pqc_kit_bytes id = { raw_id, sizeof raw_id };
    if (argc == 3 && strcmp(mode, "--windows-remove") == 0) {
        return pqc_kit_windows_remove_login_key(id) == PQC_KIT_OK ? 0 : 1;
    }
    if (argc != 5) return 2;
    const int real = strcmp(mode, "--windows-hello") == 0;
    const int missing = strcmp(mode, "--windows-unavailable") == 0;
    if (!real && !missing && strcmp(mode, "--windows-test") != 0) return 2;

    const pqc_kit_status expected[] = { PQC_KIT_OK, PQC_KIT_USER_CANCELLED };
    int rounds = missing ? 1 : 2;
    for (int round = 0; round < rounds; ++round) {
        char json[8192];
        if (!fgets(json, sizeof json, stdin) || !strchr(json, '\n')) return 2;
        struct hello_login login = { NULL, windows_bytes(json), windows_bytes(argv[3]),
            windows_bytes(argv[4]), id, NULL, PQC_KIT_INTERNAL_ERROR };
        if (real) {
            fprintf(stderr, "%s the Windows Hello prompt.\n", round == 0 ? "Approve" : "Cancel");
            if (!interactive_hello(&login)) return 1;
        } else {
            if (pqc_kit_windows_respond(NULL, L"test", login.challenge, login.account,
                                       login.audience, id, &login.proof) != PQC_KIT_INVALID_ARGUMENT ||
                login.proof) return 1;
            decision = expected[round];
            login.status = pqc_windows_respond_after_verification(NULL, L"test", login.challenge,
                login.account, login.audience, id, scripted_hello, &login.proof);
            if (approval_calls != round + 1) return 1;
        }
        const pqc_kit_status want = missing ? PQC_KIT_CREDENTIAL_UNAVAILABLE : expected[round];
        if (login.status != want || (login.proof != NULL) != (want == PQC_KIT_OK)) {
            fprintf(stderr, "Windows login returned %d, expected %d\n", (int)login.status, (int)want);
            pqc_kit_buffer_free(login.proof);
            return 1;
        }
        if (login.proof) {
            pqc_kit_bytes body = pqc_kit_buffer_view(login.proof);
            const size_t written = fwrite(body.data, 1, body.len, stdout);
            pqc_kit_buffer_free(login.proof);
            if (written != body.len || putchar('\n') == EOF || fflush(stdout) != 0) return 1;
        }
    }
    return 0;
}
