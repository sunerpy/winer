//! The admin's second factor: TOTP (RFC 6238) with HMAC-SHA1, 30-second steps and six digits, as
//! every authenticator app reads an `otpauth://` URI. A code is taken for the step before, the
//! step and the step after, and never twice.

use ring::hmac;

pub const STEP: i64 = 30;
const DIGITS: u32 = 6;

/// RFC 4648's base32 alphabet, the form authenticator apps take a secret in.
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// A base32 secret, spaces, `=` and case ignored.
pub fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for byte in text
        .bytes()
        .filter(|b| !matches!(b, b' ' | b'=' | b'\n' | b'\r' | b'\t'))
    {
        let value = ALPHABET
            .iter()
            .position(|&c| c == byte.to_ascii_uppercase())? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The code for step `counter`.
pub fn code(secret: &[u8], counter: u64) -> u32 {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let tag = hmac::sign(&key, &counter.to_be_bytes());
    let tag = tag.as_ref();
    let at = usize::from(tag[tag.len() - 1] & 0x0f);
    let value = u32::from_be_bytes([tag[at], tag[at + 1], tag[at + 2], tag[at + 3]]) & 0x7fff_ffff;
    value % 10u32.pow(DIGITS)
}

/// The step `code` belongs to at `now`, if it is the code of the step before, of the step or of
/// the step after; compared in constant time.
pub fn verify(secret: &[u8], code_text: &str, now: i64) -> Option<i64> {
    let code_text = code_text.trim();
    if code_text.len() != DIGITS as usize || !code_text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let step = now.div_euclid(STEP);
    let mut found = None;
    for candidate in [step - 1, step, step + 1] {
        let Ok(counter) = u64::try_from(candidate) else {
            continue;
        };
        let expected = format!("{:06}", code(secret, counter));
        if same(expected.as_bytes(), code_text.as_bytes()) {
            found = Some(candidate);
        }
    }
    found
}

/// Whether `a` and `b` are equal, in time that depends on their length alone.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && std::hint::black_box(a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y))) == 0
}

/// The URI an authenticator app reads (as a QR code or pasted).
pub fn uri(secret: &[u8], account: &str) -> String {
    format!(
        "otpauth://totp/winer-stats:{account}?secret={}&issuer=winer-stats&algorithm=SHA1&digits=6&period=30",
        base32_encode(secret)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 6238, appendix B: the SHA-1 seed and the eight-digit codes, of which TOTP's six are the
    /// last six.
    #[test]
    fn the_rfc_vectors_hold() {
        let secret = b"12345678901234567890";
        for (time, eight) in [
            (59, 94_287_082u32),
            (1_111_111_109, 7_081_804),
            (1_111_111_111, 14_050_471),
            (1_234_567_890, 89_005_924),
            (2_000_000_000, 69_279_037),
        ] {
            assert_eq!(code(secret, time / 30), eight % 1_000_000, "{time}");
        }
    }

    #[test]
    fn a_code_is_taken_one_step_either_way() {
        let secret = b"12345678901234567890";
        let now = 1_234_567_890;
        let at = |step: i64| format!("{:06}", code(secret, (now / 30 + step) as u64));
        assert_eq!(verify(secret, &at(0), now), Some(now / 30));
        assert_eq!(verify(secret, &at(-1), now), Some(now / 30 - 1));
        assert_eq!(verify(secret, &at(1), now), Some(now / 30 + 1));
        assert_eq!(verify(secret, &at(2), now), None);
        assert_eq!(verify(secret, "12345", now), None);
        assert_eq!(verify(secret, "abcdef", now), None);
    }

    #[test]
    fn base32_round_trips() {
        let secret = b"12345678901234567890";
        let text = base32_encode(secret);
        assert_eq!(text, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(base32_decode(&text.to_lowercase()).unwrap(), secret);
        assert_eq!(
            base32_decode("GEZD GNBV GY3T QOJQ GEZD GNBV GY3T QOJQ").unwrap(),
            secret
        );
        assert_eq!(base32_decode("1"), None);
        assert!(uri(secret, "admin").contains("secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"));
    }
}
