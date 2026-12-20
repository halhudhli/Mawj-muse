//! قياسات أداء مدمجة تُكتب في `perf.txt` داخل مجلد البيانات.
//!
//! لا adb عند abonoura، فالتطبيق يقيس نفسه: زمن أول إطار وأول
//! صف وأول صورة وأول بطاقة متابعة مصوّرة من بدء العملية، وعدد
//! إعادة بناء النماذج ومددها. الكتابة على خيط كاتب واحد بقناة
//! حتى لا يلمس خيط الواجهة القرص عند كل قياس، ولا أسرار ولا
//! روابط في أي سطر.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// لحظة بدء العملية تقريباً: أول استدعاء من مدخل التطبيق.
static START: OnceLock<Instant> = OnceLock::new();
/// قناة خيط الكاتب؛ تُنشأ عند أول تهيئة بمجلد البيانات.
static WRITER: OnceLock<std::sync::mpsc::Sender<String>> = OnceLock::new();
/// أحداث «أول مرة» المسجلة هذه الجلسة.
static FIRSTS: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
/// عدّادات إعادة البناء: التسمية -> (العدد، مجموع ms، أقصى ms).
static REBUILDS: Mutex<Option<HashMap<&'static str, (u64, u64, u64)>>> =
    Mutex::new(None);

/// تثبيت لحظة البدء؛ تُستدعى أول شيء في مدخل التطبيق.
pub fn mark_process_start() {
    let _ = START.set(Instant::now());
}

fn elapsed_ms() -> u128 {
    START.get().map(|t| t.elapsed().as_millis()).unwrap_or(0)
}

/// تهيئة كاتب perf.txt؛ استدعاءات لاحقة لا تفعل شيئاً.
pub fn init(dir: PathBuf) {
    mark_process_start();
    let _ = WRITER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            use std::io::Write;
            let path = dir.join("perf.txt");
            for line in rx {
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                {
                    let _ = file.write_all(line.as_bytes());
                }
            }
        });
        tx
    });
}

/// سطر قياس/تشخيص واحد بلا أسرار؛ قبل التهيئة يُطبع فقط.
pub fn note(line: &str) {
    let text = format!("{line}\n");
    eprint!("[perf] {text}");
    if let Some(tx) = WRITER.get() {
        let _ = tx.send(text);
    }
}

/// سطر بزمن منقضٍ من بدء العملية وملخص شبكة core-net.
pub fn timed(label: &str) {
    note(&format!(
        "{label}: {}ms من بدء العملية | {}",
        elapsed_ms(),
        core_net::perf_snapshot()
    ));
}

/// تسجيل حدث أول مرة واحدة في الجلسة (أول إطار/صف/صورة...).
pub fn first(label: &'static str) {
    let is_first = {
        let mut guard = FIRSTS.lock().unwrap();
        guard.get_or_insert_with(HashSet::new).insert(label)
    };
    if is_first {
        timed(label);
    }
}

/// عدّ إعادة بناء نموذج ومدتها؛ ملخص دوري كل 25 إعادة لنفس
/// التسمية حتى لا يمتلئ perf.txt بسطر لكل دفعة صور.
pub fn rebuild(label: &'static str, started: Instant) {
    let ms = started.elapsed().as_millis() as u64;
    let summary = {
        let mut guard = REBUILDS.lock().unwrap();
        let map = guard.get_or_insert_with(HashMap::new);
        let entry = map.entry(label).or_insert((0, 0, 0));
        entry.0 += 1;
        entry.1 += ms;
        entry.2 = entry.2.max(ms);
        if entry.0 % 25 == 0 {
            Some(format!(
                "إعادة بناء {label}: {} مرة، مجموع {}ms، أقصاها {}ms",
                entry.0, entry.1, entry.2
            ))
        } else {
            None
        }
    };
    if let Some(line) = summary {
        note(&line);
    }
}

/// ملخص كل عدّادات إعادة البناء؛ يُكتب عند أول بطاقة متابعة
/// مصوّرة وعند اكتمال جولة الرئيسية حتى تُقرأ الأرقام بلا
/// انتظار 25 إعادة.
pub fn rebuild_summary() {
    let lines: Vec<String> = {
        let guard = REBUILDS.lock().unwrap();
        match guard.as_ref() {
            Some(map) => map
                .iter()
                .map(|(label, (count, total, max))| {
                    format!(
                        "إعادة بناء {label}: {count} مرة، مجموع {total}ms، أقصاها {max}ms"
                    )
                })
                .collect(),
            None => Vec::new(),
        }
    };
    for line in lines {
        note(&line);
    }
}
