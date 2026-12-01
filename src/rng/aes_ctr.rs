//! AES-128 in counter mode (CTR) pseudorandom number generator.
//!
//! Encrypts successive 128-bit counter values under a fixed AES-128 key to
//! produce a keystream.  Each encrypted block yields four 32-bit output words.
//!
//! The AES core is cryptography::Aes128, a pure-Rust T-table implementation: the
//! encryption tables are computed at compile time from the FIPS 197 S-box and
//! each block is encrypted with four table lookups per column per round.  The
//! T-table approach is optimised for throughput, not constant-time behaviour
//! (table indices are data-dependent).
//!
//! Counter mode construction follows NIST SP 800-38A § 6.5.
//!
//! # References
//!
//! * National Institute of Standards and Technology, "Advanced Encryption
//!   Standard (AES)", *FIPS PUB 197 Update 1*, 2023.
//!   [see BIB.md]
//! * M. Dworkin, "Recommendation for Block Cipher Modes of Operation",
//!   *NIST Special Publication 800-38A*, 2001.
//!   [see BIB.md]
//!
//! # Author
//! Joan Daemen and Vincent Rijmen (Rijndael / AES, 2001);
//! T-table implementation by Darrell Long (UC Santa Cruz).

use super::Rng;

use cryptography::Aes128;

/// The AES-128 key of the NIST SP 800-38A Appendix F.5 CTR example vectors,
/// used by [`AesCtr::with_nist_key`] and the F.5 known-answer test.
const NIST_SP800_38A_F5_KEY: [u8; 16] = [
    0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f, 0x3c,
];

/// AES-128 in counter mode (NIST SP 800-38A § 6.5).
///
/// Each invocation of `next_u32` returns one 32-bit word from the keystream
/// produced by encrypting a 128-bit big-endian counter.  Four words are
/// dispensed per AES block; the counter is incremented after each block.
///
/// # Word endianness
/// This dedicated `AesCtr` decodes each 32-bit word **big-endian**, so its
/// words line up with the NIST SP 800-38A test vectors.  Note the generic
/// [`BlockCtrRng`](crate::rng::BlockCtrRng) — which can also run AES — decodes
/// its keystream **little-endian** (the crate's byte-backed convention).  The
/// two therefore expose the *same* keystream bytes as *different* word streams;
/// statistical results are unaffected, but bit-plane/differential probes are
/// not directly comparable between them.
///
/// AES path is the pure-Rust T-table implementation.
///
/// Default key: the NIST SP 800-38A Appendix F.5 AES-128-CTR test-vector key
/// (see [`AesCtr::with_nist_key`]).
/// Default counter: all zeros.
pub struct AesCtr {
    cipher: Aes128, // shared T-table AES core
    counter: u128,  // 128-bit counter, incremented after each block
    buf: [u32; 4],  // current keystream block, as four big-endian u32s
    pos: usize,     // index of next word to return (0..4); 4 = exhausted
}

impl AesCtr {
    /// Construct an AES-128-CTR RNG from a 16-byte key and a 128-bit counter.
    ///
    /// The counter is interpreted as a big-endian unsigned integer and
    /// incremented (wrapping) after each 16-byte block.
    #[must_use]
    pub fn new(key: &[u8; 16], counter: u128) -> Self {
        Self {
            cipher: Aes128::new(key),
            counter,
            buf: [0u32; 4],
            pos: 4, // force refill on first next_u32()
        }
    }

    /// Construct with the NIST SP 800-38A Appendix F.5 AES-128-CTR test-vector
    /// key, `2b7e1516 28aed2a6 abf71588 09cf4f3c`, and counter = 0.
    #[must_use]
    pub fn with_nist_key() -> Self {
        Self::new(&NIST_SP800_38A_F5_KEY, 0)
    }

    /// Fill `buf` by encrypting the current counter block, then increment.
    fn refill(&mut self) {
        let block = self.counter.to_be_bytes();
        self.counter = self.counter.wrapping_add(1);
        self.pos = 0;

        // Pure-Rust T-table path.
        let ct = self.cipher.encrypt_block(&block);
        self.buf[0] = u32::from_be_bytes(ct[0..4].try_into().unwrap());
        self.buf[1] = u32::from_be_bytes(ct[4..8].try_into().unwrap());
        self.buf[2] = u32::from_be_bytes(ct[8..12].try_into().unwrap());
        self.buf[3] = u32::from_be_bytes(ct[12..16].try_into().unwrap());
    }
}

impl Drop for AesCtr {
    fn drop(&mut self) {
        // Aes128 wipes its round keys; this adapter owns the output buffer.
        cryptography::zeroize_slice(&mut self.buf);
    }
}

impl Rng for AesCtr {
    fn next_u32(&mut self) -> u32 {
        if self.pos >= 4 {
            self.refill();
        }
        let w = self.buf[self.pos];
        self.pos += 1;
        w
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // NIST SP 800-38A Appendix F.5, AES-128 CTR, key NIST_SP800_38A_F5_KEY.
    // Counter blk1: f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff
    // Plaintext 1:  6bc1bee22e409f96e93d7e117393172a
    // Ciphertext 1: 874d6191b620e3261bef6864990db6ce
    // Keystream 1 = ciphertext XOR plaintext = ec8cdf7398607cb0f2d21675ea9ea1e4
    //
    // Counter blk2: f0f1f2f3f4f5f6f7f8f9fafbfcfdff00
    // Plaintext 2:  ae2d8a571e03ac9c9eb76fac45af8e51
    // Ciphertext 2: 9806f66b7970fdff8617187bb9fffdff
    // Keystream 2 = 362b7c3c6773516318a077d7fc5073ae
    #[test]
    fn nist_sp_800_38a_ctr_f5() {
        let ctr0: u128 = 0xf0f1f2f3_f4f5f6f7_f8f9fafb_fcfdfeff_u128;
        let mut rng = AesCtr::new(&NIST_SP800_38A_F5_KEY, ctr0);

        // Expected: keystream words = Enc(key, counter_i) as big-endian u32s.
        // keystream_1 = ec8cdf73 98607cb0 f2d21675 ea9ea1e4
        // keystream_2 = 362b7c3c 67735163 18a077d7 fc5073ae
        let expected: [u32; 8] = [
            0xec8cdf73, 0x98607cb0, 0xf2d21675, 0xea9ea1e4, 0x362b7c3c, 0x67735163, 0x18a077d7,
            0xfc5073ae,
        ];
        for &exp in &expected {
            assert_eq!(rng.next_u32(), exp, "AES-CTR NIST vector mismatch");
        }
    }

    #[test]
    fn produces_non_constant_output() {
        let mut rng = AesCtr::with_nist_key();
        let a = rng.next_u32();
        let b = rng.next_u32();
        assert_ne!(a, b);
    }
}
