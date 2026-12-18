---
name: github-actions-triage
description: Use when a mawj-rust CI build fails or behaves oddly: read the real error, fix the cause in the script or config, and keep the workflow thin.
---

# GitHub Actions triage

## Thin workflow rule
- `.github/workflows/android.yml` only checks out, sets up caches, and runs `bash ci/android.sh`.
- Versions (NDK, SDK platform, build-tools, Gradle, cargo-ndk, Rust toolchain, apt packages) live in
  `ci/versions.conf` (not `*.env`, which is gitignored). Fixes go in the script or conf, rarely the workflow.

## Reading a failure
1. Find the first error, not the last line: `gh run view <id> --log-failed`.
2. Annotations: `gh api repos/<owner>/<repo>/check-runs/<job>/annotations`.
3. Classify: toolchain/version, missing system package, Rust compile, Java compile, Gradle/AGP,
   packaging/aapt, signing, upload/release, test.
4. Reproduce the failing step's command in the script with `set -euxo pipefail` for clearer logs.

## Known pitfalls (seen in sibling projects)
- AGP 9.x needs a matching Gradle (AGP 9.5.x → Gradle 9.6.0). AGP 9 has built-in Kotlin support:
  do not apply any Kotlin plugin; this project has no Kotlin.
- cargo-ndk 4 must run inside the crate directory.
- aapt rejects non-resource files (e.g. `.b64`) in `res/drawable`; keep encoded assets outside `res/`.
- Host `cargo test` with Slint needs `libfontconfig1-dev` (put it in APT_PACKAGES).
- Run scripts with `bash script.sh`, not `./script.sh` (exec bit may be lost).
- Secrets are not available to pull requests from forks; signing steps must skip cleanly, not fail.
- Concurrency: newer pushes cancel older runs; batch changes before pushing.

## After the fix
- Push once, watch the run to the end, and only report success with the green run id and the APK link.
