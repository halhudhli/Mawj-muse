//! الأنواع والثوابت المشتركة بين crates موج.

/// معرّف تطبيق نسخة Rust، اعتمدته المالكة في 2026-12-18.
/// يختلف عن معرّفي موج الحاليين فيثبّت بجانبهما.
pub const APPLICATION_ID: &str = "com.luxo.stream.rust";

/// الاسم الظاهر حرفياً كما في موج.
pub const APP_NAME: &str = "موج";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_matches_owner_decision() {
        assert_eq!(APPLICATION_ID, "com.luxo.stream.rust");
        assert_eq!(APP_NAME, "موج");
    }
}
