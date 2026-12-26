#include <pqc_kit.h>
#include "approval.h"
#include "conformance.h"
#ifdef _WIN32
#include "windows_login.h"
#endif

#include <cstring>
#include <fstream>
#include <iostream>
#include <iterator>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>

using Signer = std::unique_ptr<pqc_kit_signer, decltype(&pqc_kit_signer_free)>;
using Recipient = std::unique_ptr<pqc_kit_recipient, decltype(&pqc_kit_recipient_free)>;
using Buffer = std::unique_ptr<pqc_kit_buffer, decltype(&pqc_kit_buffer_free)>;

static pqc_kit_bytes bytes(std::string_view text)
{
    return { reinterpret_cast<const uint8_t *>(text.data()), text.size() };
}

static void check(pqc_kit_status status)
{
    if (status != PQC_KIT_OK) {
        throw std::runtime_error("PQC Kit returned " + std::to_string(status));
    }
}

static void encrypt_and_decrypt()
{
    pqc_kit_recipient *raw = nullptr;
    check(pqc_kit_recipient_generate(&raw));
    Recipient recipient(raw, pqc_kit_recipient_free);
    pqc_kit_buffer *out = nullptr;
    check(pqc_kit_recipient_public_key(recipient.get(), &out));
    Buffer public_key(out, pqc_kit_buffer_free);
    out = nullptr;
    const auto message = bytes(std::string_view("binary\0data", 11));
    check(pqc_kit_seal(pqc_kit_buffer_view(public_key.get()), message, &out));
    Buffer envelope(out, pqc_kit_buffer_free);
    out = nullptr;
    check(pqc_kit_open(recipient.get(), pqc_kit_buffer_view(envelope.get()), &out));
    Buffer plaintext(out, pqc_kit_buffer_free);
    const auto opened = pqc_kit_buffer_view(plaintext.get());
    if (opened.len != message.len || std::memcmp(opened.data, message.data, message.len) != 0) {
        throw std::runtime_error("Decrypted bytes differ from the original message");
    }
}

static void sign_and_verify()
{
    pqc_kit_signer *raw = nullptr;
    check(pqc_kit_signer_generate(&raw));
    Signer signer(raw, pqc_kit_signer_free);
    pqc_kit_buffer *out = nullptr;
    check(pqc_kit_signer_public_key(signer.get(), &out));
    Buffer public_key(out, pqc_kit_buffer_free);
    out = nullptr;
    const auto message = bytes(std::string_view("binary\0data", 11));
    check(pqc_kit_sign(signer.get(), message, &out));
    Buffer signature(out, pqc_kit_buffer_free);
    check(pqc_kit_verify(pqc_kit_buffer_view(public_key.get()), message, pqc_kit_buffer_view(signature.get())));
}

static void respond(const char *fixture_path, std::string_view account, std::string_view audience,
                    const char *public_path)
{
    const std::string challenge{std::istreambuf_iterator<char>(std::cin), {}};
    pqc_kit_buffer *out = nullptr;
    if (public_path) {
        std::ifstream file(public_path, std::ios::binary);
        const std::string key{std::istreambuf_iterator<char>(file), {}};
        pqc_kit_buffer *raw_id = nullptr;
        check(pqc_kit_signer_key_id(bytes(key), &raw_id));
        Buffer id(raw_id, pqc_kit_buffer_free);
        check(approved_response(fixture_path, bytes(challenge), bytes(account), bytes(audience),
                                pqc_kit_buffer_view(id.get()), &out));
    } else {
        std::ifstream seed_file(fixture_path, std::ios::binary);
        const std::string fixture_seed{std::istreambuf_iterator<char>(seed_file), {}};
        pqc_kit_signer *raw = nullptr;
        check(pqc_kit_signer_from_seed(bytes(fixture_seed), &raw));
        Signer signer(raw, pqc_kit_signer_free);
        check(pqc_kit_respond(signer.get(), bytes(challenge), bytes(account), bytes(audience), &out));
    }
    Buffer response(out, pqc_kit_buffer_free);
    const auto body = pqc_kit_buffer_view(response.get());
    std::cout.write(reinterpret_cast<const char *>(body.data), static_cast<std::streamsize>(body.len));
    if (!std::cout) throw std::runtime_error("Could not write the device proof");
}

int main(int argc, char **argv)
{
    if (argc > 1 && std::strcmp(argv[1], "--conformance") == 0) return profile_conformance(argc, argv);
    try {
        if (pqc_kit_abi_version() != PQC_KIT_ABI_VERSION) throw std::runtime_error("C ABI version mismatch");
#ifdef _WIN32
        if (argc > 1 && std::strncmp(argv[1], "--windows-", 10) == 0) return windows_login(argc, argv);
#endif
        if (argc == 4 || argc == 5) {
            respond(argv[1], argv[2], argv[3], argv[4]);
        } else if (argc == 1) {
            encrypt_and_decrypt();
            sign_and_verify();
        } else {
            return 2;
        }
    } catch (const std::exception &error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}
