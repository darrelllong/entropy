//! Shared seeding, buffering and word interface for the SP 800-90A adapters.
//! The mechanism and its Generate request size remain explicit: changing a
//! refill boundary changes the generator's stream.

macro_rules! define_drbg_adapter {
    ($name:ident, $core:ty, $chunk:expr, $entropy:expr, $label:literal) => {
        #[doc = concat!($label, " over cryptography's mechanism, with buffered streaming output.")]
        pub struct $name {
            core: $core,
            buf: [u8; $chunk],
            offset: usize,
        }

        impl $name {
            fn from_core(core: $core) -> Self {
                Self {
                    core,
                    buf: [0; $chunk],
                    offset: $chunk,
                }
            }

            fn refused(error: cryptography::DrbgError) -> ! {
                panic!("{}: {error}", $label)
            }

            /// Instantiate from OS entropy and a 16-byte nonce, with no
            /// personalization. The module documents the entropy length.
            ///
            /// # Panics
            /// Panics if the operating system's entropy source fails.
            #[must_use]
            pub fn from_os_rng() -> Self {
                Self::try_from_os_rng().expect(super::os::OS_FAILED)
            }

            /// Fallible form of [`Self::from_os_rng`].
            ///
            /// # Errors
            /// Returns the operating system's entropy-source error.
            pub fn try_from_os_rng() -> std::io::Result<Self> {
                let mut seed = [0u8; $entropy + 16];
                let result = super::os::os_random(&mut seed);
                if let Err(error) = result {
                    cryptography::zeroize_slice(&mut seed);
                    return Err(error);
                }
                let (entropy, nonce) = seed.split_at($entropy);
                let core = <$core>::instantiate(entropy, nonce, &[]);
                cryptography::zeroize_slice(&mut seed);
                Ok(Self::from_core(core.unwrap_or_else(|e| Self::refused(e))))
            }

            /// Instantiate deterministically from entropy, nonce and
            /// personalization, for known answers and discrete Generate calls.
            ///
            /// # Panics
            /// Panics below 32 entropy bytes or 16 nonce bytes, the minimum
            /// input lengths for the mechanism's 256-bit security strength.
            #[must_use]
            pub fn from_entropy(entropy: &[u8], nonce: &[u8], personalization: &[u8]) -> Self {
                Self::from_core(
                    <$core>::instantiate(entropy, nonce, personalization)
                        .unwrap_or_else(|e| Self::refused(e)),
                )
            }

            /// Produce exactly `nbytes` in one Generate request, including
            /// one state update. This does not consume the streaming buffer;
            /// the module documents the distinct streaming request size.
            ///
            /// # Panics
            /// Panics past the reseed interval or for more than 2^19 bits.
            pub fn generate(&mut self, nbytes: usize, additional_input: &[u8]) -> Vec<u8> {
                let mut out = vec![0; nbytes];
                self.core
                    .generate(&mut out, additional_input)
                    .unwrap_or_else(|e| Self::refused(e));
                out
            }
        }

        impl super::ByteBuffered<$chunk> for $name {
            fn buffer(&self) -> &[u8; $chunk] {
                &self.buf
            }
            fn offset_mut(&mut self) -> &mut usize {
                &mut self.offset
            }
            fn refill(&mut self) {
                self.core
                    .generate(&mut self.buf, &[])
                    .unwrap_or_else(|e| Self::refused(e));
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::from_os_rng()
            }
        }

        impl super::Rng for $name {
            fn next_u32(&mut self) -> u32 {
                u32::from_le_bytes(super::ByteBuffered::take_bytes::<4>(self))
            }
            fn next_u64(&mut self) -> u64 {
                u64::from_le_bytes(super::ByteBuffered::take_bytes::<8>(self))
            }
            fn fill_native(&mut self, bytes: &mut [u8]) {
                super::ByteBuffered::fill_words(self, bytes);
            }
        }

        impl Drop for $name {
            fn drop(&mut self) {
                // The mechanism owns and wipes its own internal state.
                cryptography::zeroize_slice(&mut self.buf);
            }
        }
    };
}

pub(super) use define_drbg_adapter;
