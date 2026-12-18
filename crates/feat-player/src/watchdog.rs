//! مراقب `sync_file` (MawjFenceGuard في موج): عدّ واصفات
//! `sync_file` المفتوحة من `/proc/self/fd` كل 10 ثوانٍ، مع عدد
//! الواصفات الكلي و`VmRSS`. العتبات من البطاقة حرفياً: العدد
//! ≥1500 والنمو ≥200 في فترة واحدة (≈20/ثانية = تسريب بمعدل
//! إطار). القبول في المرحلة 0: ثبات العدد (عادة في العشرات)
//! طوال 60 دقيقة ونمو RSS أقل من 50MB/ساعة.

use std::fs;

/// عتبة العدد المطلقة من البطاقة.
pub const LEAK_COUNT_THRESHOLD: usize = 1500;
/// عتبة النمو في فترة 10 ثوانٍ من البطاقة.
pub const LEAK_GROWTH_THRESHOLD: usize = 200;
/// فترة المراقبة بالثواني.
pub const WATCHDOG_PERIOD_SECS: u64 = 10;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyncSample {
    pub sync_file_count: usize,
    pub fd_count: usize,
    pub rss_kb: u64,
}

/// أخذ عيّنة الآن. على غير أندرويد/لينكس تعيد أصفاراً.
pub fn sample() -> SyncSample {
    let mut sync_file_count = 0usize;
    let mut fd_count = 0usize;
    if let Ok(entries) = fs::read_dir("/proc/self/fd") {
        for entry in entries.flatten() {
            fd_count += 1;
            if let Ok(target) = fs::read_link(entry.path()) {
                if target.to_string_lossy().contains("sync_file") {
                    sync_file_count += 1;
                }
            }
        }
    }
    SyncSample {
        sync_file_count,
        fd_count,
        rss_kb: read_rss_kb(),
    }
}

fn read_rss_kb() -> u64 {
    let Ok(status) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            // الصيغة: "VmRSS:\t  123456 kB"
            let num: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
            return num.parse().unwrap_or(0);
        }
    }
    0
}

/// كاشف تسريب بعتبات البطاقة. يُطلق مرة واحدة في الجلسة؛
/// `reset_session` يعيد التسليح عند بدء جلسة تشغيل جديدة.
#[derive(Debug, Default)]
pub struct LeakDetector {
    prev_count: Option<usize>,
    fired: bool,
}

impl LeakDetector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_session(&mut self) {
        self.prev_count = None;
        self.fired = false;
    }

    /// يعيد `Some(النمو)` عند بلوغ العتبتين معاً أول مرة.
    pub fn evaluate(&mut self, count: usize) -> Option<usize> {
        let growth = match self.prev_count {
            Some(prev) => count.saturating_sub(prev),
            None => 0,
        };
        self.prev_count = Some(count);
        if !self.fired && count >= LEAK_COUNT_THRESHOLD && growth >= LEAK_GROWTH_THRESHOLD {
            self.fired = true;
            return Some(growth);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_low_count_never_fires() {
        let mut d = LeakDetector::new();
        for _ in 0..360 {
            // 60 دقيقة بعيّنة كل 10 ثوانٍ، عدد في العشرات.
            assert_eq!(d.evaluate(42), None);
        }
    }

    #[test]
    fn high_but_stable_count_does_not_fire() {
        let mut d = LeakDetector::new();
        assert_eq!(d.evaluate(2000), None); // أول عيّنة: لا نمو محسوب
        assert_eq!(d.evaluate(2050), None); // نمو 50 < 200
    }

    #[test]
    fn fast_growth_below_threshold_does_not_fire() {
        let mut d = LeakDetector::new();
        assert_eq!(d.evaluate(100), None);
        assert_eq!(d.evaluate(900), None); // نمو كبير لكن العدد < 1500
    }

    #[test]
    fn leak_fires_once_at_thresholds() {
        let mut d = LeakDetector::new();
        assert_eq!(d.evaluate(1400), None);
        assert_eq!(d.evaluate(1650), Some(250));
        assert_eq!(d.evaluate(2000), None); // مرة واحدة في الجلسة
        d.reset_session();
        assert_eq!(d.evaluate(1800), None);
        assert_eq!(d.evaluate(2050), Some(250));
    }
}
