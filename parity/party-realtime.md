# بطاقة: المشاهدة الجماعية اللحظية (party-realtime)

المرجع: `halhudhli/mawj@28fa0ca` (v1.0.183)، حقائق قرأها
المنسّق من كود موج. نصوص المشاهدة الجماعية عربية في نسخة
Rust استثناءً معتمداً من طبق الأصل (في موج بالإنجليزية).
الحالة: مبنية محلياً على فرع phase-0، لم تُدفع ولم تُبنَ في
CI بعد، وما تجرّبت على التابلت ولا على خادم حي بعد.

## الخادم وRPC (مؤكد من كود موج)

- Supabase PostgREST RPC على `api.nuvio.tv`، بالمفتاح
  المنشور وجلسة الحساب كما في `auth_ui.rs` (`rpc_result`
  مشتركة الآن).
- الدوال: `watch_party_create` / `join` / `preview` /
  `heartbeat` / `update` / `leave` / `end` /
  `set_host_only` / `remove_member` / `send_message` /
  `list_messages` / `clock` / `enabled`.
- الهوية في كل نداء: `p_device_id`، `p_display_name`،
  `p_avatar_url`، `p_avatar_color`، و`p_profile_index`
  اختياري مع سقوط بدونه عند `PGRST202`.
- `create` يأخذ `p_media` و`p_playback`؛ `join`/`preview`
  يأخذان `p_code`.

## Realtime (مؤكد من كود موج)

- قناة خاصة `watch-party:<partyId>`، وpresence بمفتاح
  `memberId`، وأحداث broadcast: `state`، `state_request`،
  `status`، `control`، `member_joined`، `member_left`،
  `ended`، `media`، `stream`، `chat`.
- `receiveOwn=false` و`ack=false` (broadcast: self/ack
  كلاهما false في إعداد الانضمام).
- التنفيذ: Phoenix فوق
  `wss://api.nuvio.tv/realtime/v1/websocket?apikey=<publishable>&vsn=1.0.0`،
  انضمام `realtime:watch-party:<id>` بإعداد
  private + broadcast(self:false, ack:false) +
  presence(key=memberId) + `access_token`، وheartbeat
  ‏phoenix كل ٢٥ ثانية، وpresence track، على خيط خلفي
  واحد بقنوات (tungstenite بـrustls، بلا tokio)، وإعادة
  اتصال بتراجع أسي حتى ٣٠ ثانية.

## النماذج (مؤكدة)

- `PartyMedia{type, meta_id, meta_type, video_id, season,
  episode, title, episode_title, description, poster,
  background, logo, source}` ومفتاحه
  `metaType.lower|metaId|season|episode`.
- `PartyPlayback{seq, member_id, paused, position_ms, rate,
  at, media_key, waiting}`.
- `PartyInfo{id, code, host_member_id, host_only, media,
  playback, max_members=3}` — الحد ٣ لا ٨ كما في تصميم
  mawj-4 التقريبي؛ حُدّث `MAX_SEATS` في core-party.
- `Snapshot{party, members, member_id, server_time_ms,
  error, ok}`.
- `Chat{id, member_id, name, body, client_id, sent_at}`.
- `Presence{member_id, status: browsing|loading|buffering|
  ready|behind, media_key, behind_ms}`.
- أخطاء: `party_not_found` / `party_full` / `removed` /
  `not_member` / `party_ended` / `rate_limited` /
  `unavailable`، وتُعرض بنصوص عربية.

## المزامنة (عتبات مؤكدة)

- nudge (تعديل سرعة ٥٪) يبدأ فوق انحراف ٢٥٠ms ويقف تحت
  ٨٠ms (هيستيريسيس)، وقفز (seek) فوق ١٥٠٠ms، وتسامح
  موضع عند الإيقاف ٥٠٠ms. التنفيذ `core_party::wire::correction`
  مع اختبارات.
- ساعة الخادم: مرساة لحظة خادم + ساعة رتيبة محلية، تُحدَّث
  بأفضل RTT من `watch_party_clock` ولقطات RPC
  (`core_party::wire::ServerClock`).
- بث `control` عند إيقاف/استئناف/تقديم/سرعة من المشغّل
  (مع احترام قصر التحكم على المضيف: ضيف موقوف التحكم
  يوقف لنفسه محلياً فقط)، وبث `state` كل ٥ ثوانٍ أثناء
  التشغيل، ورد على `state_request`، و`watch_party_update`
  عند التحكم ومع heartbeat (كل ١٥ ثانية).
- التصحيح الوارد يُطبَّق على المشغّل عبر
  `jni_player::seek_to/set_paused/set_speed` (mpv وExoPlayer
  معاً؛ قفز ExoPlayer بدلتا من آخر موضع معروف لعدم وجود
  واجهة قفز مطلق في ExoBridge).

## ما لم يُتحقق بعد (يُعلَّم بصدق)

- أسماء وسائط RPC غير المؤكدة (heartbeat/update/leave/end/
  set_host_only/remove_member/send_message/list_messages/
  clock/enabled) مفترضة بصيغة `p_party_id` + الهوية
  (+ `p_host_only`/`p_member_id`/`p_body`/`p_client_id`/
  `p_playback`)؛ التحليل متسامح مع بدائل حقول اللقطة
  والأعضاء والمحادثة وحمولات broadcast، لكن توقيعاً مختلفاً
  على الخادم سيظهر خطأً عربياً مع رمز الخادم للتشخيص.
- اسم العرض الافتراضي «مشاهد موج» محفوظ محلياً مع معرّف
  جهاز مولّد؛ اسم ملف الحساب الشخصي غير مربوط بعد،
  و`p_avatar_url` يُرسل null.
- حدث `stream` يُعلن في الواجهة فقط؛ تشغيل مصدر المضيف
  تلقائياً عند الضيف غير مربوط (يحتاج حسم اختيار المصدر)،
  ولا تصحيح مزامنة إن كان العمل المحلي مختلفاً عن عمل
  الغرفة.
- إنشاء غرفة بلا عمل قيد التشغيل يرسل `p_media: null` و
  `p_playback: null` (ردهة) — قبول الخادم غير متحقق.
- `watch_party_enabled` بصيغة `{}` ثم بالهوية؛ فشل النداء
  لا يمنع الإنشاء/الانضمام، و`false` الصريحة تمنع.
- لم يُبنَ في CI ولم يُجرَّب على التابلت ولا ضد خادم حي:
  لا ادعاء مطابقة نهائية حتى ينجح تشغيل أخضر وتجربة
  جهازين/حسابين على التابلت.
