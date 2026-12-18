# Recipes (Slint 1.19 pinned — check the pinned docs before new APIs)

## Worker result → UI (batched)
```rust
let weak = ui.as_weak();
std::thread::spawn(move || {
    let rows = compute_rows();               // network/disk/decode here
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            apply_rows(&ui, rows);            // cheap model updates only
        }
    });
});
```
Batch many small results (posters) through a queue drained by a UI
`slint::Timer` (e.g. every 50 ms, budget N items, skip while flinging).

## Persistent model, update in place
```rust
let model: Rc<VecModel<PosterItem>> = Rc::new(VecModel::default());
ui.set_row_items(ModelRc::from(model.clone()));
// later, one card changed:
if let Some(mut item) = model.row_data(i) { item.poster = img; model.set_row_data(i, item); }
```
Never replace the whole model for a single change (resets scroll, recreates items).

## Pixel buffer once, image without copy
```rust
let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
buf.make_mut_bytes().copy_from_slice(&rgba);   // on the worker
// store `buf` (Send, cheap clone); on the UI thread:
let image = slint::Image::from_rgba8(buf.clone());
```

## Bounded pool with priority
- One `Mutex<BinaryHeap<Job>>` + `Condvar`, N workers created once.
- `Job { priority: (visible as u8, row_distance, index), generation, url, key }`.
- Re-prioritise: UI sends the visible row range when scrolling stops;
  the scheduler bumps matching jobs. Workers drop jobs with old generations.

## Streaming fan-out (addons)
```rust
let (tx, rx) = std::sync::mpsc::channel();
for addon in supporting { let tx = tx.clone(); pool.submit(move || { let _ = tx.send(fetch(addon)); }); }
drop(tx);
for result in rx { publish(result); }   // each as it lands
```

## Per-request timeout (ureq 3)
```rust
agent.get(url)
    .config().timeout_global(Some(Duration::from_secs(10))).build()
    .call()
```

## Atomic file write + versioned cache
```rust
#[derive(Serialize, Deserialize)] struct HomeCache { v: u32, saved_at: i64, rows: Vec<Row> }
let tmp = path.with_extension("tmp");
std::fs::write(&tmp, serde_json::to_vec(&cache)?)?;
std::fs::rename(&tmp, &path)?;
// read: if cache.v != HOME_CACHE_V { discard }
```

## Rust → Java call (bridge)
- Export one small function per action in `bridge.rs`; attach the thread
  once (`JavaVM::attach_current_thread_permanently`), call a static method
  on `Bridge`, pass strings/numbers only, never from the render callback.

## mpv headers with commas
```java
mpv.setPropertyString("http-header-fields", "");
for (Map.Entry<String, String> h : headers.entrySet()) {
    String k = h.getKey();
    if (k.equalsIgnoreCase("User-Agent") || k.equalsIgnoreCase("Range")) continue;
    mpv.command(new String[]{"change-list", "http-header-fields", "append", k + ": " + h.getValue()});
}
```

## Startup exit reason (no adb)
```java
ActivityManager am = getSystemService(ActivityManager.class);
List<ApplicationExitInfo> list = am.getHistoricalProcessExitReasons(getPackageName(), 0, 1);
ApplicationExitInfo last = list.isEmpty() ? null : list.get(0);
// REASON_CRASH_NATIVE / REASON_ANR → read last.getTraceInputStream() (may be null)
```
Show it in a plain Java screen before loading the native library.

## Settings switch (pattern)
- Rust: field in the prefs struct with serde default; read via an accessor.
- Slint: row in Settings with title + description from `Strings`.
- Code path checks the switch at the decision point, not deep in loops.
