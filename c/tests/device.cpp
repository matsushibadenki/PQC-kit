#include <pqc_kit.h>

#include <fstream>
#include <iostream>
#include <iterator>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>

using Signer = std::unique_ptr<pqc_kit_signer, decltype(&pqc_kit_signer_free)>;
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

static void respond(const char *fixture_path, std::string_view account, std::string_view audience)
{
    std::ifstream seed_file(fixture_path, std::ios::binary);
    const std::string fixture_seed{std::istreambuf_iterator<char>(seed_file), {}};
    pqc_kit_signer *raw = nullptr;
    check(pqc_kit_signer_from_seed(bytes(fixture_seed), &raw));
    Signer signer(raw, pqc_kit_signer_free);
    const std::string challenge{std::istreambuf_iterator<char>(std::cin), {}};
    pqc_kit_buffer *out = nullptr;
    check(pqc_kit_respond(signer.get(), bytes(challenge), bytes(account), bytes(audience), &out));
    Buffer response(out, pqc_kit_buffer_free);
    const auto body = pqc_kit_buffer_view(response.get());
    std::cout.write(reinterpret_cast<const char *>(body.data), static_cast<std::streamsize>(body.len));
    if (!std::cout) throw std::runtime_error("Could not write the device proof");
}

int main(int argc, char **argv)
{
    try {
        if (pqc_kit_abi_version() != PQC_KIT_ABI_VERSION) throw std::runtime_error("C ABI version mismatch");
        if (argc == 1) sign_and_verify();
        else if (argc == 4) respond(argv[1], argv[2], argv[3]);
        else return 2;
    } catch (const std::exception &error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}
