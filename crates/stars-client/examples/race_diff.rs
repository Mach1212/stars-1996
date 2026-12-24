//! Compares race files the original wrote with ours: decrypted record bytes, and ours rewritten
//! under the original's header.

use stars_core::save::race_file_with_header;
use stars_formats::{PlayerRecord, RaceRecord, StarsFile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [ours, theirs] = args.as_slice() else {
        return Err("usage: race_diff <ours.r1> <theirs.r1>".into());
    };
    let (ours, theirs) = (std::fs::read(ours)?, std::fs::read(theirs)?);
    let (a, b) = (StarsFile::decode(&ours)?, StarsFile::decode(&theirs)?);
    let block = |f: &StarsFile| {
        f.blocks
            .iter()
            .find(|b| b.type_id == 6)
            .map(|b| b.data.clone())
    };
    let (pa, pb) = (block(&a).unwrap_or_default(), block(&b).unwrap_or_default());
    let differing: Vec<usize> = (0..pa.len().max(pb.len()))
        .filter(|i| pa.get(*i) != pb.get(*i))
        .collect();
    let r = RaceRecord::from_payload(&pa)?;
    let race = stars_core::load::race_from_record(&r);
    println!(
        "{race:?} points {}",
        stars_core::advantage::advantage_points(&race)
    );
    println!(
        "payload {} vs {} bytes, {} differ at {:?}",
        pa.len(),
        pb.len(),
        differing.len(),
        differing
    );
    let record = RaceRecord::from_payload(&pa)?;
    let player = PlayerRecord::from_payload(&pa)?;
    let rewritten = race_file_with_header(&b.header, &record, player.logo)?;
    println!(
        "ours under their header: {} bytes, {}",
        rewritten.len(),
        if rewritten == theirs {
            "IDENTICAL"
        } else {
            "DIFFERENT"
        }
    );
    if rewritten != theirs {
        let d: Vec<usize> = (0..rewritten.len().max(theirs.len()))
            .filter(|i| rewritten.get(*i) != theirs.get(*i))
            .collect();
        println!("  differing bytes {:?}", d);
        println!("  ours   {:02x?}", &rewritten[..20.min(rewritten.len())]);
        println!("  theirs {:02x?}", &theirs[..20.min(theirs.len())]);
    }
    Ok(())
}
