//! Compare a new game made with tools/reference/oracle.c.
//! compare_new folder base seed slots [difficulty]
//! compare_new folder base tutorial
//! Slots are the wizard bytes printed by the oracle. Set STARS_EXE for names.
use stars_core::{
    host, newgame, opponents, presets, Density, NewGame, NewPlayer, Rng, Size, StartDistance,
};
use stars_formats::{game_flag, resources::pack::Pack, StarsFile, Universe};
use std::{env, fs, path::Path, process::ExitCode};

type Failure = Box<dyn std::error::Error>;

fn compare<T: std::fmt::Debug + PartialEq>(name: &str, original: &[T], port: &[T]) -> bool {
    if original == port {
        return true;
    }
    let i = original
        .iter()
        .zip(port)
        .take_while(|(a, b)| a == b)
        .count();
    println!(
        "{name}[{i}] original {:?} port {:?}",
        original.get(i),
        port.get(i)
    );
    false
}

fn records(name: &str, original: &[u8], port: &[u8]) -> Result<bool, Failure> {
    let a = StarsFile::decode(original)?;
    let b = StarsFile::decode(port)?;
    let mut ok = compare(&format!("{name} header"), &original[..18], &port[..18]);
    for (i, (x, y)) in a.blocks.iter().zip(&b.blocks).enumerate() {
        if x != y {
            ok = false;
            if env::var_os("DETAIL").is_some() {
                println!(
                    "{name} {i}: {} {:?} vs {} {:?}",
                    x.type_id, x.data, y.type_id, y.data
                );
                continue;
            }
            if x.type_id != y.type_id {
                println!("{name}[{i}] type {} vs {}", x.type_id, y.type_id);
            } else {
                compare(&format!("{name}[{i}] type {}", x.type_id), &x.data, &y.data);
            }
            if i != 0 {
                break;
            }
        }
    }
    Ok(compare(name, &[a.blocks.len()], &[b.blocks.len()])
        & ok
        & compare(&format!("{name} bytes"), original, port))
}

