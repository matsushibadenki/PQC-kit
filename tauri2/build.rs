fn main() {
    tauri_plugin::Builder::new(&["public_keys", "seal", "open", "sign", "verify", "release"])
        .build();
}
