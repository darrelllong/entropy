//! Single-shot RNG throughput probe for pilot-bench.
//!
//! Generates `PILOT_RNG_WORDS` (default 10 000 000) 32-bit words from the
//! named generator, times the loop, and prints a single line:
//!
//!     <MW/s>
//!
//! to stdout.  pilot-bench calls this binary repeatedly until it has collected
//! enough readings to produce a 95% confidence interval.
//!
//! Usage:
//! ```text
//!     pilot_rng <name>       time the named generator, print MW/s
//!     pilot_rng --list       write the supported names, one per line
//!     pilot_rng --help       usage message
//! ```
//!
//! Names match `dump_rng` (`pilot_rng --list` prints the same registry);
//! `tests/registry.rs` locks the two binaries together.
//!
//! `PILOT_RNG_WORDS` must be a positive integer when set; an invalid value is
//! a hard error rather than a silent fall-back, so a typo cannot quietly
//! benchmark the wrong workload size.
//!
//! Exit status: 0 on success; 1 on a usage error (wrong argument count,
//! unknown name, invalid `PILOT_RNG_WORDS`).  `dump_rng` follows the same
//! convention.

use std::hint::black_box;
use std::io::{self, Write};
use std::time::Instant;

use entropy::rng::Rng;

#[path = "common/registry.rs"]
mod registry;
use registry::NAMES;

struct Measure(u64);
impl registry::Action for Measure {
    type Output = f64;
    fn run<R: Rng>(&self, rng: R) -> Self::Output {
        measure(rng, self.0)
    }
}

fn die(msg: &str) -> ! {
    eprintln!("pilot_rng: {msg}");
    std::process::exit(1);
}

fn print_usage(stream: &mut dyn Write) {
    let _ = writeln!(
        stream,
        "usage: pilot_rng <name>\n       pilot_rng --list\n       pilot_rng --help",
    );
}

fn workload_words() -> u64 {
    match std::env::var("PILOT_RNG_WORDS") {
        Err(std::env::VarError::NotPresent) => 10_000_000,
        Err(std::env::VarError::NotUnicode(_)) => die("PILOT_RNG_WORDS is not valid UTF-8"),
        Ok(s) => match s.parse::<u64>() {
            Ok(v) if v > 0 => v,
            _ => die(&format!(
                "invalid PILOT_RNG_WORDS {s:?} — must be a positive integer"
            )),
        },
    }
}

fn measure<R: Rng>(mut rng: R, n: u64) -> f64 {
    let t0 = Instant::now();
    let mut acc = 0u32;
    for _ in 0..n {
        acc ^= rng.next_u32();
    }
    black_box(acc);
    let elapsed = t0.elapsed().as_secs_f64();
    n as f64 / elapsed / 1_000_000.0 // MW/s
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Flags are only honored as the sole leading argument — `pilot_rng osrng
    // --list`-style trailing flags fall through to normal parsing and error.
    if argv.first().is_some_and(|a| a == "--help" || a == "-h") {
        print_usage(&mut io::stdout());
        return;
    }
    if argv.first().is_some_and(|a| a == "--list") {
        for n in NAMES {
            println!("{n}");
        }
        return;
    }
    let name = match argv.as_slice() {
        [name] => name.to_ascii_lowercase(),
        _ => {
            print_usage(&mut io::stderr());
            std::process::exit(1);
        }
    };

    let n = workload_words();

    let mw_s = match registry::dispatch(&name, Measure(n)) {
        Some(rate) => rate,
        None => {
            eprintln!("unknown RNG: {name}");
            eprintln!("hint: pilot_rng --list");
            std::process::exit(1);
        }
    };

    println!("{mw_s:.6}");
}