fn main() -> Result<ExitCode, Failure> {
    let args: Vec<_> = env::args().collect();
    let [_, folder, base, mode, options @ ..] = args.as_slice() else {
        return Err("compare_new folder base seed slots [difficulty]".into());
    };
    let path = |ext: &str| Path::new(folder).join(format!("{base}.{ext}"));
    let tutorial = mode == "tutorial";
    let (seed, slots, rest) = if tutorial {
        (newgame::tutorial().1, "", options)
    } else {
        let (slots, rest) = options.split_first().ok_or("missing seats")?;
        (mode.parse()?, slots.as_str(), rest)
    };
    let xy = fs::read(path("XY"))?;
    let original = Universe::decode(&xy)?;
    let info = original.game()?;
    let flag = |bit| info.flags & bit != 0;
    let mut new = NewGame {
        name: "Test".to_owned(),
        id: seed,
        size: Size::ALL[usize::try_from(info.size)?],
        density: Density::ALL[usize::try_from(info.density)?],
        start_distance: StartDistance::ALL
            .get(usize::try_from(info.start_distance)?)
            .copied()
            .ok_or("distance")?,
        clumping: flag(game_flag::CLUMPING),
        unlimited_minerals: flag(game_flag::EXTRA_FUEL),
        slow_tech: flag(game_flag::SLOW_TECH),
        public_scores: flag(game_flag::VIS_SCORES),
        computer_alliances: flag(game_flag::AIS_BAND),
        random_events: !flag(game_flag::NO_RANDOM),
        accelerated: flag(game_flag::BBS_PLAY),
        players: Vec::new(),
        ..NewGame::default()
    };
    if let Ok(hex) = env::var("VICTORY") {
        if hex.len() != 24 || !hex.is_ascii() {
            return Err("VICTORY needs 12 bytes in hex".into());
        }
        let mut victory = [0; 12];
        for (i, byte) in victory.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)?;
        }
        new.victory = Some(victory);
    }
    let mut emblems = Vec::new();
    let mut rng = Rng::randomize(seed);
    let mut ok = true;
    let pack = Pack::from_original(&fs::read(env::var("STARS_EXE")?)?, Vec::new())?;
    if let Some(level) = rest.first() {
        let level: usize = level.parse()?;
        new.name = pack
            .string(0x1c7 + u16::try_from(5 * level)? + u16::try_from(info.size)?)
            .to_owned();
        new.start_distance = if level < 2 {
            StartDistance::Moderate
        } else {
            StartDistance::Farther
        };
        new.density = Density::Normal;
        new.computer_alliances = level == 3;
        let opponents = newgame::simple_game_opponents(new.size, level, &mut rng);
        let mut dealt = String::from("01");
        for (kind, strength) in opponents {
            use std::fmt::Write;
            write!(
                dealt,
                "{:02x}",
                3 + 4 * kind.unwrap_or(6) + 32 * strength.unwrap_or(4)
            )?;
        }
        println!("dealt:{dealt}");
        ok &= dealt == slots.trim_end_matches("00");
    }
    let (pairs, tail) = slots.as_bytes().as_chunks::<2>();
    if !tail.is_empty() || pairs.len() > 16 {
        return Err("expected up to 16 two-digit seat bytes".into());
    }
    for pair in pairs {
        let slot = usize::from_str_radix(std::str::from_utf8(pair)?, 16)?;
        if slot == 0 {
            break;
        }
        let kind = (slot >> 2) & 7;
        if slot & 3 == 1 {
            let p = presets::preset(kind).ok_or("preset")?;
            new.players.push(NewPlayer {
                race: p.race.clone(),
                name: p.name.into(),
                plural_name: p.plural.into(),
                control: stars_core::ai::Control::Human,
                password: 0,
            });
            emblems.push(Some(p.emblem));
        } else if slot & 3 == 2 {
            let mut race = stars_core::Race::humanoid();
            race.pct_ideal_growth = 14;
            race.attrs[stars_core::race::RaceStat::UseLeftover as usize] = i16::try_from(kind)?;
            let bytes = stars_core::save::race_file(
                &race,
                &format!("Custom{kind}"),
                &format!("Custom{kind}s"),
                20 + u8::try_from(kind)?,
            )?;
            let (player, emblem) = host::read_race(&bytes)?;
            new.players.push(player);
            emblems.push(Some(emblem));
        } else {
            new.players.push(
                opponents::choose(
                    (kind < 6).then_some(kind),
                    (slot < 128).then_some(slot >> 5),
                    &mut rng,
                )
                .ok_or("opponent")?
                .as_player(),
            );
            emblems.push(None);
        }
    }
    let resources = host::Resources::from_pack(&pack)?;
    if tutorial {
        new = newgame::tutorial().0;
    }
    let files = if rng == Rng::randomize(seed) {
        host::new_game(&new, &emblems, seed, &resources)?
    } else {
        host::new_game_with_rng(&new, &emblems, &mut rng, &resources)?
    };
    if let Some(trace) = env::var_os("PORT_TRACE") {
        let lines = stars_core::rng::DRAWS.with_borrow(|draws| {
            draws
                .iter()
                .map(|(n, at)| format!("{n} {at}\n"))
                .collect::<String>()
        });
        fs::write(trace, lines)?;
    }
    let made = Universe::decode(&files.universe)?;
    ok &= compare("XY header", &xy[..18], &files.universe[..18]);
    ok &= compare("game", &original.game_info, &made.game_info);
    ok &= compare("planet", &original.planets, &made.planets);
    ok &= compare("trailer", &original.trailer, &made.trailer);
    ok &= compare("XY bytes", &xy, &files.universe);
    ok &= records("HST", &fs::read(path("HST"))?, &files.host)?;
    for (i, turn) in files.turns.iter().enumerate() {
        let m = format!("M{}", i + 1);
        ok &= records(&m, &fs::read(path(&m))?, turn)?;
        let h = format!("H{}", i + 1);
        match (path(&h).exists(), &files.histories[i]) {
            (true, Some(bytes)) => ok &= records(&h, &fs::read(path(&h))?, bytes)?,
            (false, None) => (),
            _ => {
                println!("{h} presence differs");
                ok = false;
            }
        }
    }
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
