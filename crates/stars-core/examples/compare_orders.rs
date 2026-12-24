//! cargo run -p stars-core --features trace --example compare_orders -- BEFORE AFTER GAME SEED [ORACLE_TRACE]
//!
//! Use the uppercase names the oracle expects. AFTER is a copy of BEFORE
//! processed with `oracle ... orders SEED`. Neither folder is modified.
//! Exit 1 on a record or draw-limit mismatch.
//! Set STARS_EXE to the 2.60i executable for starbase fittings and names.

use stars_core::ai::{orders::PlayerFiles, Control};
use stars_core::rng::DRAWS;
use stars_core::GameState;
use stars_formats::{order_log, StarsFile, Universe};
use std::{fs, path::Path, process::ExitCode};

type Failure = Box<dyn std::error::Error>;

fn trace(path: &str, owners: &[usize]) -> Result<bool, Failure> {
    let original = fs::read_to_string(path)?;
    let lines: Vec<_> = original.lines().collect();
    DRAWS.with_borrow(|draws| {
        let mut same = true;
        for i in 0..lines.len().max(draws.len()) {
            let expected = lines.get(i).copied();
            let limit = expected
                .map(|line| {
                    line.split_whitespace()
                        .next()
                        .ok_or("empty trace line")?
                        .parse::<i16>()
                        .map_err(Failure::from)
                })
                .transpose()?;
            let actual = draws.get(i).zip(owners.get(i));
            let equal = limit == actual.map(|(d, _)| d.0);
            same &= equal;
            let ours = actual.map_or_else(
                || "-".to_owned(),
                |((n, at), owner)| format!("P{owner} {n} {}:{}", at.file(), at.line()),
            );
            println!(
                "draw {} {} {ours} | {}",
                i + 1,
                if equal { "=" } else { "!" },
                expected.unwrap_or("-")
            );
        }
        Ok(same)
    })
}

fn main() -> Result<ExitCode, Failure> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [before, after, base, seed, extra @ ..] = args.as_slice() else {
        return Err("expected BEFORE AFTER BASE SEED [ORACLE_TRACE]".into());
    };
    if extra.len() > 1 {
        return Err("too many arguments".into());
    }
    let input = |ext: &str| Path::new(before).join(format!("{base}.{ext}"));
    let (host, _) = GameState::from_file(&StarsFile::decode(&fs::read(input("HST"))?)?);
    let mut run =
        stars_core::ai::orders::OrderRun::with_host_fleets(seed.parse()?, host.fleets.len());
    let universe = Universe::decode(&fs::read(input("XY"))?)?;
    let starbases = std::env::var_os("STARS_EXE")
        .map(|path| -> Result<_, Failure> {
            stars_core::ai::starbases::Catalogue::read(&fs::read(path)?)
                .ok_or_else(|| "invalid 2.60i catalogue".into())
        })
        .transpose()?;
    let mut same = true;
    let mut owners = Vec::new();
    for (i, player) in host.players.iter().enumerate() {
        let Control::Computer {
            personality,
            skill_bits,
        } = player.control
        else {
            continue;
        };
        let n = i + 1;
        let x = format!("X{n}");
        if input(&x).try_exists()? {
            continue;
        }
        let turn = StarsFile::decode(&fs::read(input(&format!("M{n}")))?)?;
        if usize::from(turn.latest_segment().header.player) != i {
            return Err(format!("wrong player in M{n}").into());
        }
        let h = input(&format!("H{n}"));
        let history = if h.try_exists()? {
            Some(StarsFile::decode(&fs::read(h)?)?)
        } else {
            None
        };
        let files = PlayerFiles {
            starbases: starbases.as_ref(),
            universe: &universe,
            turn: &turn,
            history: history.as_ref(),
            control: player.control,
        };
        let ours = files.orders(&mut run)?.records;
        let end = DRAWS.with_borrow(Vec::len);
        let count = end - owners.len();
        owners.resize(end, n);
        let path = Path::new(after).join(format!("{base}.{x}"));
        let theirs = order_log(&StarsFile::decode(&fs::read(path)?)?).records;
        let matched = ours.iter().zip(&theirs).take_while(|(a, b)| a == b).count();
        let equal = ours == theirs;
        same &= equal;
        println!(
            "P{n} {} {skill_bits} {} prefix={matched} ours={} original={} draws={count}",
            personality.map_or("unknown", |kind| kind.name()),
            if equal { "OK" } else { "DIFF" },
            ours.len(),
            theirs.len()
        );
        if !equal {
            println!(
                "  record {} {:?} | {:?}",
                matched + 1,
                ours.get(matched),
                theirs.get(matched)
            );
        }
    }
    if let Some(path) = extra.first() {
        same &= trace(path, &owners)?;
    }
    Ok(if same {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
