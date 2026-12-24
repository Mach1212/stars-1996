//! What the client needs of the original, in one file: its pictures, cursors, dialogs, menus, texts and
//! help, taken out of a copy of `STARS.exe` and `STARS!.HLP`.

use super::text::{MESSAGES, STRINGS, TUTORIAL};
use super::window::{read_dialog, read_menu, Dialog, MenuItem};
use super::{
    read_dib_recoloured, read_masked, resources, u16_at, Image, Name, RT_BITMAP, RT_CURSOR, RT_ICON,
};
use crate::{FormatError, Result};

const RT_MENU: u16 = 4;
const RT_DIALOG: u16 = 5;
const RT_GROUP_CURSOR: u16 = 12;
const RT_GROUP_ICON: u16 = 14;
/// The files the tutorial starts from.
const TUTORIAL_FILES: [u16; 3] = [10000, 10002, 10004];
const KINDS: [u16; 10] = [
    RT_CURSOR,
    RT_BITMAP,
    RT_ICON,
    RT_MENU,
    RT_DIALOG,
    RT_GROUP_CURSOR,
    RT_GROUP_ICON,
    TUTORIAL_FILES[0],
    TUTORIAL_FILES[1],
    TUTORIAL_FILES[2],
];

const MAGIC: &[u8; 8] = b"STARSPK1";
// Private entries keep the pack readable by clients that only need the UI.
const HOST_DATA: u16 = 0xfffe;

fn host_entries(exe: &[u8]) -> Option<Vec<(u16, Name, Vec<u8>)>> {
    let segment = |selector| {
        let (start, len) = super::segment_offset(exe, selector)?;
        exe.get(start..start + len)
    };
    let data = segment(0x1110)?;
    let mut entries = vec![(
        HOST_DATA,
        Name::Id(0),
        segment(0x1088)?.get(0x30b..0x366)?.to_vec(),
    )];
    // The wizard indexes two arrays of near pointers in DGROUP (15:706f).
    for (at, count) in [(0x13de, 24), (0xa42, 6)] {
        for index in 0..count {
            let offset = usize::from(u16_at(data, at + 2 * index)?);
            let rest = data.get(offset..)?;
            let end = rest.iter().position(|&b| b == 0)?;
            let text: String = rest[..end]
                .iter()
                .copied()
                .map(crate::strings::windows_1252)
                .collect();
            entries.push((
                HOST_DATA,
                Name::Id(u16::try_from(entries.len()).ok()?),
                text.into_bytes(),
            ));
        }
    }
    Some(entries)
}

/// The original's pictures, windows and texts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pack {
    resources: Vec<(u16, Name, Vec<u8>)>,
    strings: Vec<String>,
    messages: Vec<String>,
    tutorial: Vec<String>,
    help: Vec<u8>,
}

/// A mouse pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub image: Image,
    /// The pixel that points.
    pub hot: (u16, u16),
}

