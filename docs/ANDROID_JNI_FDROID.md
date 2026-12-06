# Android JNI & F-Droid Reproducibility Guide

## Native Compilation (`cargo-ndk`)

Compile `banglakey-android` into `android/app/src/main/jniLibs/<ABI>/libbanglakey_android.so` for all four ABIs:

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
cargo install cargo-ndk
cargo ndk \
  -t arm64-v8a \
  -t armeabi-v7a \
  -t x86_64 \
  -t x86 \
  -o android/app/src/main/jniLibs \
  build --release -p banglakey-android
```

## JNI Safety (`jni` 0.22)

- Uses `EnvUnowned::with_env(...).resolve::<ThrowRuntimeExAndDefault>()` so Rust errors/panics safely convert into Java exceptions rather than aborting the IME process.
- Shared state lives inside `OnceLock<Mutex<BanglaKeySession>>`.

## Privacy & F-Droid Requirements

- `android/app/src/main/AndroidManifest.xml` intentionally declares **NO** `android.permission.INTERNET` or `ACCESS_NETWORK_STATE`.
- `android/app/build.gradle.kts` disables `dependenciesInfo` blocks for deterministic F-Droid reproducible builds and uses only AndroidX (`core-ktx`, `appcompat`) — zero Google Play Services, zero Firebase, zero Crashlytics.
- Verify the final APK in CI or locally:

```bash
aapt dump permissions android/app/build/outputs/apk/release/app-release-unsigned.apk
```
