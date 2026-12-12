#include "login_internal.h"

#include <roapi.h>
#include <userconsentverifierinterop.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Security.Credentials.UI.h>

namespace {
struct Apartment {
    ~Apartment() { RoUninitialize(); }
};

pqc_kit_status request_hello(HWND owner, const wchar_t *prompt)
{
    DWORD process = 0;
    const auto thread = GetWindowThreadProcessId(owner, &process);
    if (!thread || thread == GetCurrentThreadId() || process != GetCurrentProcessId()) {
        return PQC_KIT_CREDENTIAL_UNAVAILABLE;
    }
    if (FAILED(RoInitialize(RO_INIT_MULTITHREADED))) return PQC_KIT_CREDENTIAL_UNAVAILABLE;
    const Apartment apartment;
    using winrt::Windows::Security::Credentials::UI::UserConsentVerifier;
    using winrt::Windows::Security::Credentials::UI::UserConsentVerificationResult;
    using Operation = winrt::Windows::Foundation::IAsyncOperation<UserConsentVerificationResult>;

    try {
        const winrt::hstring message(prompt);
        const auto factory = winrt::get_activation_factory<UserConsentVerifier, IUserConsentVerifierInterop>();
        const auto result = winrt::capture<Operation>(factory,
            &IUserConsentVerifierInterop::RequestVerificationForWindowAsync,
            owner, reinterpret_cast<HSTRING>(winrt::get_abi(message))).get();
        if (result == UserConsentVerificationResult::Canceled) return PQC_KIT_USER_CANCELLED;
        if (result == UserConsentVerificationResult::Verified &&
            GetWindowThreadProcessId(owner, nullptr) == thread) return PQC_KIT_OK;
    } catch (const winrt::hresult_canceled &) {
        return PQC_KIT_USER_CANCELLED;
    } catch (...) {
        return PQC_KIT_CREDENTIAL_UNAVAILABLE;
    }
    return PQC_KIT_CREDENTIAL_UNAVAILABLE;
}
}

pqc_kit_status pqc_kit_windows_respond(HWND owner, const wchar_t *prompt, pqc_kit_bytes challenge,
    pqc_kit_bytes account, pqc_kit_bytes audience, pqc_kit_bytes key_id, pqc_kit_buffer **out)
{
    if (!out) return PQC_KIT_INVALID_ARGUMENT;
    *out = nullptr;
    if (!owner || !prompt || !*prompt) return PQC_KIT_INVALID_ARGUMENT;
    return pqc_windows_respond_after_verification(owner, prompt, challenge, account, audience,
                                                   key_id, request_hello, out);
}
