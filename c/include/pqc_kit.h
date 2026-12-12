#ifndef PQC_KIT_H
#define PQC_KIT_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define PQC_KIT_ABI_VERSION 1u
#define PQC_KIT_RECIPIENT_SEED_SIZE 32u
#define PQC_KIT_SIGNER_SEED_SIZE 64u

typedef int32_t pqc_kit_status;
enum {
    PQC_KIT_OK = 0,
    PQC_KIT_INVALID_ARGUMENT = 1,
    PQC_KIT_INVALID_KEY = 2,
    PQC_KIT_INVALID_ENVELOPE = 3,
    PQC_KIT_CRYPTO_FAILURE = 4,
    PQC_KIT_REJECTED = 5,
    PQC_KIT_INVALID_CHALLENGE = 6,
    PQC_KIT_INTERNAL_ERROR = 7,
    PQC_KIT_USER_CANCELLED = 8,
    PQC_KIT_CREDENTIAL_UNAVAILABLE = 9
};

typedef struct pqc_kit_bytes {
    const uint8_t *data;
    size_t len;
} pqc_kit_bytes;

typedef struct pqc_kit_recipient pqc_kit_recipient;
typedef struct pqc_kit_signer pqc_kit_signer;
typedef struct pqc_kit_buffer pqc_kit_buffer;

/*
 * Inputs are borrowed for the call. Pass NULL with len == 0 for empty input.
 * Nonempty inputs must be readable and remain unchanged for the call.
 * Each output slot must be writable, separate from inputs and hold no live
 * allocation. On failure, a supplied output slot is set to NULL.
 * Pass only live handles of the declared type. Finish all uses before freeing
 * a handle once with its matching function. Free functions accept NULL.
 */
uint32_t pqc_kit_abi_version(void);

pqc_kit_status pqc_kit_recipient_generate(pqc_kit_recipient **out);
pqc_kit_status pqc_kit_recipient_from_seed(pqc_kit_bytes seed, pqc_kit_recipient **out);
pqc_kit_status pqc_kit_recipient_export_seed(const pqc_kit_recipient *key, pqc_kit_buffer **out);
pqc_kit_status pqc_kit_recipient_public_key(const pqc_kit_recipient *key, pqc_kit_buffer **out);
void pqc_kit_recipient_free(pqc_kit_recipient *key);

pqc_kit_status pqc_kit_signer_generate(pqc_kit_signer **out);
pqc_kit_status pqc_kit_signer_from_seed(pqc_kit_bytes seed, pqc_kit_signer **out);
pqc_kit_status pqc_kit_signer_export_seed(const pqc_kit_signer *key, pqc_kit_buffer **out);
pqc_kit_status pqc_kit_signer_public_key(const pqc_kit_signer *key, pqc_kit_buffer **out);
void pqc_kit_signer_free(pqc_kit_signer *key);

pqc_kit_status pqc_kit_seal(pqc_kit_bytes public_key, pqc_kit_bytes plaintext, pqc_kit_buffer **out);
pqc_kit_status pqc_kit_open(const pqc_kit_recipient *key, pqc_kit_bytes envelope, pqc_kit_buffer **out);
pqc_kit_status pqc_kit_sign(const pqc_kit_signer *key, pqc_kit_bytes message, pqc_kit_buffer **out);
/* PQC_KIT_OK means both signatures verified. */
pqc_kit_status pqc_kit_verify(pqc_kit_bytes public_key, pqc_kit_bytes message, pqc_kit_bytes signature);
pqc_kit_status pqc_kit_signer_key_id(pqc_kit_bytes public_key, pqc_kit_buffer **out);

/* Raw UTF-8 JSON challenge and trusted, local UTF-8 account and audience.
 * Send the returned JSON on the issuing login attempt. The server checks
 * expiry and one-time use.
 */
pqc_kit_status pqc_kit_respond(const pqc_kit_signer *key, pqc_kit_bytes challenge,
                              pqc_kit_bytes account, pqc_kit_bytes audience, pqc_kit_buffer **out);

/* Request fresh OS approval for this login and write exactly 64 bytes into
 * seed only on approval. Return PQC_KIT_OK, PQC_KIT_USER_CANCELLED or
 * PQC_KIT_CREDENTIAL_UNAVAILABLE. Never retain seed, throw or longjmp.
 * The host owns context and must clear any copies it makes.
 */
typedef pqc_kit_status (*pqc_kit_login_approval)(
    void *context, uint8_t seed[PQC_KIT_SIGNER_SEED_SIZE]);

/* Supply the full 32-byte signing key ID from trusted local enrollment.
 * After validating the challenge and local context, calls approve once,
 * synchronously on the calling thread. No signer or approval is retained.
 * The server remains responsible for expiry and one-time use.
 */
pqc_kit_status pqc_kit_respond_with_approval(
    pqc_kit_bytes challenge, pqc_kit_bytes account, pqc_kit_bytes audience,
    pqc_kit_bytes key_id, pqc_kit_login_approval approve, void *context, pqc_kit_buffer **out);

/* A read-only view valid until buffer_free. Empty views have data == NULL.
 * Freeing the owner clears its Rust allocation. Protect any copies you make.
 */
pqc_kit_bytes pqc_kit_buffer_view(const pqc_kit_buffer *buffer);
void pqc_kit_buffer_free(pqc_kit_buffer *buffer);

#ifdef __cplusplus
}
#endif

#endif
