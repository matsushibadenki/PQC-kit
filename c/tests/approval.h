/* Shared by the installed C11 and C++17 consumers. Only public test fixtures
 * are read here. A real host must require OS approval before reading its key. */
#include <stdio.h>
#include <string.h>

struct approval_fixture {
    const char *path;
    int calls;
    pqc_kit_status decision;
};

#ifdef __cplusplus
extern "C"
#endif
pqc_kit_status approve_fixture(void *context, uint8_t seed[PQC_KIT_SIGNER_SEED_SIZE])
{
    struct approval_fixture *fixture = (struct approval_fixture *)context;
    ++fixture->calls;
    fputs("approval requested\n", stderr);
    for (size_t i = 0; i < PQC_KIT_SIGNER_SEED_SIZE; ++i) {
        if (seed[i] != 0) return PQC_KIT_INTERNAL_ERROR;
    }
    if (fixture->decision != PQC_KIT_OK) {
        /* Simulate a partially written secret even on failure. */
        memset(seed, 0xab, 32);
        return fixture->decision;
    }
    FILE *file = fopen(fixture->path, "rb");
    if (!file) return PQC_KIT_CREDENTIAL_UNAVAILABLE;
    size_t n = fread(seed, 1, PQC_KIT_SIGNER_SEED_SIZE, file);
    int complete = n == PQC_KIT_SIGNER_SEED_SIZE && fgetc(file) == EOF && !ferror(file);
    return fclose(file) == 0 && complete ? PQC_KIT_OK : PQC_KIT_CREDENTIAL_UNAVAILABLE;
}

static pqc_kit_status approved_response(const char *path, pqc_kit_bytes challenge,
    pqc_kit_bytes account, pqc_kit_bytes audience, pqc_kit_bytes id, pqc_kit_buffer **out)
{
    struct approval_fixture fixture = { path, 0, PQC_KIT_USER_CANCELLED };
    if (pqc_kit_respond_with_approval(challenge, account, audience, id, NULL, &fixture, out)
        != PQC_KIT_INVALID_ARGUMENT || *out) return PQC_KIT_INTERNAL_ERROR;
    if (pqc_kit_respond_with_approval(challenge, account, audience, id, approve_fixture, &fixture, NULL)
        != PQC_KIT_INVALID_ARGUMENT || fixture.calls) return PQC_KIT_INTERNAL_ERROR;
    pqc_kit_status status = pqc_kit_respond_with_approval(
        challenge, account, audience, id, approve_fixture, &fixture, out);
    /* Invalid inputs must never reach the callback. */
    if (fixture.calls == 0 && *out == NULL && status != PQC_KIT_OK) return status;
    if (fixture.calls != 1 || status != PQC_KIT_USER_CANCELLED || *out) return PQC_KIT_INTERNAL_ERROR;

    fixture.decision = -1;
    status = pqc_kit_respond_with_approval(challenge, account, audience, id, approve_fixture, &fixture, out);
    if (fixture.calls != 2 || status != PQC_KIT_CREDENTIAL_UNAVAILABLE || *out) return PQC_KIT_INTERNAL_ERROR;

    fixture.decision = PQC_KIT_OK;
    status = pqc_kit_respond_with_approval(challenge, account, audience, id, approve_fixture, &fixture, out);
    if (fixture.calls != 3) return PQC_KIT_INTERNAL_ERROR;
    if (status != PQC_KIT_OK) return *out ? PQC_KIT_INTERNAL_ERROR : status;

    /* Keep the successful response alive. It must not authorize another call. */
    fixture.decision = PQC_KIT_USER_CANCELLED;
    pqc_kit_buffer *cancelled = NULL;
    status = pqc_kit_respond_with_approval(challenge, account, audience, id, approve_fixture, &fixture, &cancelled);
    if (fixture.calls != 4 || status != PQC_KIT_USER_CANCELLED || cancelled) return PQC_KIT_INTERNAL_ERROR;
    return PQC_KIT_OK;
}