impl Pack {
    /// Takes it out of the program and the help file of release 2.60i.
    ///
    /// # Errors
    /// When `exe` is another program or another release.
    pub fn from_original(exe: &[u8], help: Vec<u8>) -> Result<Self> {
        let other = || FormatError::Malformed("this is not STARS.exe 2.60i".to_string());
        let kept = |resource: &super::Resource| resource.kind.id().filter(|k| KINDS.contains(k));
        let mut resources: Vec<_> = resources(exe)?
            .into_iter()
            .filter_map(|r| Some((kept(&r)?, r.name.clone(), r.data(exe)?.to_vec())))
            .collect();
        resources.extend(host_entries(exe).ok_or_else(other)?);
        let pack = Self {
            resources,
            strings: STRINGS.read(exe).ok_or_else(other)?,
            messages: MESSAGES.read(exe).ok_or_else(other)?,
            tutorial: TUTORIAL.read(exe).ok_or_else(other)?,
            help,
        };
        // Another release has its texts elsewhere, and what is here then is no text.
        let texts = pack.strings.iter().chain(&pack.messages);
        let readable = |text: &String| text.chars().all(|c| !c.is_control() || c.is_whitespace());
        if texts.clone().all(readable) && pack.string(ARIAL) == "Arial" {
            Ok(pack)
        } else {
            Err(other())
        }
    }

    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        put_count(&mut out, self.resources.len());
        for (kind, name, data) in &self.resources {
            out.extend(kind.to_le_bytes());
            match name {
                Name::Id(id) => {
                    out.push(0);
                    out.extend(id.to_le_bytes());
                }
                Name::Text(text) => {
                    out.push(1);
                    put(&mut out, text.as_bytes());
                }
            }
            put(&mut out, data);
        }
        for texts in [&self.strings, &self.messages, &self.tutorial] {
            put_count(&mut out, texts.len());
            for text in texts {
                put(&mut out, text.as_bytes());
            }
        }
        put(&mut out, &self.help);
        out
    }

    /// Reads what [`Self::to_bytes`] wrote.
    ///
    /// # Errors
    /// When it is something else, or is cut short.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut rest = bytes
            .strip_prefix(MAGIC)
            .ok_or_else(|| malformed("this is not a pack"))?;
        let mut resources = Vec::new();
        for _ in 0..take_count(&mut rest)? {
            let kind = take_word(&mut rest)?;
            let name = match take(&mut rest, 1)? {
                [0] => Name::Id(take_word(&mut rest)?),
                _ => Name::Text(take_text(&mut rest)?),
            };
            let length = take_count(&mut rest)?;
            resources.push((kind, name, take(&mut rest, length)?.to_vec()));
        }
        let mut texts = || {
            let count = take_count(&mut rest)?;
            (0..count)
                .map(|_| take_text(&mut rest))
                .collect::<Result<_>>()
        };
        let (strings, messages, tutorial) = (texts()?, texts()?, texts()?);
        let length = take_count(&mut rest)?;
        let help = take(&mut rest, length)?.to_vec();
        Ok(Self {
            resources,
            strings,
            messages,
            tutorial,
            help,
        })
    }

    /// The starbase fitting tables, including the six Macinti entries.
    ///
    /// # Errors
    /// Older packs do not contain host data.
    pub fn starbase_tables(&self) -> Result<&[u8]> {
        self.data(HOST_DATA, &Name::Id(0))
    }

    /// The fresh Win16 heap reuses bitmap 449's storage for waypoint lists.
    /// Only the three bits left untouched by fleet creation are needed.
    ///
    /// # Errors
    /// When the pack lacks the bitmap.
    pub fn waypoint_flags(&self) -> Result<Vec<u8>> {
        let bytes = self.data(RT_BITMAP, &Name::Id(449))?;
        let heap = bytes
            .get(146_285..)
            .ok_or_else(|| malformed("short bitmap 449"))?;
        Ok(heap.iter().take(81_920).map(|b| b & 0xe0).collect())
    }

    /// The twenty-four random race names followed by the six computer names.
    ///
    /// # Errors
    /// When the pack predates host data or a name is malformed.
    pub fn race_names(&self) -> Result<Vec<String>> {
        (1..=30)
            .map(|id| {
                let bytes = self.data(HOST_DATA, &Name::Id(id))?;
                std::str::from_utf8(bytes)
                    .map(str::to_owned)
                    .map_err(|_| malformed("invalid race name"))
            })
            .collect()
    }

    fn data(&self, kind: u16, name: &Name) -> Result<&[u8]> {
        let mut all = self.resources.iter();
        all.find(|(k, n, _)| *k == kind && n.matches(name))
            .map(|(_, _, data)| data.as_slice())
            .ok_or_else(|| malformed(&format!("there is no resource {name:?} of kind {kind}")))
    }

    /// # Errors
    /// When there is no such picture, as for everything else that is asked for by name here.
    pub fn bitmap(&self, name: &Name) -> Result<Image> {
        self.bitmap_recoloured(name, &[])
    }

    /// A picture with some colors of its table replaced.
    ///
    /// # Errors
    /// When there is no such picture.
    pub fn bitmap_recoloured(&self, name: &Name, colours: &[(usize, [u8; 3])]) -> Result<Image> {
        read_dib_recoloured(self.data(RT_BITMAP, name)?, colours)
    }

    /// # Errors
    /// When there is no such icon.
    pub fn icon(&self, name: &str) -> Result<Image> {
        read_masked(self.image_of(RT_GROUP_ICON, RT_ICON, name)?)
    }

    /// # Errors
    /// When there is no such pointer.
    pub fn cursor(&self, name: &Name) -> Result<Cursor> {
        let group = self.data(RT_GROUP_CURSOR, name)?;
        let id = u16_at(group, 6 + 12).ok_or_else(|| malformed("a cursor without an image"))?;
        let data = self.data(RT_CURSOR, &Name::Id(id))?;
        let word = |at| u16_at(data, at).ok_or_else(|| malformed("a cursor that ends early"));
        Ok(Cursor {
            hot: (word(0)?, word(2)?),
            image: read_masked(&data[4..])?,
        })
    }

    fn image_of(&self, group: u16, kind: u16, name: &str) -> Result<&[u8]> {
        let group = self.data(group, &Name::Text(name.to_string()))?;
        let id = u16_at(group, 6 + 12).ok_or_else(|| malformed("a group without an image"))?;
        self.data(kind, &Name::Id(id))
    }

    /// # Errors
    /// When there is no such dialog.
    pub fn dialog(&self, id: u16) -> Result<Dialog> {
        read_dialog(self.data(RT_DIALOG, &Name::Id(id))?)
    }

    /// The menu of the main window.
    ///
    /// # Errors
    /// When there is none.
    pub fn menu(&self) -> Result<Vec<MenuItem>> {
        let mut all = self.resources.iter();
        let menu = all.find(|(kind, _, _)| *kind == RT_MENU);
        let (_, _, data) = menu.ok_or_else(|| malformed("there is no menu"))?;
        read_menu(data)
    }

    /// The host's, the first player's and the second player's file the tutorial starts with.
    ///
    /// # Errors
    /// When one is missing.
    pub fn tutorial_files(&self) -> Result<[&[u8]; 3]> {
        let mut files = [&[][..]; 3];
        for (file, wanted) in files.iter_mut().zip(TUTORIAL_FILES) {
            let mut all = self.resources.iter();
            let found = all.find(|(kind, _, _)| *kind == wanted);
            (_, _, *file) = found
                .map(|(k, n, data)| (k, n, data.as_slice()))
                .ok_or_else(|| malformed("a tutorial file is missing"))?;
        }
        Ok(files)
    }

    /// A text by its number, or nothing when there is none.
    #[must_use]
    pub fn string(&self, id: u16) -> &str {
        self.strings.get(usize::from(id)).map_or("", String::as_str)
    }

    /// The wording of a year's message, with its `\` codes.
    #[must_use]
    pub fn message(&self, id: u16) -> &str {
        self.messages
            .get(usize::from(id))
            .map_or("", String::as_str)
    }

    /// The paragraphs of a page of the tutorial, counted from 0.
    #[must_use]
    pub fn tutorial_page(&self, page: usize) -> &[String] {
        let first = page * crate::tutorial::PARAGRAPHS_PER_PAGE;
        self.tutorial
            .get(first..first + crate::tutorial::PARAGRAPHS_PER_PAGE)
            .unwrap_or_default()
    }

    /// The help file.
    #[must_use]
    pub fn help(&self) -> &[u8] {
        &self.help
    }
}

/// The text that is the name of a font.
const ARIAL: u16 = 0xc2;

fn malformed(what: &str) -> FormatError {
    FormatError::Malformed(what.to_string())
}

fn put_count(out: &mut Vec<u8>, count: usize) {
    out.extend(u32::try_from(count).unwrap_or(u32::MAX).to_le_bytes());
}

fn put(out: &mut Vec<u8>, data: &[u8]) {
    put_count(out, data.len());
    out.extend(data);
}

fn take<'a>(rest: &mut &'a [u8], count: usize) -> Result<&'a [u8]> {
    let (taken, left) = rest
        .split_at_checked(count)
        .ok_or_else(|| malformed("the pack is cut short"))?;
    *rest = left;
    Ok(taken)
}

fn take_word(rest: &mut &[u8]) -> Result<u16> {
    let bytes = take(rest, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn take_count(rest: &mut &[u8]) -> Result<usize> {
    Ok(usize::from(take_word(rest)?) | usize::from(take_word(rest)?) << 16)
}

fn take_text(rest: &mut &[u8]) -> Result<String> {
    let length = take_count(rest)?;
    let bytes = take(rest, length)?;
    String::from_utf8(bytes.to_vec()).map_err(|_| malformed("a text that is not UTF-8"))
}
