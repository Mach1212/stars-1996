//! Lays every topic of the Player's Guide out and reports whatever the guide does not understand:
//! topics that do not read, fonts and pictures it cannot draw, jumps that lead nowhere, text that
//! falls outside the page.
//!
//! ```text
//! guide_check <folder with STARS.exe and STARS!.HLP> [width]
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use stars_client::guide::check::{check, Report};
use stars_formats::help::HelpFile;

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [original, rest @ ..] = args.as_slice() else {
        return Err("usage: guide_check <original> [width]".into());
    };
    let width = rest.first().map_or(Ok(686), |w| w.parse::<i32>())?;
    let help = std::fs::read(Path::new(original).join("STARS!.HLP"))?;
    let file = HelpFile::read(help)?;
    let Report {
        topics,
        pictures,
        complaints,
    } = check(file, width);
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for complaint in &complaints {
        *counts.entry(complaint.kind).or_default() += 1;
        println!(
            "{:#x} {}: {} {}",
            complaint.topic, complaint.title, complaint.kind, complaint.detail
        );
    }
    println!(
        "{topics} topics laid out, {pictures} pictures drawn, {} complaints",
        complaints.len()
    );
    for (kind, count) in counts {
        println!("  {count} {kind}");
    }
    Ok(())
}
