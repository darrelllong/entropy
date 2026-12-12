//! One probe registry for dump_rng and pilot_rng, with identical seeds.
//! The action is generic so measuring a generator adds no dynamic dispatch.

use cryptography::{
    Camellia128, Cast128, Grasshopper, Rabbit, Salsa20, Seed as SeedCipher, Serpent128, Sm4,
    Snow3g, Twofish128, Zuc128,
};
use entropy::rng::{
    AesCtr, BlockCtrRng, BsdRandCompat, BsdRandom, ChaCha20Rng, ConstantRng, CounterRng,
    CryptoCtrDrbg, DualEcDrbg, FastKeyErasureRng, HashDrbg, HmacDrbg, Jsf64, Lcg32, LcgVariant,
    LinuxLibcRandom, Mt19937, OsRng, Pcg32, Pcg64, Rand48, Rng, Seedable, Sfc64, SpongeBob,
    Squidward, StreamRng, SystemVRand, WindowsDotNetRandom, WindowsMsvcRand, WindowsVb6Rnd,
    Xoroshiro128, Xorshift32, Xorshift64, Xoshiro256,
};
use entropy::seed::{CONSTANT_RNG_WORD, IV16, IV8, JSF64_PROBE_SEED, K16, K32};

pub trait Action {
    type Output;
    fn run<R: Rng>(&self, rng: R) -> Self::Output;
}

macro_rules! registry {
    ($($name:literal => $rng:expr),+ $(,)?) => {
        /// The name of every generator in the registry, in its order.
        pub const NAMES: &[&str] = &[$($name),+];

        pub fn dispatch<A: Action>(name: &str, action: A) -> Option<A::Output> {
            match name {
                $($name => Some(action.run($rng)),)+
                _ => None,
            }
        }
    };
}

// msvc_lcg and windows_msvc_rand intentionally name the same seeded stream:
// the parameterized LCG and the libc wrapper remain separately addressable.
registry! {
    "osrng" => OsRng::new(),
    "mt19937" => Mt19937::new(19650218),
    "xorshift32" => Xorshift32::new(1),
    "xorshift64" => Xorshift64::new(1),
    "sysv_rand" => SystemVRand::new(1),
    "rand48" => Rand48::new(1),
    "bsd_random" => BsdRandom::new(1),
    "linux_glibc_random" => LinuxLibcRandom::new(1),
    "bsd_rand_compat" => BsdRandCompat::new(1),
    "windows_msvc_rand" => WindowsMsvcRand::new(1),
    "windows_vb6_rnd" => WindowsVb6Rnd::new(1),
    "windows_dotnet_random" => WindowsDotNetRandom::new(1),
    "ansi_c_lcg" => Lcg32::ansi_c(1),
    "lcg_minstd" => Lcg32::minstd(1),
    "borland_lcg" => Lcg32::new(LcgVariant::Borland, 1),
    "msvc_lcg" => Lcg32::new(LcgVariant::Msvc, 1),
    "aes_ctr" => AesCtr::with_nist_key(),
    "camellia_ctr" => BlockCtrRng::new(Camellia128::new(&K16), 0),
    "twofish_ctr" => BlockCtrRng::new(Twofish128::new(&K16), 0),
    "serpent_ctr" => BlockCtrRng::new(Serpent128::new(&K16), 0),
    "sm4_ctr" => BlockCtrRng::new(Sm4::new(&K16), 0),
    "grasshopper_ctr" => BlockCtrRng::new(Grasshopper::new(&K32), 0),
    "cast128_ctr" => BlockCtrRng::new(Cast128::new(&K16), 0),
    "seed_ctr" => BlockCtrRng::new(SeedCipher::new(&K16), 0),
    "rabbit" => StreamRng::new(Rabbit::new(&K16, &IV8)),
    "salsa20" => StreamRng::new(Salsa20::new(&K32, &IV8)),
    "snow3g" => StreamRng::new(Snow3g::new(&K16, &IV16)),
    "zuc128" => StreamRng::new(Zuc128::new(&K16, &IV16)),
    "spongebob" => SpongeBob::with_test_seed(),
    "squidward" => Squidward::with_test_seed(),
    "pcg32" => Pcg32::new(42, 54),
    "pcg64" => Pcg64::new(1, 1),
    "xoshiro256" => Xoshiro256::new(1, 2, 3, 4),
    "xoroshiro128" => Xoroshiro128::new(1, 2),
    "sfc64" => Sfc64::new(1, 2, 3),
    "jsf64" => Jsf64::new(JSF64_PROBE_SEED),
    "chacha20" => ChaCha20Rng::from_os_rng(),
    "fast_key_erasure" => FastKeyErasureRng::new(K32),
    "hmac_drbg" => HmacDrbg::from_os_rng(),
    "hash_drbg" => HashDrbg::from_os_rng(),
    "crypto_ctr_drbg" => CryptoCtrDrbg::with_test_seed(),
    "dual_ec_p256" => DualEcDrbg::p256(b"entropy-r-report"),
    "constant" => ConstantRng::new(CONSTANT_RNG_WORD),
    "counter" => CounterRng::new(0),
}
