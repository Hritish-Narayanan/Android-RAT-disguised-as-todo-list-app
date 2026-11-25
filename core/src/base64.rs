// Minimal base64 (RFC 4648, standard alphabet, padding). Zero deps.

const ENC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode(src: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity((src.len() + 2) / 3 * 4);
    for chunk in src.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ENC[((n >> 18) & 63) as usize]);
        out.push(ENC[((n >> 12) & 63) as usize]);
        out.push(if chunk.len() > 1 { ENC[((n >> 6) & 63) as usize] } else { b'=' });
        out.push(if chunk.len() > 2 { ENC[(n & 63) as usize] } else { b'=' });
    }
    out
}

pub fn encode_str(src: &[u8]) -> String {
    String::from_utf8_lossy(&encode(src)).into_owned()
}

pub fn decode(src: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes: Vec<u8> = src.bytes().filter(|b| *b != b'\n' && *b != b'\r' && *b != b' ').collect();
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let mut buf: u32 = 0;
    let mut bits = 0;
    for b in bytes {
        if b == b'=' { break; }
        match val(b) {
            Some(v) => {
                buf = (buf << 6) | v as u32;
                bits += 6;
                if bits >= 8 {
                    bits -= 8;
                    out.push(((buf >> bits) & 0xff) as u8);
                }
            }
            None => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        for s in ["", "a", "ab", "abc", "hello world", "1234567890", "The quick brown fox jumps over the lazy dog"] {
            let enc = encode_str(s.as_bytes());
            let dec = decode(&enc).unwrap();
            assert_eq!(dec, s.as_bytes());
        }
    }
    #[test]
    fn known() {
        assert_eq!(encode_str(b"Man"), "TWFu");
        assert_eq!(encode_str(b"Ma"), "TWE=");
        assert_eq!(encode_str(b"M"), "TQ==");
        assert_eq!(decode("TWFu").unwrap(), b"Man");
    }
}
