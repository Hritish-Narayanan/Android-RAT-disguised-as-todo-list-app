// Streaming cipher keystream built from HMAC-SHA256.
//   block_0 = HMAC(key, nonce)          // nonce = 8 random bytes, sent in cleartext
//   block_i = HMAC(key, nonce || i)     // i = u32 big-endian counter
// seal = nonce(8) || xor(plain, keystream)
// This gives authenticated-by-pairing-key confidentiality without any external crate.
// (The 10-digit pairing code is the symmetric key; both device and server derive it.)

use crate::sha::hmac_sha256;

pub fn keystream_block(key: &[u8], nonce: &[u8; 8], counter: u32) -> [u8; 32] {
    let mut msg = Vec::with_capacity(8 + 4);
    msg.extend_from_slice(nonce);
    msg.extend_from_slice(&counter.to_be_bytes());
    hmac_sha256(key, &msg)
}

/// Produce a keystream of `len` bytes and xor it with `data`.
pub fn xor_stream(key: &[u8], nonce: &[u8; 8], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter: u32 = 0;
    let mut block = keystream_block(key, nonce, counter);
    let mut bi = 0;
    for b in data {
        if bi == 32 {
            counter = counter.wrapping_add(1);
            block = keystream_block(key, nonce, counter);
            bi = 0;
        }
        out.push(b ^ block[bi]);
        bi += 1;
    }
    out
}

/// Generate 8 random nonce bytes. On Android we could use /dev/urandom; std has
/// no CSPRNG in 1.x, so mix process id + time + a fast PRNG (xorshift). Adequate
/// for a nonce (needs uniqueness, not secrecy).
pub fn random_nonce() -> [u8; 8] {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e3779b97f4a7c15);
    let pid = std::process::id() as u64;
    let mut state: u64 = t ^ (pid.wrapping_mul(0x9e3779b97f4a7c15)) ^ 0xd1b54a32d192ed03;
    if state == 0 { state = 0x1234_5678_9abc_def0; }
    let mut out = [0u8; 8];
    for b in out.iter_mut() {
        // xorshift64
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *b = (state & 0xff) as u8;
    }
    out
}

/// Seal: returns nonce(8) || ciphertext || tag(16) (Encrypt-then-MAC).
pub fn seal(key: &[u8], plain: &[u8]) -> Vec<u8> {
    let nonce = random_nonce();
    let ct = xor_stream(key, &nonce, plain);
    let mut mac_input = Vec::with_capacity(8 + ct.len());
    mac_input.extend_from_slice(&nonce);
    mac_input.extend_from_slice(&ct);
    let tag = hmac_sha256(key, &mac_input);
    let mut out = Vec::with_capacity(8 + ct.len() + 16);
    out.extend_from_slice(&mac_input);
    out.extend_from_slice(&tag[..16]);
    out
}

/// Open: input must be nonce(8) || ciphertext || tag(16).
pub fn open(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 24 { return None; }
    let split = data.len() - 16;
    let (body, tag) = (&data[..split], &data[split..]);
    let expected = hmac_sha256(key, body);
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= tag[i] ^ expected[i];
    }
    if diff != 0 { return None; }
    let mut nonce = [0u8; 8];
    nonce.copy_from_slice(&body[..8]);
    Some(xor_stream(key, &nonce, &body[8..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seal_open_roundtrip() {
        let key = b"1234567890";
        let msg = b"The quick brown fox jumps over the lazy dog. 0123456789!@#$%^&*()".repeat(20);
        let sealed = seal(key, &msg);
        assert_eq!(sealed.len(), 8 + msg.len() + 16);
        let opened = open(key, &sealed).unwrap();
        assert_eq!(opened, msg);
    }
    #[test]
    fn wrong_key_differs() {
        let sealed = seal(b"1234567890", b"secret payload");
        assert!(open(b"9876543210", &sealed).is_none());
    }
}
