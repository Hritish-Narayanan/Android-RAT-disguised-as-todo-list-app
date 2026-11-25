// server envelope: small cleartext header + sealed, base64 payload.
//
//   envelope = { code, type, id?, meta?, d }
//     code : 10-digit pairing code (ASCII). Used for routing AND as the cipher key.
//     type : "reg" | "hb" | "cmd" | "res" | "bin"
//     id   : request id tying a command to its result (optional for reg/hb)
//     meta : optional small cleartext map (e.g. media stream name, seq, mime)
//     d    : base64( seal(code, payload_bytes) )
//
// For JSON message types the payload_bytes is JSON; for "bin" it is raw bytes
// (image frame / audio chunk / file chunk).

use crate::base64;
use crate::crypt;
use crate::json::{self, Value};

pub const T_REG: &str = "reg";
pub const T_HB: &str = "hb";
pub const T_CMD: &str = "cmd";
pub const T_RES: &str = "res";
pub const T_BIN: &str = "bin";

/// Build an uplink envelope JSON string from a payload (already-encoded bytes).
pub fn build_up(code: &str, typ: &str, id: Option<&str>, meta: Option<&Value>, payload: &[u8]) -> String {
    let sealed = crypt::seal(code.as_bytes(), payload);
    let d = base64::encode_str(&sealed);
    let mut s = String::new();
    s.push_str("{\"code\":");
    s.push_str(&json::to_string(&Value::Str(code.into())));
    s.push_str(",\"type\":");
    s.push_str(&json::to_string(&Value::Str(typ.into())));
    if let Some(i) = id {
        s.push_str(",\"id\":");
        s.push_str(&json::to_string(&Value::Str(i.into())));
    }
    if let Some(m) = meta {
        s.push_str(",\"meta\":");
        s.push_str(&json::to_string(m));
    }
    s.push_str(",\"d\":");
    s.push_str(&json::to_string(&Value::Str(d)));
    s.push('}');
    s
}

/// Parse an envelope (from either direction). Returns fields; `payload` is unsealed.
pub struct Envelope {
    pub code: String,
    pub typ: String,
    pub id: Option<String>,
    pub meta: Option<Value>,
    pub payload: Vec<u8>,
}

pub fn parse(code_key: &str, raw: &str) -> Result<Envelope, String> {
    let v = json::parse(raw)?;
    let code = v.get("code").and_then(|x| x.as_str()).ok_or("no code")?.to_string();
    let typ = v.get("type").and_then(|x| x.as_str()).ok_or("no type")?.to_string();
    let id = v.get("id").and_then(|x| x.as_str()).map(|s| s.to_string());
    let meta = v.get("meta").cloned();
    let d = v.get("d").and_then(|x| x.as_str()).ok_or("no d")?;
    let sealed = base64::decode(d).ok_or("bad b64")?;
    let payload = crypt::open(code_key.as_bytes(), &sealed).ok_or("seal mismatch")?;
    // Commands are always JSON — validate to catch wrong-key garbage
    if typ == T_CMD {
        json::parse(&String::from_utf8_lossy(&payload)).map_err(|e| e)?;
    }
    Ok(Envelope { code, typ, id, meta, payload })
}

/// Convenience: parse payload as JSON.
pub fn payload_json(env: &Envelope) -> Result<Value, String> {
    json::parse(std::str::from_utf8(&env.payload).map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn up_down_roundtrip() {
        let code = "1234567890";
        let payload = br#"{"action":"exec","args":{"cmd":"id"}}"#;
        let up = build_up(code, T_CMD, Some("req-1"), None, payload);
        let e = parse(code, &up).unwrap();
        assert_eq!(e.typ, T_CMD);
        assert_eq!(e.id.as_deref(), Some("req-1"));
        let p = payload_json(&e).unwrap();
        assert_eq!(p.get("action").and_then(|x| x.as_str()), Some("exec"));
    }
    #[test]
    fn bin_roundtrip() {
        let code = "1234567890";
        let raw: Vec<u8> = (0..2000u16).map(|i| (i % 256) as u8).collect();
        let up = build_up(code, T_BIN, Some("cam-1"), Some(&Value::Null), &raw);
        let e = parse(code, &up).unwrap();
        assert_eq!(e.payload, raw);
    }
    #[test]
    fn wrong_code_fails() {
        let up = build_up("1234567890", T_CMD, Some("x"), None, b"hi");
        assert!(parse("9999999999", &up).is_err());
    }
}
