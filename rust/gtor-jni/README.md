# gtor-jni

JNI bridge that exposes pure [`gtor-core`](../gtor-core) functions to the Android app.

- The Kotlin side (`app/src/main/java/org/torproject/vpn/security/NativeBridge.kt`) loads
  `libgtor_jni.so` once. If loading fails - or a call fails - it returns null and the caller uses
  the Kotlin implementation. The app never depends on this library being present or correct.
- Every entry point validates inputs, catches panics, and returns null instead of unwinding
  across the FFI boundary.
- The JVM class name of the declarations is pinned with `@file:JvmName("GtorNative")` because the
  native symbol embeds it.

## Building

Host (for local JVM tests):

```sh
cargo build
```

Android (inside the pinned builder container, staged by `scripts/reproducible_build.sh`):

```sh
cargo ndk -t arm64-v8a -o app/src/main/jniLibs build --release --manifest-path rust/gtor-jni/Cargo.toml
```

The library is opt-in at runtime: `NativeBridge.isAvailable()` reports whether it loaded.
