//! The game's texts, read out of its executable, release 2.60i.
//!
//! `PszGetCompressedString`, `PszGetCompressedMessage` and `CchTutorString` each read a table of their
//! own, all three coded alike and laid out one part after the other in one segment:
//!
//! | part | what |
//! |------|------|
//! | characters | the alphabet, the most used letters first |
//! | blocks | a word for every sixty-four texts: where their nibbles start in the data |
//! | lengths | a byte for every text: how many nibbles it has |
//! | data | the nibbles, the high one of a byte first |
//!
//! Each nibble of a text adds to a running sum. One that is not `0xf` then takes the character at that
//! sum and clears it, so `0xf` reaches past the sixteen characters a nibble could name on its own.
//!
//! Nothing of this is in the repository: the texts are read from a copy of the original.

use crate::resources::segment_offset;

/// One table of texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table {
    segment: u16,
    characters: usize,
    blocks: usize,
    lengths: usize,
    /// How many texts there are.
    pub count: usize,
}

/// Captions, questions, explanations and everything else that is not one of the other two.
pub const STRINGS: Table = Table {
    segment: 0x1038,
    characters: 0x38,
    blocks: 0x8c,
    lengths: 0xb6,
    count: 1313,
};

/// The year's news, by message number.
pub const MESSAGES: Table = Table {
    segment: 0x1028,
    characters: 0xff5,
    blocks: 0x103d,
    lengths: 0x104b,
    count: 385,
};

/// The tutorial, eight paragraphs to a page.
pub const TUTORIAL: Table = Table {
    segment: 0x10f0,
    characters: 0x20a,
    blocks: 0x256,
    lengths: 0x26a,
    count: crate::tutorial::PARAGRAPHS,
};

impl Table {
    /// Every text of the table, or `None` when `exe` is not release 2.60i.
    #[must_use]
    pub fn read(&self, exe: &[u8]) -> Option<Vec<String>> {
        let (at, length) = segment_offset(exe, self.segment)?;
        let segment = exe.get(at..at + length)?;
        (0..self.count).map(|i| self.text(segment, i)).collect()
    }

    fn text(&self, segment: &[u8], index: usize) -> Option<String> {
        let (block, within) = (index / 64, index % 64);
        let lengths = segment.get(self.lengths + block * 64..)?;
        let before: usize = lengths[..within].iter().map(|n| usize::from(*n)).sum();
        let count = usize::from(*lengths.get(within)?);
        let start = segment.get(self.blocks + block * 2..self.blocks + block * 2 + 2)?;
        let data = self.lengths + self.count;
        let first = (data + usize::from(u16::from_le_bytes([start[0], start[1]]))) * 2 + before;

        let mut text = String::new();
        let mut sum = 0;
        for at in first..first + count {
            let byte = *segment.get(at / 2)?;
            let nibble = if at % 2 == 0 { byte >> 4 } else { byte & 0xf };
            sum += usize::from(nibble);
            if nibble != 0xf {
                text.push(crate::strings::windows_1252(
                    *segment.get(self.characters + sum)?,
                ));
                sum = 0;
            }
        }
        Some(text)
    }
}
