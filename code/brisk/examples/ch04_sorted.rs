//! Chapter 4: the book's day as it came, and the same ticks sorted by
//! instrument and then by kind (each group still in time order), replayed
//! by chapter 3's replay and by this chapter's.
//!
//!   cargo run -q --release --example ch04_sorted -- day.txt   (in code/)
//!   ... -- day.txt --write sorted.txt   (also write the sorted day, for
//!                                         java/LookupReplay.java)
//!
//! The sorted day has the same ticks, so the same work; only the order of
//! the answers to "which instrument?" and "bid, ask or trade?" changes. It
//! gives a different count of crossed books (the bids and asks no longer
//! meet in time order), so a different digest.
//!
//! A third day, "padded", is the day as it came with every number written
//! at a fixed width with leading zeros (the tick's number 5 digits, the
//! pence 4, the quantity 4): the same values, the same answer and digest,
//! and no line or field whose length changes from tick to tick.

use brisk::bench::{Bench, black_box};
use brisk::branch;
use brisk::meter::group;
use brisk::store::{load_soa, replay_soa};
use brisk::ticks::Side;

/// The day's lines sorted by (instrument, kind), stable, so each group is
/// in time order. The comment line stays first.
fn sorted_day(text: &str) -> String {
    let kind = |l: &str| match l.split(',').nth(3) {
        Some("B") => Side::Bid as u8,
        Some("A") => Side::Ask as u8,
        _ => Side::Trade as u8,
    };
    let (head, ticks): (Vec<&str>, Vec<&str>) =
        text.lines().partition(|l| l.starts_with('#'));
    let mut ticks = ticks;
    ticks.sort_by_key(|l| (l.split(',').nth(2).unwrap_or(""), kind(l)));
    let mut out = String::new();
    for l in head.iter().chain(&ticks) {
        out.push_str(l);
        out.push('\n');
    }
    out
}

/// The day with each number zero-padded to a fixed width: "7,...,96.5,300"
/// becomes "00007,...,0096.5,0300". `parse::<u64>` reads "0096" as 96.
fn padded_day(text: &str) -> String {
    let mut out = String::new();
    for l in text.lines() {
        let f: Vec<&str> = l.split(',').collect();
        let (Some((pence, tenths)), 6) =
            (f.get(4).and_then(|p| p.split_once('.')), f.len())
        else {
            out.push_str(l);
            out.push('\n');
            continue;
        };
        let (seq, qty) = (f[0], f[5]);
        out.push_str(&format!(
            "{seq:0>5},{},{},{},{pence:0>4}.{tenths},{qty:0>4}\n",
            f[1], f[2], f[3]
        ));
    }
    out
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: ch04_sorted DAY.txt [--write SORTED.txt]";
    let (path, write) = match &args[..] {
        [p] => (p, None),
        [p, w, out] if w == "--write" => (p, Some(out)),
        _ => return Err(usage.into()),
    };
    let day = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let text = std::str::from_utf8(&day).map_err(|e| format!("{path}: {e}"))?;
    let sorted = sorted_day(text).into_bytes();
    if let Some(out) = write {
        std::fs::write(out, &sorted).map_err(|e| format!("{out}: {e}"))?;
    }
    let padded = padded_day(text).into_bytes();
    let days = [("as it came", &day[..]), ("sorted", &sorted[..])];
    for (name, d) in days {
        let l = replay_soa(&load_soa(d)?);
        println!(
            "{name}: {} ticks, {} quotes, {} trades, {} crossed, digest {:016x}",
            group(l.ticks),
            group(l.quotes),
            group(l.ticks - l.quotes),
            group(l.crossed),
            l.summary().digest()
        );
        if branch::replay(&branch::load(d)?) != l {
            return Err(format!("{name}: the lookup replay's answer differs"));
        }
    }
    let p = branch::replay(&branch::load(&padded)?);
    println!(
        "padded: {} ticks, {} crossed, digest {:016x}, {} bytes",
        group(p.ticks),
        group(p.crossed),
        p.summary().digest(),
        group(padded.len() as u64)
    );
    let b = Bench::from_env();
    let ops = load_soa(&day)?.len() as u64;
    for (name, d) in days {
        let store = load_soa(d)?;
        let ops = store.len() as u64;
        let r = b.run_unflagged(&format!("pass, {name}"), ops, || {
            replay_soa(black_box(&store)).ticks
        });
        println!("{r}");
    }
    for (name, d) in days {
        let r = b.run_unflagged(&format!("soa replay, {name}"), ops, || {
            load_soa(black_box(d)).map(|s| replay_soa(&s).ticks)
        });
        println!("{r}");
    }
    for (name, d) in days {
        let store = load_soa(d)?;
        let r = b.run_unflagged(
            &format!("pass with a select, {name}"),
            ops,
            || branch::replay(black_box(&store)).ticks,
        );
        println!("{r}");
    }
    for (name, d) in days {
        let r = b.run_unflagged(&format!("lookup replay, {name}"), ops, || {
            branch::load(black_box(d)).map(|s| branch::replay(&s).ticks)
        });
        println!("{r}");
    }
    let r = b.run_unflagged("lookup replay, padded", ops, || {
        branch::load(black_box(&padded)).map(|s| branch::replay(&s).ticks)
    });
    println!("{r}");
    Ok(())
}
