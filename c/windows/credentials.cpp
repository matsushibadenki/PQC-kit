#include "login_internal.h"

#include <dpapi.h>
#include <cstring>
#include <memory>

namespace {
constexpr wchar_t storage[] = L"Software\\PQC Kit\\Login\\v1";
constexpr size_t key_id_size = 32;
using KeyName = wchar_t[2 * key_id_size + 1];
using Buffer = std::unique_ptr<pqc_kit_buffer, decltype(&pqc_kit_buffer_free)>;
using Signer = std::unique_ptr<pqc_kit_signer, decltype(&pqc_kit_signer_free)>;

bool key_name(pqc_kit_bytes id, KeyName &name)
{
    if (!id.data || id.len != key_id_size) return false;
    constexpr wchar_t hex[] = L"0123456789abcdef";
    for (size_t i = 0; i < id.len; ++i) {
        name[2 * i] = hex[id.data[i] >> 4];
        name[2 * i + 1] = hex[id.data[i] & 15];
    }
    name[2 * id.len] = L'\0';
    return true;
}

DATA_BLOB blob_view(pqc_kit_bytes bytes)
{
    return {static_cast<DWORD>(bytes.len), const_cast<BYTE *>(bytes.data)};
}

struct DpapiOutput {
    DATA_BLOB bytes{};
    ~DpapiOutput()
    {
        if (!bytes.pbData) return;
        SecureZeroMemory(bytes.pbData, bytes.cbData);
        LocalFree(bytes.pbData);
    }
};

pqc_kit_status save_seed(const wchar_t *name, pqc_kit_bytes id, pqc_kit_bytes seed)
{
    auto input = blob_view(seed);
    auto entropy = blob_view(id);
    DpapiOutput encrypted;
    if (!CryptProtectData(&input, L"PQC Kit login v1", &entropy, nullptr, nullptr,
                          CRYPTPROTECT_UI_FORBIDDEN, &encrypted.bytes)) {
        return PQC_KIT_CREDENTIAL_UNAVAILABLE;
    }
    HKEY key = nullptr;
    if (RegCreateKeyExW(HKEY_CURRENT_USER, storage, 0, nullptr, REG_OPTION_NON_VOLATILE,
                        KEY_SET_VALUE, nullptr, &key, nullptr) != ERROR_SUCCESS) {
        return PQC_KIT_CREDENTIAL_UNAVAILABLE;
    }
    const auto result = RegSetValueExW(key, name, 0, REG_BINARY,
                                      encrypted.bytes.pbData, encrypted.bytes.cbData);
    RegCloseKey(key);
    return result == ERROR_SUCCESS ? PQC_KIT_OK : PQC_KIT_CREDENTIAL_UNAVAILABLE;
}

struct Login {
    HWND owner;
    const wchar_t *prompt;
    pqc_kit_bytes id;
    pqc_windows_verify_user verify_user;
    KeyName name;
};

extern "C" pqc_kit_status unlock_for_login(void *context, uint8_t *seed)
{
    const auto &login = *static_cast<const Login *>(context);
    const auto approval = login.verify_user(login.owner, login.prompt);
    if (approval != PQC_KIT_OK) return approval;

    // The registry contains only DPAPI ciphertext. Bound reads even if a
    // corrupted entry was written under the enrolled key ID.
    BYTE encrypted[4096];
    DWORD length = sizeof encrypted;
    if (RegGetValueW(HKEY_CURRENT_USER, storage, login.name, RRF_RT_REG_BINARY,
                     nullptr, encrypted, &length) != ERROR_SUCCESS) {
        return PQC_KIT_CREDENTIAL_UNAVAILABLE;
    }
    DATA_BLOB input{length, encrypted};
    auto entropy = blob_view(login.id);
    DpapiOutput plaintext;
    if (!CryptUnprotectData(&input, nullptr, &entropy, nullptr, nullptr,
                            CRYPTPROTECT_UI_FORBIDDEN, &plaintext.bytes) ||
        plaintext.bytes.cbData != PQC_KIT_SIGNER_SEED_SIZE) {
        return PQC_KIT_CREDENTIAL_UNAVAILABLE;
    }
    std::memcpy(seed, plaintext.bytes.pbData, PQC_KIT_SIGNER_SEED_SIZE);
    return PQC_KIT_OK;
}
}

pqc_kit_status pqc_kit_windows_create_login_key(pqc_kit_buffer **public_key)
{
    if (!public_key) return PQC_KIT_INVALID_ARGUMENT;
    *public_key = nullptr;
    pqc_kit_signer *raw_signer = nullptr;
    auto status = pqc_kit_signer_generate(&raw_signer);
    if (status != PQC_KIT_OK) return status;
    Signer signer(raw_signer, pqc_kit_signer_free);

    pqc_kit_buffer *raw = nullptr;
    status = pqc_kit_signer_public_key(signer.get(), &raw);
    if (status != PQC_KIT_OK) return status;
    Buffer pub(raw, pqc_kit_buffer_free);
    raw = nullptr;
    status = pqc_kit_signer_key_id(pqc_kit_buffer_view(pub.get()), &raw);
    if (status != PQC_KIT_OK) return status;
    Buffer id(raw, pqc_kit_buffer_free);
    const auto key_id = pqc_kit_buffer_view(id.get());
    KeyName name{};
    if (!key_name(key_id, name)) return PQC_KIT_INTERNAL_ERROR;
    raw = nullptr;
    status = pqc_kit_signer_export_seed(signer.get(), &raw);
    if (status != PQC_KIT_OK) return status;
    Buffer seed(raw, pqc_kit_buffer_free);
    status = save_seed(name, key_id, pqc_kit_buffer_view(seed.get()));
    if (status == PQC_KIT_OK) *public_key = pub.release();
    return status;
}

pqc_kit_status pqc_kit_windows_remove_login_key(pqc_kit_bytes id)
{
    KeyName name{};
    if (!key_name(id, name)) return PQC_KIT_INVALID_ARGUMENT;
    const auto result = RegDeleteKeyValueW(HKEY_CURRENT_USER, storage, name);
    return result == ERROR_SUCCESS || result == ERROR_FILE_NOT_FOUND
        ? PQC_KIT_OK : PQC_KIT_CREDENTIAL_UNAVAILABLE;
}

pqc_kit_status pqc_windows_respond_after_verification(HWND owner, const wchar_t *prompt,
    pqc_kit_bytes challenge, pqc_kit_bytes account, pqc_kit_bytes audience,
    pqc_kit_bytes id, pqc_windows_verify_user verify_user, pqc_kit_buffer **out)
{
    if (!out) return PQC_KIT_INVALID_ARGUMENT;
    *out = nullptr;
    uint8_t key_id[key_id_size];
    if (!id.data || id.len != sizeof key_id) return PQC_KIT_INVALID_ARGUMENT;
    std::memcpy(key_id, id.data, sizeof key_id);
    Login login{owner, prompt, {key_id, sizeof key_id}, verify_user, {}};
    key_name(login.id, login.name);
    return pqc_kit_respond_with_approval(challenge, account, audience, login.id,
                                        unlock_for_login, &login, out);
}
