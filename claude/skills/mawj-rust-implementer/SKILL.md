---
name: mawj-rust-implementer
description: Use when implementing, fixing or releasing anything in mawj-rust (Rust + Slint + thin Java, libmpv): definition of done, per-change workflow, Rust/Slint/JNI/mpv recipes, self-review before push, and the release report with owner test steps.
---

# mawj-rust implementer kit

For the AI that writes mawj-rust's code (Muse). Pair with `mawj-rust` (the
architecture/rules pack) and `mawj-rust-design` (look, motion, Arabic
copy). When they disagree, PLAN.md and the owner win.

## Every change, in order

1. **Sync and scope**: pull `main`, read PLAN.md's current phase, the
   acceptance doc, and the files you will touch. State the goal in one line.
2. **Check it is approved**: anything the plan does not settle → ask the
   owner first. Advice from Claude is a proposal; accept or reject with a reason.
3. **Design the change** against `references/definition-of-done.md`.
4. **Implement** using `references/recipes.md`. Complete files only.
5. **Self-review** with `references/self-review.md` (blocking items must pass).
6. **Build**: push to `main` (or a branch + PR); CI runs `ci/android.sh`.
   Never edit `.github/workflows/android.yml`. Fix red builds in `ci/` or code.
7. **Report** with `references/release-report.md`: what changed, APK link,
   CI run, how to test on the tablet, known limits, and "untested on the
   device until confirmed".

## Hard rules

- No WebView, no vo=gpu/copy/TextureView paths, no UI-thread blocking.
- Every feature: a switch in Settings (risky/AI → default off) + loading,
  empty, error, offline states + diagnostics counters if it does I/O.
- Secrets: never committed, never logged, lengths only in diagnostics.
- In-app text: formal Arabic, impersonal voice, no gendered imperatives
  (see `mawj-rust-design`).
- Mawj is the spec: behaviour cards first (skill `mawj-parity`); never translate Kotlin line by line.
- `versionName` + `versionCode` bumped together (Gradle + ci/versions.conf).
- Update THIRD_PARTY.md for any dependency; README/PLAN/acceptance docs
  when behaviour or phase status changes.
