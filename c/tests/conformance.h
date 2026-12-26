/* Common public C ABI calls compiled separately by the C and C++ consumers. */
static int conformance_input(const char *path, uint8_t *storage, size_t capacity, pqc_kit_bytes *out)
{
    FILE *file = fopen(path, "rb");
    if (!file) return 0;
    size_t len = fread(storage, 1, capacity, file);
    int complete = fgetc(file) == EOF && !ferror(file);
    if (fclose(file) != 0 || !complete) return 0;
    out->data = storage;
    out->len = len;
    return 1;
}

static int profile_conformance(int argc, char **argv)
{
    uint8_t first[4096], second[4096], third[4096];
    pqc_kit_bytes key, input, expected;
    if (argc != 7 || !conformance_input(argv[3], first, sizeof first, &key) ||
        !conformance_input(argv[4], second, sizeof second, &input) ||
        !conformance_input(argv[5], third, sizeof third, &expected)) return 2;
    const int reject = strcmp(argv[6], "reject") == 0;

    if (strcmp(argv[2], "verify") == 0) {
        if (!reject && strcmp(argv[6], "valid") != 0) return 2;
        return pqc_kit_verify(key, input, expected) == (reject ? PQC_KIT_REJECTED : PQC_KIT_OK) ? 0 : 1;
    }
    if (strcmp(argv[2], "open") != 0 || (!reject && strcmp(argv[6], "plaintext") != 0)) return 2;
    pqc_kit_recipient *recipient = NULL;
    if (pqc_kit_recipient_from_seed(key, &recipient) != PQC_KIT_OK) return 1;
    pqc_kit_buffer *output = NULL;
    pqc_kit_status status = pqc_kit_open(recipient, input, &output);
    pqc_kit_recipient_free(recipient);
    pqc_kit_bytes plaintext = pqc_kit_buffer_view(output);
    int passed = reject ? status == PQC_KIT_INVALID_ENVELOPE && output == NULL
        : status == PQC_KIT_OK && output != NULL && plaintext.len == expected.len &&
          (plaintext.len == 0 || memcmp(plaintext.data, expected.data, plaintext.len) == 0);
    pqc_kit_buffer_free(output);
    return passed ? 0 : 1;
}
