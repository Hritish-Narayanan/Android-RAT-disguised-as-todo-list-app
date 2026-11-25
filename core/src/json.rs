// Minimal JSON: Value enum, parser, serializer. Zero deps.
// Supports objects, arrays, strings, numbers (f64), bool, null.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(BTreeMap<String, Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        if let Value::Str(s) = self { Some(s) } else { None }
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        if let Value::Obj(m) = self { m.get(key) } else { None }
    }
    pub fn to_i64(&self) -> Option<i64> {
        if let Value::Num(n) = self { Some(*n as i64) } else { None }
    }
}

// ---- Serializer ----
pub fn to_string(v: &Value) -> String {
    let mut s = String::new();
    ser(v, &mut s);
    s
}

fn ser(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => {
            if n.fract() == 0.0 && n.abs() < 9e15 {
                out.push_str(&format!("{}", *n as i64));
            } else {
                out.push_str(&format!("{}", n));
            }
        }
        Value::Str(s) => ser_str(s, out),
        Value::Arr(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 { out.push(','); }
                ser(x, out);
            }
            out.push(']');
        }
        Value::Obj(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 { out.push(','); }
                ser_str(k, out);
                out.push(':');
                ser(x, out);
            }
            out.push('}');
        }
    }
}

fn ser_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---- Parser ----
struct P<'a> { b: &'a [u8], i: usize }

pub fn parse(s: &str) -> Result<Value, String> {
    let mut p = P { b: s.as_bytes(), i: 0 };
    p.ws();
    let v = p.value()?;
    p.ws();
    if p.i != p.b.len() {
        return Err(format!("trailing data at {}", p.i));
    }
    Ok(v)
}

impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<u8> { self.b.get(self.i).copied() }
    fn value(&mut self) -> Result<Value, String> {
        match self.peek() {
            Some(b'{') => self.obj(),
            Some(b'[') => self.arr(),
            Some(b'"') => Ok(Value::Str(self.string()?)),
            Some(b't') => { self.expect("true")?; Ok(Value::Bool(true)) }
            Some(b'f') => { self.expect("false")?; Ok(Value::Bool(false)) }
            Some(b'n') => { self.expect("null")?; Ok(Value::Null) }
            Some(c) if c == b'-' || c.is_ascii_digit() => self.num(),
            _ => Err(format!("unexpected at {}", self.i)),
        }
    }
    fn expect(&mut self, lit: &str) -> Result<(), String> {
        if self.b.get(self.i..self.i + lit.len()) == Some(lit.as_bytes()) {
            self.i += lit.len();
            Ok(())
        } else {
            Err(format!("expected {} at {}", lit, self.i))
        }
    }
    fn obj(&mut self) -> Result<Value, String> {
        self.i += 1; // {
        let mut m = BTreeMap::new();
        self.ws();
        if self.peek() == Some(b'}') { self.i += 1; return Ok(Value::Obj(m)); }
        loop {
            self.ws();
            let k = self.string()?;
            self.ws();
            if self.peek() != Some(b':') { return Err(format!("expected : at {}", self.i)); }
            self.i += 1;
            self.ws();
            let v = self.value()?;
            m.insert(k, v);
            self.ws();
            match self.peek() {
                Some(b',') => { self.i += 1; }
                Some(b'}') => { self.i += 1; break; }
                _ => return Err(format!("expected , or }} at {}", self.i)),
            }
        }
        Ok(Value::Obj(m))
    }
    fn arr(&mut self) -> Result<Value, String> {
        self.i += 1; // [
        let mut a = Vec::new();
        self.ws();
        if self.peek() == Some(b']') { self.i += 1; return Ok(Value::Arr(a)); }
        loop {
            self.ws();
            a.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => { self.i += 1; }
                Some(b']') => { self.i += 1; break; }
                _ => return Err(format!("expected , or ] at {}", self.i)),
            }
        }
        Ok(Value::Arr(a))
    }
    fn num(&mut self) -> Result<Value, String> {
        let start = self.i;
        if self.peek() == Some(b'-') { self.i += 1; }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-') {
                self.i += 1;
            } else { break; }
        }
        let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|e| e.to_string())?;
        s.parse::<f64>().map(Value::Num).map_err(|e| e.to_string())
    }
    fn string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') { return Err(format!("expected \" at {}", self.i)); }
        self.i += 1;
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err("unterminated string".into()),
                Some(b'"') => { self.i += 1; break; }
                Some(b'\\') => {
                    self.i += 1; // now at escape char
                    match self.peek() {
                        Some(b'"') => out.push('"'),
                        Some(b'\\') => out.push('\\'),
                        Some(b'/') => out.push('/'),
                        Some(b'n') => out.push('\n'),
                        Some(b'r') => out.push('\r'),
                        Some(b't') => out.push('\t'),
                        Some(b'b') => out.push('\u{08}'),
                        Some(b'f') => out.push('\u{0c}'),
                        Some(b'u') => {
                            self.i += 1; // past 'u', now at first hex digit
                            if self.i + 4 > self.b.len() {
                                return Err("bad \\u escape".into());
                            }
                            let hex = std::str::from_utf8(&self.b[self.i..self.i + 4])
                                .map_err(|e| e.to_string())?;
                            let cp = u32::from_str_radix(hex, 16).map_err(|e| e.to_string())?;
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                            self.i += 4;
                            continue; // already consumed hex; skip common increment
                        }
                        Some(_) => return Err(format!("bad escape at {}", self.i)),
                        None => return Err("unterminated escape".into()),
                    }
                    self.i += 1;
                }
                Some(_) => {
                    // consume a full UTF-8 char
                    let start = self.i;
                    let c = self.b[self.i];
                    let len = if c < 0x80 { 1 } else if c < 0xE0 { 2 } else if c < 0xF0 { 3 } else { 4 };
                    let slice = self.b.get(start..start + len).ok_or("bad utf8")?;
                    out.push_str(std::str::from_utf8(slice).map_err(|e| e.to_string())?);
                    self.i += len;
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn obj(pairs: &[(&str, Value)]) -> Value {
        Value::Obj(pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<BTreeMap<_,_>>())
    }

    #[test]
    fn roundtrip_obj() {
        let v = obj(&[
            ("code", Value::Str("1234567890".into())),
            ("n", Value::Num(42.0)),
            ("ok", Value::Bool(true)),
            ("arr", Value::Arr(vec![Value::Num(1.0), Value::Str("x".into())])),
            ("nil", Value::Null),
        ]);
        let s = to_string(&v);
        let p = parse(&s).unwrap();
        assert_eq!(p, v);
    }

    #[test]
    fn parse_real() {
        let v = parse(r#"{"a":[1,2,3],"b":{"c":"hi\n\"there\""},"d":null}"#).unwrap();
        assert_eq!(
            v.get("a"),
            Some(&Value::Arr(vec![Value::Num(1.0), Value::Num(2.0), Value::Num(3.0)]))
        );
        let c = v.get("b").unwrap().get("c").unwrap().as_str().unwrap();
        assert_eq!(c, "hi\n\"there\"");
        assert_eq!(v.get("d"), Some(&Value::Null));
    }

    #[test]
    fn escape_roundtrip() {
        let s = "line1\nline2\t\"quoted\" \u{0001} end \u{1F600}";
        let v = Value::Str(s.into());
        let enc = to_string(&v);
        let dec = parse(&enc).unwrap();
        assert_eq!(dec, v);
    }
}
