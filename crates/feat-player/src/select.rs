//! قاعدة اختيار المحرّك كما في موج (parity/verify-mawj.md §5):
//! إعداد `androidPlaybackEngine` = Auto (افتراضي) / ExoPlayer /
//! libmpv. Auto يبدأ libmpv فقط إن فُعّلت تحسينات صورة تتطلبه
//! (تنعيم حركة، upscale>0، deband — كلها مطفأة افتراضياً) وإلا
//! ExoPlayer، وفشل ExoPlayer في Auto يحوّل إلى libmpv لنفس
//! المصدر. الاختيار الصريح لا يتحوّل أبداً.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EngineSetting {
    #[default]
    Auto,
    ExoPlayer,
    LibMpv,
}

impl EngineSetting {
    /// يُحفظ بالاسم كما في موج.
    pub fn from_name(name: &str) -> Self {
        match name {
            "ExoPlayer" => Self::ExoPlayer,
            "libmpv" => Self::LibMpv,
            _ => Self::Auto,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::ExoPlayer => "ExoPlayer",
            Self::LibMpv => "libmpv",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    ExoPlayer,
    LibMpv,
}

/// تحسينات الصورة التي تتطلب libmpv في Auto.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImageEnhancements {
    pub smooth_motion: bool,
    pub upscale: u32,
    pub deband: bool,
}

impl ImageEnhancements {
    pub fn requires_mpv(self) -> bool {
        self.smooth_motion || self.upscale > 0 || self.deband
    }
}

/// المحرّك الذي يبدأ به التشغيل.
pub fn start_engine(setting: EngineSetting, enh: ImageEnhancements) -> Engine {
    match setting {
        EngineSetting::ExoPlayer => Engine::ExoPlayer,
        EngineSetting::LibMpv => Engine::LibMpv,
        EngineSetting::Auto if enh.requires_mpv() => Engine::LibMpv,
        EngineSetting::Auto => Engine::ExoPlayer,
    }
}

/// عند فشل المحرّك الحالي: التحويل فقط في Auto ومن ExoPlayer
/// إلى libmpv. أي حالة أخرى لا تحويل (الخطأ يظهر للمستخدم).
pub fn fallback_engine(setting: EngineSetting, failed: Engine) -> Option<Engine> {
    match (setting, failed) {
        (EngineSetting::Auto, Engine::ExoPlayer) => Some(Engine::LibMpv),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_defaults_to_exoplayer() {
        assert_eq!(
            start_engine(EngineSetting::Auto, ImageEnhancements::default()),
            Engine::ExoPlayer
        );
    }

    #[test]
    fn auto_with_enhancements_starts_mpv() {
        for enh in [
            ImageEnhancements { smooth_motion: true, ..Default::default() },
            ImageEnhancements { upscale: 1, ..Default::default() },
            ImageEnhancements { deband: true, ..Default::default() },
        ] {
            assert_eq!(start_engine(EngineSetting::Auto, enh), Engine::LibMpv);
        }
    }

    #[test]
    fn explicit_choice_ignores_enhancements() {
        let enh = ImageEnhancements { smooth_motion: true, upscale: 2, deband: true };
        assert_eq!(start_engine(EngineSetting::ExoPlayer, enh), Engine::ExoPlayer);
        assert_eq!(
            start_engine(EngineSetting::LibMpv, ImageEnhancements::default()),
            Engine::LibMpv
        );
    }

    #[test]
    fn fallback_only_auto_from_exo() {
        assert_eq!(
            fallback_engine(EngineSetting::Auto, Engine::ExoPlayer),
            Some(Engine::LibMpv)
        );
        assert_eq!(fallback_engine(EngineSetting::Auto, Engine::LibMpv), None);
        assert_eq!(fallback_engine(EngineSetting::ExoPlayer, Engine::ExoPlayer), None);
        assert_eq!(fallback_engine(EngineSetting::LibMpv, Engine::LibMpv), None);
    }

    #[test]
    fn setting_names_round_trip() {
        for s in [EngineSetting::Auto, EngineSetting::ExoPlayer, EngineSetting::LibMpv] {
            assert_eq!(EngineSetting::from_name(s.name()), s);
        }
        assert_eq!(EngineSetting::from_name(""), EngineSetting::Auto);
    }
}
