//! التخزين والتشخيص: تحويل سبب إغلاق النظام إلى نص موج العربي.
//! النصوص حرفياً من بطاقة diagnostics (موج عند 28fa0ca).

/// قيم `ApplicationExitInfo.getReason()` في أندرويد.
pub mod exit_reason {
    pub const UNKNOWN: i32 = 0;
    pub const EXIT_SELF: i32 = 1;
    pub const SIGNALED: i32 = 2;
    pub const LOW_MEMORY: i32 = 3;
    pub const CRASH: i32 = 4;
    pub const CRASH_NATIVE: i32 = 5;
    pub const ANR: i32 = 6;
    pub const INITIALIZATION_FAILURE: i32 = 7;
    pub const PERMISSION_CHANGE: i32 = 8;
    pub const EXCESSIVE_RESOURCE_USAGE: i32 = 9;
    pub const USER_REQUESTED: i32 = 10;
    pub const USER_STOPPED: i32 = 11;
    pub const DEPENDENCY_DIED: i32 = 12;
    pub const OTHER: i32 = 13;
}

/// هل يستحق سبب الإغلاق تقريراً في «قارئ الأعطال»؟
/// كما في موج: انهيار أصلي، ANR، نفاد ذاكرة، استهلاك زائد،
/// إشارة نظام، فشل بدء. الإغلاق العادي والتحديث لا يزاحمان تقريراً سابقاً.
pub fn is_reportable(reason: i32) -> bool {
    matches!(
        reason,
        exit_reason::SIGNALED
            | exit_reason::LOW_MEMORY
            | exit_reason::CRASH
            | exit_reason::CRASH_NATIVE
            | exit_reason::ANR
            | exit_reason::INITIALIZATION_FAILURE
            | exit_reason::EXCESSIVE_RESOURCE_USAGE
    )
}

/// وصف سبب الإغلاق بالعربية، حرفياً من نصوص موج.
pub fn describe_exit_reason(reason: i32) -> &'static str {
    match reason {
        exit_reason::CRASH_NATIVE | exit_reason::CRASH => {
            "انهيار في مكوّن أساسي (غالباً محرك الفيديو)"
        }
        exit_reason::ANR => "توقّف التطبيق عن الاستجابة",
        exit_reason::LOW_MEMORY => "أغلقه النظام لنفاد الذاكرة",
        exit_reason::EXCESSIVE_RESOURCE_USAGE => "أغلقه النظام لاستهلاك زائد",
        exit_reason::SIGNALED => "أُوقف بإشارة من النظام",
        exit_reason::INITIALIZATION_FAILURE => "فشل في بدء التشغيل",
        _ => "خطأ",
    }
}

/// بيانات التشخيص التي تكتبها طبقة Java الرقيقة قبل تحميل المكتبة الأصلية
/// في ملف `diagnostics.txt` بصيغة `key=value` لكل سطر.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Diagnostics {
    pub version_name: String,
    pub version_code: String,
    pub sdk_int: String,
    pub abi: String,
    pub device: String,
    pub exit_reason_code: Option<i32>,
    pub exit_description: String,
    pub exit_memory_mb: Option<i64>,
}

impl Diagnostics {
    pub fn parse(text: &str) -> Self {
        let mut d = Diagnostics::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "version_name" => d.version_name = value.to_owned(),
                "version_code" => d.version_code = value.to_owned(),
                "sdk_int" => d.sdk_int = value.to_owned(),
                "abi" => d.abi = value.to_owned(),
                "device" => d.device = value.to_owned(),
                "exit_reason" => d.exit_reason_code = value.parse().ok(),
                "exit_description" => d.exit_description = value.to_owned(),
                "exit_memory_mb" => d.exit_memory_mb = value.parse().ok(),
                _ => {}
            }
        }
        d
    }

    /// سطر «سبب الإغلاق: …» كما يظهر في موج، أو فارغ إن لم يوجد تقرير.
    pub fn exit_summary(&self) -> String {
        match self.exit_reason_code {
            Some(reason) if is_reportable(reason) => {
                let mut s = format!("سبب الإغلاق: {}", describe_exit_reason(reason));
                if let Some(mb) = self.exit_memory_mb {
                    s.push_str(&format!("\nالذاكرة وقت الإغلاق: {mb} MB"));
                }
                s
            }
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reportable_reasons_match_card() {
        assert!(is_reportable(exit_reason::CRASH_NATIVE));
        assert!(is_reportable(exit_reason::ANR));
        assert!(is_reportable(exit_reason::LOW_MEMORY));
        assert!(!is_reportable(exit_reason::EXIT_SELF));
        assert!(!is_reportable(exit_reason::USER_REQUESTED));
    }

    #[test]
    fn arabic_texts_are_verbatim() {
        assert_eq!(
            describe_exit_reason(exit_reason::CRASH_NATIVE),
            "انهيار في مكوّن أساسي (غالباً محرك الفيديو)"
        );
        assert_eq!(describe_exit_reason(exit_reason::ANR), "توقّف التطبيق عن الاستجابة");
    }

    #[test]
    fn parse_and_summarize() {
        let d = Diagnostics::parse(
            "version_name=0.1.7\nversion_code=1007\nexit_reason=5\nexit_memory_mb=812\n",
        );
        assert_eq!(d.version_name, "0.1.7");
        assert!(d.exit_summary().starts_with("سبب الإغلاق: انهيار"));
        assert!(d.exit_summary().contains("الذاكرة وقت الإغلاق: 812 MB"));
    }

    #[test]
    fn normal_exit_has_no_report() {
        let d = Diagnostics::parse("exit_reason=1\n");
        assert_eq!(d.exit_summary(), "");
    }
}
