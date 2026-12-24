//! Lists the orders in orders files, a record a line, to compare ours with the original's.
//!
//! ```text
//! orders <file.x1>...
//! ```

use stars_formats::{order_log, StarsFile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for path in std::env::args().skip(1) {
        let file = StarsFile::decode(&std::fs::read(&path)?)?;
        println!("{path}");
        for record in order_log(&file).records {
            let bytes: Vec<String> = record.data.iter().map(|b| format!("{b:02x}")).collect();
            println!("  {:?} {}", record.record_type, bytes.join(" "));
        }
    }
    Ok(())
}
