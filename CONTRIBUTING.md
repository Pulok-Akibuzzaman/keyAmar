# Contributing to BanglaKey (`keyMy`)

Thank you for helping build a free, open-source, privacy-first Bangla keyboard suite across Windows, Linux, Android, and the Web.

## Non-Negotiable Privacy Rules

Every pull request **must** uphold [PRIVACY.md](PRIVACY.md):

1. **Zero network dependencies in runtime code:** Do not add HTTP clients, TLS stacks, telemetry, analytics, crash reporting, or auto-update pings.
2. **All PRs must pass the privacy audit:**
   - `cargo deny check` (enforced by `.github/workflows/ci-core-and-privacy.yml`)
   - No `std::net` or network FFI symbols in `banglakey-core` or platform crates
   - No `android.permission.INTERNET` in `android/app/src/main/AndroidManifest.xml` (verified via `aapt dump permissions`)
   - Web widget remains 100% functional under strict same-origin CSP (`connect-src 'self'`, or `connect-src 'none'` with inlined WASM) with zero calls while typing
3. **All assets stay local:** Layouts and dictionary updates must be bundled in `layouts/` and `dictionary/`.

## Development Workflow

```bash
# 1. Run core tests
cargo test -p banglakey-core

# 2. Verify formatting and lints
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# 3. Verify privacy dependency firewall
cargo deny check
```

## Licensing

By submitting a pull request, you agree to dual-license your contribution under **MIT OR Apache-2.0**.
