---
name: android-jni-security
description: Use when writing or reviewing the Rust<->Java boundary in mawj-rust (JNI calls, native library loading, secrets, intents, file and network access) to keep it crash-free and safe.
---

# Android JNI and app security (Rust + Java)

## JNI boundary
- Every `extern "system"` JNI entry point wraps its body in `std::panic::catch_unwind`.
  A Rust panic crossing into the JVM aborts the app. On panic: log, return a safe default.
- Never keep a `JNIEnv` across threads or calls. Keep a `JavaVM` and call
  `attach_current_thread` on each worker thread.
- Keep `GlobalRef`s for Java objects used later; never keep local refs.
- Long work never runs on the JNI caller's thread if that is the UI thread:
  hand it to the bounded Rust worker pool and post the result back.
- Check for and clear pending Java exceptions after every call into Java
  (`env.exception_check()`), otherwise the next JNI call aborts.
- Strings: convert with `JString`/`get_string`; never assume valid modified UTF-8 from Rust.
- Load the native library once (`System.loadLibrary` in a static block of one class).
  `UnsatisfiedLinkError` is caught and shown as a readable error screen, not a crash.

## Secrets
- No keys in source, `env!()`, `option_env!()`, BuildConfig strings or resources committed to git.
- Keys come from GitHub secrets at build time into an ignored file, or are entered by the owner in settings.
- Diagnostics print only key length (`len=40`), never the value or a prefix.
- No user email or personal data in user-agents or request headers.

## Android surface
- Exported components: only the launcher Activity is `exported="true"`. Everything else false.
- Intent extras from outside the app are validated (scheme allow-list for URLs: http, https, magnet only where Mawj allows).
- `usesCleartextTraffic` only if Mawj needs it (IPTV often uses http); match Mawj's network security config exactly.
- TLS: give mpv `tls-ca-file`; Rust HTTP uses rustls with webpki roots or the platform verifier.
- WebViews (if Mawj uses one): JavaScript bridges limited to the exact methods Mawj exposes.

## Review checklist before push
- [ ] Every JNI export has catch_unwind.
- [ ] No `env!`/hard-coded key; grep for `AIza`, `sk-`, `ghp_`, `Bearer ` returns nothing.
- [ ] Manifest exported flags checked.
- [ ] Pending Java exceptions handled.
