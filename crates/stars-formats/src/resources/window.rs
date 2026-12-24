//! Dialog templates and menus, as 16-bit Windows stores them.

use crate::strings::windows_1252;
use crate::{FormatError, Result};

/// A dialog: how big it is and what is on it. Sizes and places are in dialog units, a quarter of the
/// average letter's width and an eighth of a line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dialog {
    pub style: u32,
    pub place: Place,
    pub caption: String,
    pub controls: Vec<Control>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Place {
    pub x: i16,
    pub y: i16,
    pub width: i16,
    pub height: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    pub place: Place,
    /// `0xffff` for one that nothing is asked of, such as a label.
    pub id: u16,
    pub style: u32,
    pub class: Class,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Button,
    Edit,
    Static,
    ListBox,
    ScrollBar,
    ComboBox,
}

/// One line of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    Command { id: u16, text: String, grayed: bool },
    Separator,
    Popup { text: String, items: Vec<MenuItem> },
}

/// `DS_SETFONT`: the template names a font.
const SET_FONT: u32 = 0x40;
const POPUP: u16 = 0x10;
const LAST: u16 = 0x80;
const GRAYED: u16 = 0x03;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8> {
        let (first, rest) = self
            .0
            .split_first()
            .ok_or_else(|| FormatError::Malformed("a window template ends early".to_string()))?;
        self.0 = rest;
        Ok(*first)
    }

    fn word(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes([self.byte()?, self.byte()?]))
    }

    fn long(&mut self) -> Result<u32> {
        Ok(u32::from(self.word()?) | u32::from(self.word()?) << 16)
    }

    fn text(&mut self) -> Result<String> {
        let mut text = String::new();
        loop {
            match self.byte()? {
                0 => return Ok(text),
                letter => text.push(windows_1252(letter)),
            }
        }
    }

    /// A text, or the number of a resource in its place.
    fn text_or_number(&mut self) -> Result<String> {
        if self.0.first() == Some(&0xff) {
            self.byte()?;
            return Ok(format!("#{}", self.word()?));
        }
        self.text()
    }

    fn place(&mut self) -> Result<Place> {
        let mut number = || Ok(i16::from_le_bytes(self.word()?.to_le_bytes()));
        Ok(Place {
            x: number()?,
            y: number()?,
            width: number()?,
            height: number()?,
        })
    }

    fn control(&mut self) -> Result<Control> {
        let place = self.place()?;
        let id = self.word()?;
        let style = self.long()?;
        let class = match self.byte()? {
            0x80 => Class::Button,
            0x81 => Class::Edit,
            0x82 => Class::Static,
            0x83 => Class::ListBox,
            0x84 => Class::ScrollBar,
            0x85 => Class::ComboBox,
            other => {
                let what = format!("a control of the unknown class {other:#x}");
                return Err(FormatError::Malformed(what));
            }
        };
        let text = self.text_or_number()?;
        for _ in 0..self.byte()? {
            self.byte()?;
        }
        Ok(Control {
            place,
            id,
            style,
            class,
            text,
        })
    }

    fn items(&mut self) -> Result<Vec<MenuItem>> {
        let mut items = Vec::new();
        loop {
            let flags = self.word()?;
            items.push(if flags & POPUP != 0 {
                let text = self.text()?;
                let items = self.items()?;
                MenuItem::Popup { text, items }
            } else {
                let id = self.word()?;
                let text = self.text()?;
                if text.is_empty() {
                    MenuItem::Separator
                } else {
                    let grayed = flags & GRAYED != 0;
                    MenuItem::Command { id, text, grayed }
                }
            });
            if flags & LAST != 0 {
                return Ok(items);
            }
        }
    }
}

/// Reads the contents of an `RT_DIALOG`.
///
/// # Errors
/// When it ends early or has a control of a class of its own.
pub fn read_dialog(data: &[u8]) -> Result<Dialog> {
    let mut reader = Reader(data);
    let style = reader.long()?;
    let count = reader.byte()?;
    let place = reader.place()?;
    let _menu = reader.text_or_number()?;
    let _class = reader.text_or_number()?;
    let caption = reader.text()?;
    if style & SET_FONT != 0 {
        let _points = reader.word()?;
        let _face = reader.text()?;
    }
    let controls = (0..count)
        .map(|_| reader.control())
        .collect::<Result<_>>()?;
    Ok(Dialog {
        style,
        place,
        caption,
        controls,
    })
}

/// Reads the contents of an `RT_MENU`.
///
/// # Errors
/// When it ends early.
pub fn read_menu(data: &[u8]) -> Result<Vec<MenuItem>> {
    let mut reader = Reader(data);
    let _version = reader.word()?;
    for _ in 0..reader.word()? {
        reader.byte()?;
    }
    reader.items()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialog_reads_back() {
        let mut data = vec![0x40, 0, 0, 0x80, 1, 1, 0, 2, 0, 100, 0, 50, 0, 0, 0];
        data.extend(b"Title\0\x08\0Helv\0");
        data.extend([5, 0, 6, 0, 40, 0, 14, 0, 1, 0, 1, 0, 1, 0x50, 0x80]);
        data.extend(b"OK\0\0");
        let dialog = read_dialog(&data).unwrap();
        assert_eq!(dialog.caption, "Title");
        assert_eq!((dialog.place.width, dialog.place.height), (100, 50));
        assert_eq!(dialog.controls.len(), 1);
        assert_eq!(dialog.controls[0].class, Class::Button);
        assert_eq!(dialog.controls[0].text, "OK");
        assert!(read_dialog(&data[..data.len() - 1]).is_err());
    }

    #[test]
    fn a_menu_nests() {
        let mut data = vec![0, 0, 0, 0, 0x90, 0];
        data.extend(b"&File\0");
        data.extend([0, 0, 7, 0]);
        data.extend(b"&New\0");
        data.extend([0x80, 0, 0, 0, 0]);
        let menu = read_menu(&data).unwrap();
        let new = MenuItem::Command {
            id: 7,
            text: "&New".to_string(),
            grayed: false,
        };
        let items = vec![new, MenuItem::Separator];
        assert_eq!(
            menu,
            vec![MenuItem::Popup {
                text: "&File".to_string(),
                items
            }]
        );
    }
}
