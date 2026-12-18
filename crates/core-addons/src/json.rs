//! محلّل JSON صغير بلا تبعيات، يكفي ردود إضافات Stremio.
//!
//! repo الحالي صفر تبعيات في كريتات core، فبدل إدخال serde_json
//! لهذه الطبقة وحدها كُتب هذا المحلّل المتسامح: يتجاهل الحقول
//! الزائدة، ويقبل الأرقام مكتوبة كنصوص عند القراءة (بعض الإضافات
//! ترسل `imdbRating` نصاً)، ويرفض البنية المشوهة بخطأ واضح الموضع
//! بدل الانهيار. حد عمق التداخل يحمي من ردود خبيثة/مشوهة.

/// قيمة JSON محلّلة. الكائن يحتفظ بترتيب الحقول كما ورد.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    /// موضع البايت الذي وقف عنده التحليل.
    pub position: usize,
    pub message: &'static str,
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (عند البايت {})", self.message, self.position)
    }
}

impl std::error::Error for JsonError {}

const MAX_DEPTH: usize = 64;

impl Json {
    pub fn parse(text: &str) -> Result<Json, JsonError> {
        let mut p = Parser {
            bytes: text.as_bytes(),
            pos: 0,
        };
        p.skip_ws();
        let value = p.value(0)?;
        p.skip_ws();
        if p.pos != p.bytes.len() {
            return Err(p.err("محتوى زائد بعد نهاية JSON"));
        }
        Ok(value)
    }

    /// حقل كائن بالاسم؛ عند تكرار الاسم يؤخذ الأخير كما في أغلب المحلّلات.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields
                .iter()
                .rev()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s),
            _ => None,
        }
    }

    /// نص غير فارغ بعد التشذيب؛ الحقول الفارغة في ردود الإضافات
    /// تعني «غير موجود» عملياً.
    pub fn as_nonempty_str(&self) -> Option<&str> {
        self.as_str().map(str::trim).filter(|s| !s.is_empty())
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// رقماً كان أو نصاً رقمياً (`"8.5"` و`8.5` كلاهما مقبول).
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Number(n) => Some(*n),
            Json::String(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        self.as_f64().map(|n| n as i64)
    }

    /// قائمة نصوص من مصفوفة، متجاهلة العناصر غير النصية.
    pub fn as_string_vec(&self) -> Vec<String> {
        match self.as_array() {
            Some(items) => items
                .iter()
                .filter_map(|i| i.as_nonempty_str().map(str::to_owned))
                .collect(),
            None => Vec::new(),
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn err(&self, message: &'static str) -> JsonError {
        JsonError {
            position: self.pos,
            message,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, byte: u8, message: &'static str) -> Result<(), JsonError> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(message))
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, JsonError> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(self.err("قيمة JSON غير صالحة"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, JsonError> {
        if depth > MAX_DEPTH {
            return Err(self.err("تداخل JSON أعمق من الحد المسموح"));
        }
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => Ok(Json::String(self.string()?)),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'n') => self.literal("null", Json::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(self.err("قيمة JSON غير صالحة")),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.expect(b'{', "متوقع {")?;
        let mut fields = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            self.expect(b':', "متوقع : بعد اسم الحقل")?;
            self.skip_ws();
            let value = self.value(depth + 1)?;
            fields.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(fields));
                }
                _ => return Err(self.err("متوقع , أو } في الكائن")),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.expect(b'[', "متوقع [")?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.skip_ws();
            items.push(self.value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(self.err("متوقع , أو ] في المصفوفة")),
            }
        }
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.expect(b'"', "متوقع نص بين علامتي تنصيص")?;
        let mut out = String::new();
        loop {
            let byte = self.peek().ok_or_else(|| self.err("نص غير منتهٍ"))?;
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    self.escape(&mut out)?;
                }
                // بايتات UTF-8 متعددة: ننسخ الحرف كاملاً من النص الأصلي.
                _ => {
                    let rest = &self.bytes[self.pos..];
                    let ch_len = utf8_len(rest[0]);
                    let slice = rest
                        .get(..ch_len)
                        .ok_or_else(|| self.err("ترميز UTF-8 مقطوع"))?;
                    let s = std::str::from_utf8(slice)
                        .map_err(|_| self.err("ترميز UTF-8 غير صالح"))?;
                    out.push_str(s);
                    self.pos += ch_len;
                }
            }
        }
    }

    fn escape(&mut self, out: &mut String) -> Result<(), JsonError> {
        let byte = self.peek().ok_or_else(|| self.err("هروب غير منتهٍ"))?;
        self.pos += 1;
        match byte {
            b'"' => out.push('"'),
            b'\\' => out.push('\\'),
            b'/' => out.push('/'),
            b'b' => out.push('\u{0008}'),
            b'f' => out.push('\u{000C}'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'u' => {
                let first = self.hex4()?;
                if (0xD800..0xDC00).contains(&first) {
                    // زوج بديل: نتوقع \uDC00..\uDFFF بعده مباشرة.
                    if self.peek() == Some(b'\\') {
                        self.pos += 1;
                        self.expect(b'u', "متوقع نصف زوج بديل ثانٍ")?;
                        let second = self.hex4()?;
                        let combined =
                            0x10000 + ((first - 0xD800) << 10) + (second.wrapping_sub(0xDC00) & 0x3FF);
                        out.push(char::from_u32(combined).unwrap_or('\u{FFFD}'));
                    } else {
                        out.push('\u{FFFD}');
                    }
                } else {
                    out.push(char::from_u32(first).unwrap_or('\u{FFFD}'));
                }
            }
            _ => return Err(self.err("تسلسل هروب غير صالح")),
        }
        Ok(())
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let slice = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| self.err("هروب \\u مقطوع"))?;
        let text = std::str::from_utf8(slice).map_err(|_| self.err("هروب \\u غير صالح"))?;
        let value = u32::from_str_radix(text, 16).map_err(|_| self.err("هروب \\u غير صالح"))?;
        self.pos += 4;
        Ok(value)
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')) {
            self.pos += 1;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("رقم غير صالح"))?;
        text.parse::<f64>()
            .map(Json::Number)
            .map_err(|_| self.err("رقم غير صالح"))
    }
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >> 5 == 0b110 {
        2
    } else if first >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_and_arabic() {
        let v = Json::parse(r#"{"name":"موج","rating":"8.5","tags":["أ","ب"],"ok":true}"#)
            .expect("JSON صالح");
        assert_eq!(v.get("name").and_then(Json::as_str), Some("موج"));
        assert_eq!(v.get("rating").and_then(Json::as_f64), Some(8.5));
        assert_eq!(v.get("tags").map(Json::as_string_vec).unwrap().len(), 2);
        assert_eq!(v.get("ok").and_then(Json::as_bool), Some(true));
    }

    #[test]
    fn parses_escapes_and_surrogate_pairs() {
        let v = Json::parse(r#""a\nb\ud83d\ude00""#).expect("هروب صالح");
        assert_eq!(v.as_str(), Some("a\nb😀"));
    }

    #[test]
    fn rejects_malformed() {
        assert!(Json::parse("{").is_err());
        assert!(Json::parse("{} زائد").is_err());
        assert!(Json::parse("[1,]").is_err());
        assert!(Json::parse("").is_err());
    }

    #[test]
    fn rejects_excessive_depth() {
        let deep = "[".repeat(200) + &"]".repeat(200);
        assert!(Json::parse(&deep).is_err());
    }
}
