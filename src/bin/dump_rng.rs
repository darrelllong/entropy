//! Stream raw u32 words from a named RNG to stdout.
//!
//! Usage:
//! ```text
//!     dump_rng <name> <count>     write `count` LE u32 words to stdout
//!     dump_rng --list             write the supported names, one per line
//!     dump_rng --help             usage message
//! ```
//!
//! Each output u32 is little-endian; R reads it with
//!   `readBin(con, integer(), n=count, size=4, endian="little")`.
//! `count == 0` is legal and produces empty output.  Names match `pilot_rng`.
//!
//! Exit status: 0 on success, including when the consumer closes the pipe
//! early; 1 on a usage error (a `<name> <count>` call without exactly those
//! two arguments, a non-numeric count, or an unknown name) or a write error.
//! `pilot_rng` and `run_tests` also exit 1 on a usage error; `pilot_rng`
//! prints a single line and is not written for a consumer that closes early.

use std::io::{self, BufWriter, ErrorKind, Write};

use entropy::rng::Rng;

#[path = "common/registry.rs"]
mod registry;
pub use registry::NAMES;

struct Dump(u64);
impl registry::Action for Dump {
    type Output = io::Result<()>;
    fn run<R: Rng>(&self, rng: R) -> Self::Output {
        dump(rng, self.0)
    }
}

fn dump<R: Rng>(mut rng: R, n: u64) -> io::Result<()> {
    let stdout = io::stdout();
    let mut out = BufWriter::with_capacity(1 << 20, stdout.lock());
    for _ in 0..n {
        out.write_all(&rng.next_u32().to_le_bytes())?;
    }
    out.flush()
}

fn dispatch(name: &str, n: u64) -> Result<io::Result<()>, ()> {
    registry::dispatch(name, Dump(n)).ok_or(())
}

fn print_usage(stream: &mut dyn Write) {
    let _ = writeln!(
        stream,
        "usage: dump_rng <name> <count>\n       dump_rng --list\n       dump_rng --help",
    );
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Flags are only honored as the sole leading argument — `dump_rng osrng
    // --list`-style trailing flags fall through to normal parsing and error.
    if argv.first().is_some_and(|a| a == "--help" || a == "-h") {
        print_usage(&mut io::stdout());
        return;
    }
    if argv.first().is_some_and(|a| a == "--list") {
        let stdout = io::stdout();
        let mut out = stdout.lock();
        for n in NAMES {
            let _ = writeln!(out, "{n}");
        }
        return;
    }
    if argv.len() != 2 {
        print_usage(&mut io::stderr());
        std::process::exit(1);
    }
    let name = argv[0].to_ascii_lowercase();
    let count: u64 = match argv[1].parse() {
        Ok(c) => c,
        Err(_) => {
            eprintln!(
                "dump_rng: count must be a non-negative integer, got {:?}",
                argv[1]
            );
            std::process::exit(1);
        }
    };

    match dispatch(&name, count) {
        Ok(Ok(())) => {}
        Ok(Err(e)) if e.kind() == ErrorKind::BrokenPipe => {
            // Consumer closed our stdout early — normal for `head`/R early-stop.
        }
        Ok(Err(e)) => {
            eprintln!("dump_rng: write error: {e}");
            std::process::exit(1);
        }
        Err(()) => {
            eprintln!("dump_rng: unknown RNG: {name}");
            eprintln!("hint: dump_rng --list");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_sorted_meaningfully() {
        let mut sorted = NAMES.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), NAMES.len(), "duplicate name in NAMES");
    }

    #[test]
    fn every_name_is_dispatchable_with_zero_words() {
        // count=0 exercises the dispatch & constructor for each generator
        // without paying any RNG output cost.  Validates that adding a name
        // to NAMES without a matching match-arm trips the test, and that
        // all constructors run without panicking.
        for &n in NAMES {
            match dispatch(n, 0) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => panic!("dispatch({n}, 0) failed I/O: {e}"),
                Err(()) => panic!("dispatch({n}, 0) returned UnknownName"),
            }
        }
    }

    #[test]
    fn dispatch_rejects_unknown_name() {
        assert!(dispatch("not_a_real_rng", 0).is_err());
    }
}
