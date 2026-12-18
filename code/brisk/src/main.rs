//! brisk: one program, one subcommand per idea. A chapter adds its command
//! as one more row of COMMANDS; nothing else here changes.

use std::process::ExitCode;

/// A subcommand: it gets the words after its name and returns a message
/// for the reader if it fails.
type Run = fn(&[String]) -> Result<(), String>;

/// (name, one line of help, the function). Chapters add rows here.
const COMMANDS: &[(&str, &str, Run)] = &[
    (
        "gen",
        "write the synthetic day: brisk gen --size 64M [--text] FILE",
        brisk::ticks::gen_main,
    ),
    (
        "replay",
        "replay a text tick file and time it (--bench: 7 runs; --in-place; --store aos|soa; --lookup; --scan; --threads N; --rings; --owner; --all)",
        brisk::replay::main,
    ),
    (
        "live",
        "play a text tick file live, a tick due every µs, and print each tick's wait as percentiles (--bench: the chapter's seven ways; --every64; --wait spin|yield|park; --naive; --stall; --sent)",
        brisk::live::main,
    ),
    (
        "meter",
        "check the meter on a loop of known instructions and cycles",
        meter_main,
    ),
    (
        "quiz",
        "the chapter's questions, offline: brisk quiz ch01",
        brisk::quiz::main,
    ),
];

/// `brisk meter`: where the counters come from, and a loop whose counts
/// are known in advance (meter::add_chain: 10 instructions and 8 cycles an
/// iteration), so the reader sees the meter tell the truth.
fn meter_main(args: &[String]) -> Result<(), String> {
    use brisk::bench::black_box;
    use brisk::meter::{ADD_CHAIN_EXACT, add_chain, availability, group};
    let n: u64 = match args.first() {
        Some(a) => a.parse().map_err(|_| format!("{a:?}: not a number"))?,
        None => 100_000_000,
    };
    match availability() {
        Ok(src) => println!("counters: {src}"),
        Err(why) => println!("{why}"),
    }
    brisk::bench::prefer_fast_cores();
    // one untimed run first: a program starts on whichever core macOS
    // chose, and moves to a P core only after it asks
    black_box(add_chain(black_box(n)));
    let (_, r) = brisk::meter::measure(|| add_chain(black_box(n)));
    println!("{} iterations of 8 dependent adds: {r}", group(n));
    if let (Some(i), Some(c)) = (r.instructions(), r.cycles()) {
        println!(
            "per iteration: {:.3} instructions, {:.3} cycles{}",
            i as f64 / n as f64,
            c as f64 / n as f64,
            if ADD_CHAIN_EXACT {
                " (expected: 10 and 8)"
            } else {
                ""
            }
        );
    }
    if let Some(g) = r.ghz() {
        println!("clock: {g:.2} GHz (cycles / nanoseconds)");
    }
    Ok(())
}

fn usage() {
    println!(
        "brisk {}: Fennick & Rowe's tick replay, made fast",
        brisk::VERSION
    );
    println!();
    println!("usage: brisk COMMAND [ARGS...]");
    println!();
    for (name, help, _) in COMMANDS {
        println!("  {name:<10} {help}");
    }
    println!("  {:<10} print the version", "--version");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("help" | "-h" | "--help") => {
            usage();
            ExitCode::SUCCESS
        }
        Some("--version" | "-V" | "version") => {
            println!("brisk {}", brisk::VERSION);
            ExitCode::SUCCESS
        }
        Some(name) => match COMMANDS.iter().find(|c| c.0 == name) {
            Some((_, _, run)) => match run(&args[1..]) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("brisk {name}: {e}");
                    ExitCode::from(1)
                }
            },
            None => {
                eprintln!("brisk: no command {name:?} (try: brisk help)");
                ExitCode::from(2)
            }
        },
    }
}
