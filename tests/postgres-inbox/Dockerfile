FROM rust:1.100.0-bookworm AS workspace
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY login/Cargo.toml login/
COPY login/src/ login/src/
COPY rust/Cargo.toml rust/
COPY rust/src/ rust/src/
COPY rust/tests/postgres_inbox.rs rust/tests/
COPY android/native/ android/native/
COPY c/Cargo.toml c/
COPY c/src/lib.rs c/src/
COPY nodejs/Cargo.toml nodejs/
COPY nodejs/src/lib.rs nodejs/src/
COPY tauri2/Cargo.toml tauri2/build.rs tauri2/
COPY tauri2/src/lib.rs tauri2/src/
COPY tests/tauri-webview/Cargo.toml tests/tauri-webview/main.rs tests/tauri-webview/
FROM workspace AS login-build
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo build --locked -p pqc-login

FROM debian:bookworm-slim AS login-host
COPY --from=login-build /src/target/debug/pqc-login /usr/local/bin/pqc-login
ENTRYPOINT ["pqc-login"]

FROM workspace AS build
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo test --locked -p pqc-kit --features postgres-inbox,postgres-device-auth --test postgres_inbox --no-run
RUN find target -type f -name 'postgres_inbox-*' -executable -exec cp '{}' /receiver \; \
    && test -x /receiver

FROM debian:bookworm-slim
COPY --from=build /receiver /usr/local/bin/receiver
CMD ["sleep", "infinity"]
