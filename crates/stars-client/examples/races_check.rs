//! Writes forty races made of random wizard choices as race files, with the points the wizard shows.

use stars_client::race_wizard::Subject;
use stars_core::race::{adjust_hab_range, lrt, RaceStat, STAT_MAX, STAT_MIN};

struct Lcg(u64);

impl Lcg {
    fn next(&mut self, n: i64) -> i64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        i64::try_from((self.0 >> 33) % u64::try_from(n.max(1)).unwrap_or(1)).unwrap_or(0)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args()
        .nth(1)
        .ok_or("usage: races_check <folder>")?;
    let mut rng = Lcg(0x5eed);
    for i in 0..40 {
        let mut subject = Subject::preset(usize::try_from(rng.next(7)).unwrap_or(0));
        let race = &mut subject.race;
        race.attrs[RaceStat::MajorAdv as usize] = i16::try_from(rng.next(10)).unwrap_or(0);
        for bit in lrt::ALL {
            if rng.next(4) == 0 {
                race.lrt_bits |= 1 << bit;
            }
        }
        if rng.next(3) == 0 {
            race.lrt_bits |= 1 << lrt::TECH3;
        }
        if rng.next(3) == 0 {
            race.lrt_bits |= 1 << lrt::CHEAP_FACT;
        }
        for stat in 0..7 {
            let span = i64::from(STAT_MAX[stat] - STAT_MIN[stat]) + 1;
            race.attrs[stat] = STAT_MIN[stat] + i16::try_from(rng.next(span)).unwrap_or(0);
        }
        race.attrs[RaceStat::UseLeftover as usize] = i16::try_from(rng.next(5)).unwrap_or(0);
        for field in 8..14 {
            race.attrs[field] = i16::try_from(rng.next(3)).unwrap_or(1);
        }
        for axis in 0..3 {
            if rng.next(6) == 0 {
                race.env_min[axis] = -1;
                race.env_max[axis] = -1;
                race.env_center[axis] = -1;
                continue;
            }
            let (mut low, mut high) = (race.env_min[axis], race.env_max[axis]);
            if high < 0 {
                continue;
            }
            for _ in 0..rng.next(12) {
                let step = i8::try_from(rng.next(21) - 10).unwrap_or(0);
                (low, high) = if rng.next(2) == 0 {
                    adjust_hab_range(low, high, step, 0)
                } else {
                    adjust_hab_range(low, high, 0, step)
                };
            }
            race.env_min[axis] = low;
            race.env_max[axis] = high;
            race.env_center[axis] = low + (high - low) / 2;
        }
        race.pct_ideal_growth = i8::try_from(1 + rng.next(20)).unwrap_or(15);
        subject.name = format!("Test{i:02}");
        subject.plural = format!("Test{i:02}s");
        subject.logo = u8::try_from(rng.next(32)).unwrap_or(0);
        let name = format!("T{i:02}.R1");
        std::fs::write(format!("{folder}/{name}"), subject.file_bytes()?)?;
        println!("{name} {}", subject.points());
    }
    Ok(())
}
