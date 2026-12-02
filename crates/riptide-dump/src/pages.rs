//! `pages.txt`: the page directory of a title-memory capture.
//!
//! Each page line is `<page> <arena> <offset>`: a 64 KiB title page, the arena
//! file number, and the page's byte offset inside that arena. Other lines
//! (`walked`, `built`, `packed`, `frame`) are session log, not mappings; they are
//! counted but not interpreted. Format: `public-v082/docs/rt-m0-gate.md:39-60`.

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::Path;

/// A title page is 64 KiB.
pub const PAGE: u64 = 1 << 16;

/// One page-directory entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageEntry {
    /// The page's base address (`address & !0xffff`).
    pub page: u64,
    /// The arena file number, as in `arena-<n>.bin`.
    pub arena: u32,
    /// The page's byte offset inside that arena.
    pub offset: u64,
}

/// A resolved title address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub arena: u32,
    pub offset: u64,
}

/// Counts of the non-mapping line classes, for drift detection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineCounts {
    pub pages: usize,
    pub built: usize,
    pub packed: usize,
    pub walked: usize,
    pub frame: usize,
    pub other: usize,
}

/// The page directory.
#[derive(Clone, Debug, Default)]
pub struct PageDirectory {
    entries: HashMap<u64, PageEntry>,
    counts: LineCounts,
}

impl PageDirectory {
    /// Parses the text of a `pages.txt`.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let mut directory = PageDirectory::default();
        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let number = index + 1;
            let mut fields = line.split_whitespace();
            let first = fields.next().expect("a non-empty line has a field");
            match first {
                "built" => directory.counts.built += 1,
                "packed" => directory.counts.packed += 1,
                "walked" => directory.counts.walked += 1,
                "frame" => directory.counts.frame += 1,
                _ if first.starts_with("0x") || first.starts_with("0X") => {
                    let page = parse_hex(first, number, line)?;
                    let arena_text = fields
                        .next()
                        .ok_or_else(|| ParseError::line(number, line, "missing arena"))?;
                    let offset_text = fields
                        .next()
                        .ok_or_else(|| ParseError::line(number, line, "missing offset"))?;
                    if fields.next().is_some() {
                        return Err(ParseError::line(number, line, "trailing fields"));
                    }
                    let arena: u32 = arena_text
                        .parse()
                        .map_err(|_| ParseError::line(number, line, "arena is not a u32"))?;
                    let offset = parse_hex(offset_text, number, line)?;
                    if page & (PAGE - 1) != 0 {
                        return Err(ParseError::line(number, line, "page is not 64 KiB aligned"));
                    }
                    if let Some(previous) = directory.entries.get(&page) {
                        if previous.arena != arena || previous.offset != offset {
                            return Err(ParseError::DuplicatePage {
                                page,
                                first: *previous,
                                second: PageEntry {
                                    page,
                                    arena,
                                    offset,
                                },
                            });
                        }
                        continue;
                    }
                    directory.entries.insert(
                        page,
                        PageEntry {
                            page,
                            arena,
                            offset,
                        },
                    );
                    directory.counts.pages += 1;
                }
                _ => directory.counts.other += 1,
            }
        }
        Ok(directory)
    }

    /// Reads and parses `<dir>/pages.txt`.
    pub fn parse_file(path: &Path) -> Result<Self, ParseError> {
        let text = fs::read_to_string(path).map_err(ParseError::Io)?;
        Self::parse(&text)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn counts(&self) -> LineCounts {
        self.counts
    }

    pub fn get(&self, page: u64) -> Option<&PageEntry> {
        self.entries.get(&page)
    }

    /// All entries, in an unspecified order.
    pub fn entries(&self) -> impl Iterator<Item = &PageEntry> {
        self.entries.values()
    }

    /// Resolves any address inside a mapped page.
    pub fn resolve(&self, address: u64) -> Option<Resolved> {
        let page = address & !(PAGE - 1);
        let entry = self.entries.get(&page)?;
        let within = address - page;
        Some(Resolved {
            arena: entry.arena,
            offset: entry.offset.checked_add(within)?,
        })
    }
}

fn parse_hex(text: &str, number: usize, line: &str) -> Result<u64, ParseError> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .ok_or_else(|| ParseError::line(number, line, "not a 0x hex number"))?;
    u64::from_str_radix(digits, 16)
        .map_err(|_| ParseError::line(number, line, "not a 0x hex number"))
}

#[derive(Debug)]
pub enum ParseError {
    Io(std::io::Error),
    Line {
        number: usize,
        text: String,
        reason: &'static str,
    },
    DuplicatePage {
        page: u64,
        first: PageEntry,
        second: PageEntry,
    },
}

impl ParseError {
    fn line(number: usize, text: &str, reason: &'static str) -> Self {
        ParseError::Line {
            number,
            text: text.to_owned(),
            reason,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Io(error) => write!(f, "cannot read pages: {error}"),
            ParseError::Line {
                number,
                text,
                reason,
            } => write!(f, "pages.txt line {number}: {reason}: {text}"),
            ParseError::DuplicatePage {
                page,
                first,
                second,
            } => write!(
                f,
                "pages.txt maps page {page:#x} twice: {:?} and {:?}",
                first, second
            ),
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ParseError::Io(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
walked 0xdb4fa0000
built 0xd5a88e300 0x1 0x2 3
packed 0x7766df900 0x100 15
frame 15744
0xcc7b80000 3 0x1030000
0xdb4fa0000 0 0x0
0x7766d0000 0 0x1420000
";

    #[test]
    fn counts_every_line_class() {
        let directory = PageDirectory::parse(SAMPLE).unwrap();
        assert_eq!(directory.len(), 3);
        assert_eq!(
            directory.counts(),
            LineCounts {
                pages: 3,
                built: 1,
                packed: 1,
                walked: 1,
                frame: 1,
                other: 0,
            }
        );
    }

    #[test]
    fn resolves_inside_a_page() {
        let directory = PageDirectory::parse(SAMPLE).unwrap();
        assert_eq!(
            directory.resolve(0xcc7b80100),
            Some(Resolved {
                arena: 3,
                offset: 0x1030100,
            })
        );
        assert_eq!(
            directory.resolve(0x7766dffff),
            Some(Resolved {
                arena: 0,
                offset: 0x142ffff,
            })
        );
    }

    #[test]
    fn an_unmapped_page_is_none() {
        let directory = PageDirectory::parse(SAMPLE).unwrap();
        assert_eq!(directory.resolve(0x1234500), None);
    }

    #[test]
    fn duplicate_pages_must_agree() {
        let text = "0x10000 0 0x0\n0x10000 0 0x10000\n";
        assert!(matches!(
            PageDirectory::parse(text),
            Err(ParseError::DuplicatePage { .. })
        ));
    }

    #[test]
    fn a_misaligned_page_is_rejected() {
        let text = "0x10001 0 0x0\n";
        assert!(matches!(
            PageDirectory::parse(text),
            Err(ParseError::Line { .. })
        ));
    }

    #[test]
    fn unknown_lines_are_counted_not_interpreted() {
        let text = "future 1 2 3\n0x10000 0 0x0\n";
        let directory = PageDirectory::parse(text).unwrap();
        assert_eq!(directory.len(), 1);
        assert_eq!(directory.counts().other, 1);
    }
}
