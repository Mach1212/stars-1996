//! How the tutorial's text is divided. The text itself is read from a copy of the original
//! ([`crate::resources::text::TUTORIAL`]).

/// How many paragraphs make up one page.
///
/// `AdvanceTutor` (`10f8:0a30`) steps `tutor.idt` by eight, so a page is eight
/// consecutive paragraphs and the page number is `idt / 8 + 1`.
pub const PARAGRAPHS_PER_PAGE: usize = 8;

/// How many pages the tutorial has.
///
/// `AdvanceTutor` ends it once `idt` passes `0x27f`, which is the last
/// paragraph of the eightieth page.
pub const PAGES: usize = 80;

/// Every paragraph there is.
pub const PARAGRAPHS: usize = PAGES * PARAGRAPHS_PER_PAGE;
