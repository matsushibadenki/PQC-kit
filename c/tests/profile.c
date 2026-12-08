#include "pqc_kit.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(condition) do { \
    if (!(condition)) { \
        fprintf(stderr, "Line %d: %s\n", __LINE__, #condition); \
        exit(EXIT_FAILURE); \
    } \
} while (0)

static pqc_kit_bytes fixture(const char *name, uint8_t *storage, size_t capacity)
{
    FILE *file = fopen(name, "rb");
    CHECK(file != NULL);
    size_t len = fread(storage, 1, capacity, file);
    CHECK(!ferror(file) && len > 0 && fgetc(file) == EOF && !ferror(file));
    CHECK(fclose(file) == 0);
    return (pqc_kit_bytes){ storage, len };
}

static void expect_bytes(const pqc_kit_buffer *buffer, pqc_kit_bytes expected)
{
    pqc_kit_bytes actual = pqc_kit_buffer_view(buffer);
    CHECK(actual.len == expected.len);
    CHECK(actual.len == 0 || memcmp(actual.data, expected.data, actual.len) == 0);
}

static void encryption(void)
{
    uint8_t seed_file[PQC_KIT_RECIPIENT_SEED_SIZE], key_file[1216], envelope_file[4096], plaintext_file[1024];
    pqc_kit_bytes seed = fixture("recipient.seed", seed_file, sizeof seed_file);
    pqc_kit_bytes public_key = fixture("recipient.pub", key_file, sizeof key_file);
    pqc_kit_bytes envelope = fixture("envelope.bin", envelope_file, sizeof envelope_file);
    pqc_kit_bytes plaintext = fixture("plaintext.bin", plaintext_file, sizeof plaintext_file);
    pqc_kit_recipient *key = NULL;
    pqc_kit_recipient *other = NULL;
    pqc_kit_buffer *result = NULL;
    CHECK(pqc_kit_recipient_generate(&other) == PQC_KIT_OK);
    CHECK(pqc_kit_recipient_from_seed(seed, &key) == PQC_KIT_OK);
    CHECK(pqc_kit_recipient_export_seed(key, &result) == PQC_KIT_OK);
    expect_bytes(result, seed);
    pqc_kit_buffer_free(result);
    result = NULL;
    CHECK(pqc_kit_recipient_public_key(key, &result) == PQC_KIT_OK);
    expect_bytes(result, public_key);
    pqc_kit_buffer_free(result);
    result = NULL;
    CHECK(pqc_kit_open(key, envelope, &result) == PQC_KIT_OK);
    expect_bytes(result, plaintext);
    pqc_kit_buffer_free(result);
    result = NULL;

    CHECK(pqc_kit_open(other, envelope, &result) == PQC_KIT_INVALID_ENVELOPE && result == NULL);
    envelope_file[envelope.len - 1] ^= 1;
    CHECK(pqc_kit_open(key, envelope, &result) == PQC_KIT_INVALID_ENVELOPE && result == NULL);
    CHECK(pqc_kit_seal(public_key, (pqc_kit_bytes){ NULL, 1 }, &result) == PQC_KIT_INVALID_ARGUMENT);
    CHECK(result == NULL);
    CHECK(pqc_kit_seal(public_key, plaintext, &result) == PQC_KIT_OK);
    pqc_kit_buffer *opened = NULL;
    CHECK(pqc_kit_open(key, pqc_kit_buffer_view(result), &opened) == PQC_KIT_OK);
    expect_bytes(opened, plaintext);
    pqc_kit_buffer_free(opened);
    pqc_kit_buffer_free(result);
    opened = NULL;
    result = NULL;
    const pqc_kit_bytes empty = { NULL, 0 };
    CHECK(pqc_kit_seal(public_key, empty, NULL) == PQC_KIT_INVALID_ARGUMENT);
    CHECK(pqc_kit_seal(public_key, empty, &result) == PQC_KIT_OK);
    CHECK(pqc_kit_open(key, pqc_kit_buffer_view(result), &opened) == PQC_KIT_OK);
    CHECK(opened != NULL && pqc_kit_buffer_view(opened).data == NULL);
    expect_bytes(opened, empty);
    pqc_kit_buffer_free(opened);
    pqc_kit_buffer_free(result);
    pqc_kit_recipient_free(other);
    pqc_kit_recipient_free(key);
}

static void signatures(void)
{
    uint8_t seed_file[PQC_KIT_SIGNER_SEED_SIZE], key_file[1984], signature_file[3379], envelope_file[4096];
    pqc_kit_bytes seed = fixture("signer.seed", seed_file, sizeof seed_file);
    pqc_kit_bytes public_key = fixture("signer.pub", key_file, sizeof key_file);
    pqc_kit_bytes signature = fixture("signature.bin", signature_file, sizeof signature_file);
    pqc_kit_bytes message = fixture("envelope.bin", envelope_file, sizeof envelope_file);
    pqc_kit_signer *key = NULL;
    pqc_kit_buffer *result = NULL;
    CHECK(pqc_kit_signer_from_seed((pqc_kit_bytes){ seed.data, seed.len - 1 }, &key) == PQC_KIT_INVALID_KEY);
    CHECK(key == NULL);
    CHECK(pqc_kit_signer_from_seed(seed, &key) == PQC_KIT_OK);
    CHECK(pqc_kit_signer_export_seed(key, &result) == PQC_KIT_OK);
    expect_bytes(result, seed);
    pqc_kit_buffer_free(result);
    result = NULL;
    CHECK(pqc_kit_signer_public_key(key, &result) == PQC_KIT_OK);
    expect_bytes(result, public_key);
    pqc_kit_buffer_free(result);
    result = NULL;
    CHECK(pqc_kit_verify(public_key, message, signature) == PQC_KIT_OK);
    signature_file[6] ^= 1;
    CHECK(pqc_kit_verify(public_key, message, signature) == PQC_KIT_REJECTED);
    signature_file[6] ^= 1;
    signature_file[signature.len - 1] ^= 1;
    CHECK(pqc_kit_verify(public_key, message, signature) == PQC_KIT_REJECTED);
    CHECK(pqc_kit_sign(key, message, &result) == PQC_KIT_OK);
    CHECK(pqc_kit_verify(public_key, message, pqc_kit_buffer_view(result)) == PQC_KIT_OK);
    pqc_kit_buffer_free(result);
    result = NULL;
    CHECK(pqc_kit_signer_key_id(public_key, &result) == PQC_KIT_OK);
    const uint8_t key_id[32] = {
        0x8c, 0xd1, 0x0c, 0x2c, 0xc5, 0xca, 0x93, 0x36,
        0x52, 0xc2, 0xd4, 0x04, 0x96, 0x88, 0x7e, 0x0f,
        0x5d, 0x58, 0x90, 0x1a, 0x65, 0xb0, 0xcd, 0xba,
        0xf2, 0xf7, 0x36, 0x63, 0x48, 0x8f, 0x12, 0x84
    };
    expect_bytes(result, (pqc_kit_bytes){ key_id, sizeof key_id });
    pqc_kit_buffer_free(result);
    pqc_kit_signer_free(key);
}

int main(void)
{
    CHECK(pqc_kit_abi_version() == PQC_KIT_ABI_VERSION);
    encryption();
    signatures();
    pqc_kit_recipient_free(NULL);
    pqc_kit_signer_free(NULL);
    pqc_kit_buffer_free(NULL);
    return EXIT_SUCCESS;
}
