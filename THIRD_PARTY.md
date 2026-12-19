# مكوّنات ومراجع خارجية

- **موج (Mawj)** — `halhudhli/mawj` عند v1.0.183 (التزام `28fa0ca`):
  المرجع والمواصفات لهذه النسخة طبق الأصل. GPL-3.0.
- **Nuvio Enhanced** — الأصل الذي بُني عليه موج. GPL-3.0.
- **Slint** 1.19 — واجهة المستخدم، مستخدمة تحت GPL-3.0.
- **android-activity** (عبر Slint) — ربط NativeActivity. MIT/Apache-2.0.
- **Android Gradle Plugin** 9.2.0 و**Gradle** 9.4.1 — أدوات بناء فقط.
- **cargo-ndk** 4 — بناء مكتبة Rust لأندرويد. أداة بناء فقط.
- **image** 0.25 (features: jpeg/png/webp فقط) — فك ترميز صور
  البوسترات والخلفيات واللوجو في crates/app. MIT/Apache-2.0.

- **tungstenite** 0.24 (features: handshake و
  rustls-tls-webpki-roots فقط) — عميل WebSocket حاجب لقناة
  Realtime في المشاهدة الجماعية، بلا tokio. MIT/Apache-2.0.
- **ureq** 2 (tls/gzip) — HTTP في core-net. MIT/Apache-2.0.

- **Gentleface** — https://gentleface.com/ : أيقونات الواجهة
  المتحركة في `crates/app/ui/motion/` (line-round). MIT،
  نص الترخيص الكامل في `licenses/gentleface-MIT.txt`.
  لا تُستعمل أيقونات `brand-*`.

كل تبعية جديدة تُضاف هنا بترخيصها وسببها قبل دمجها.
