# Release report template (paste into ci/release-notes.md and to the owner)

```
mawj-rust <versionName> (<versionCode>) — <phase>

التحميل: https://github.com/<new repo>/releases/download/latest-build/<app>-arm64.apk
بناء CI: <run link> — أخضر

ما الذي تغيّر:
- <change in one line, user-visible wording>
- <...>

كيف يُجرَّب على التابلت:
1. <exact tap path> ← المتوقع: <what appears>
2. <...>
3. الإعدادات ← التشخيص ← مختبر الأداء ← مشاركة التقرير (بعد الجولة).

المفاتيح الجديدة: <switch name> (افتراضيًا: مفعّل/مطفأ)

قيود معروفة: <honest list>

تنبيه: لم يُجرَّب هذا الإصدار على التابلت بعد؛ يُعتمد بعد تجربة المالكة.
```

Rules: steps are tap-by-tap for a tablet-only tester; every expected
result is observable on screen or in Diagnostics; no adb, no PC.
