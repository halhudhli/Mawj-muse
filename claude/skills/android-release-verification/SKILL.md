---
name: android-release-verification
description: Use before giving the owner any mawj-rust APK: verify it builds, is signed, installs, opens, and is published on the fixed latest-build link with tap-by-tap test steps.
---

# Release verification

A build is not delivered until all of these pass.

## The APK
- Built by CI from a pushed commit, never a local-only build.
- arm64-v8a included (the tablet is Snapdragon 8 Gen 3). Native `.so` files present in `lib/arm64-v8a/`.
- Signed with the project's one release key from GitHub secrets. Same key every build,
  so updates install over the previous build. `apksigner verify --print-certs` passes (v2/v3).
- `zipalign -c -P 16 4` passes (16 KB page alignment for native libs).
- versionCode increases every build; versionName matches the release notes.
- applicationId exactly as decided by the owner. Never changed afterwards.

## Smoke check in CI (internal only)
- Emulator boots the APK, the app reaches the first screen, no crash in logcat for 30 s.
- This is evidence for the builder, not a delivery. The owner never receives an emulator result.

## Publishing
- Upload to the release tagged `latest-build` (replace the asset), plus a numbered release.
- The asset is a plain `.apk`, not a zip. Give the owner the direct download link.

## Message to the owner
1. The link.
2. What changed, in plain Arabic.
3. Tap-by-tap steps to test on the tablet (open, where to tap, what should appear).
4. If an older build with a different signature exists: "يُحذف التطبيق القديم أولاً ثم يُثبّت الجديد".
5. The sentence: «لم يُجرَّب على الجهاز».
