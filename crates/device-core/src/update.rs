//! The check of the first bytes of an app image that an over-the-air update writes, and the order of the chunks that carry the image.
//!
//! The layout follows `esp_app_format.h` and `esp_app_desc.h` of framework release `v5.5.6`, and release `v6.1` keeps each field that the check reads in its place.
//! An image opens with a header of 24 bytes and the header of its first segment in 8 bytes.
//! The app descriptor fills the first 256 bytes of that segment.
//! The check reads the magic, the segment count, the chip identifier, and the lowest and highest chip revisions of the header.
//! It also reads the length of the first segment, and the magic, the version, the project name, and the framework release of the descriptor.
//! It reads no other byte, so the flash settings, the entry address, the compile time, and the digest of the program can hold anything.

/// The bytes of the image header, `esp_image_header_t`.
pub const HEADER_BYTES: usize = 24;
/// The bytes of a segment header, `esp_image_segment_header_t`.
pub const SEGMENT_HEADER_BYTES: usize = 8;
/// The bytes of the app descriptor, `esp_app_desc_t`.
pub const DESCRIPTOR_BYTES: usize = 256;
/// The first bytes of an image that the check reads.
pub const PREFIX_BYTES: usize = HEADER_BYTES + SEGMENT_HEADER_BYTES + DESCRIPTOR_BYTES;
/// The first byte of every image, `ESP_IMAGE_HEADER_MAGIC`.
pub const IMAGE_MAGIC: u8 = 0xE9;
/// The chip identifier of the ESP32-P4, `ESP_CHIP_ID_ESP32P4`.
pub const ESP32P4: u16 = 0x0012;
/// The most segments of an image, `ESP_IMAGE_MAX_SEGMENTS`.
pub const MOST_SEGMENTS: u8 = 16;
/// The first word of every app descriptor, `ESP_APP_DESC_MAGIC_WORD`.
pub const DESCRIPTOR_MAGIC: u32 = 0xABCD_5432;
/// The bytes of each text field of the descriptor.
pub const TEXT_BYTES: usize = 32;
/// The offset of `segment_count` in the image header.
pub const SEGMENT_COUNT_AT: usize = 1;
/// The offset of `chip_id` in the image header.
pub const CHIP_AT: usize = 12;
/// The offset of `data_len` in a segment header.
pub const SEGMENT_LENGTH_AT: usize = 4;

const MAGIC_AT: usize = 0;
const LOWEST_AT: usize = 15;
const HIGHEST_AT: usize = 17;
/// The offsets of the text fields in the descriptor.
const VERSION_AT: usize = 16;
const PROJECT_NAME_AT: usize = 48;
const FRAMEWORK_AT: usize = 112;

/// A chip revision as the framework counts it, the major revision times 100 plus the minor revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Revision(u16);

impl Revision {
    /// Takes a revision in the count of the framework, so 300 is revision 3.0.
    #[must_use]
    pub const fn new(full: u16) -> Self {
        Self(full)
    }

    #[must_use]
    pub const fn full(self) -> u16 {
        self.0
    }
}

/// The chip revisions that an image accepts.
///
/// A highest revision of 0 or 0xFFFF sets no bound, as `IS_FIELD_SET` in `bootloader_common_loader.c` of the framework decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revisions {
    pub lowest: Revision,
    pub highest: Option<Revision>,
}

/// The part of the first bytes that an input ends inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Header,
    /// The header of the first segment.
    Segment,
    Descriptor,
}

/// A text field of the descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Version,
    ProjectName,
    /// The framework release, `idf_ver`.
    Framework,
}

/// Why the first bytes of an image are no app image for this chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFault {
    /// The input ends inside this part.
    Truncated(Part),
    /// The first byte of the image differs from [`IMAGE_MAGIC`].
    Magic(u8),
    /// The image names another chip than [`ESP32P4`].
    Chip(u16),
    /// The chip revision lies below the lowest revision that the image accepts.
    OldChip { lowest: Revision, chip: Revision },
    /// The chip revision exceeds the highest revision that the image accepts.
    NewChip { highest: Revision, chip: Revision },
    /// The segment count lies outside 1 to [`MOST_SEGMENTS`].
    Segments(u8),
    /// The first segment holds fewer bytes than the descriptor.
    FirstSegment(u32),
    /// The first word of the first segment differs from [`DESCRIPTOR_MAGIC`].
    DescriptorMagic(u32),
    /// The field holds no zero byte.
    Unterminated(Field),
    /// The byte at this index of the field lies before its first zero byte and outside printable ASCII.
    Character { field: Field, at: usize },
}

/// The parts of the first bytes of an image that passed the check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App<'a> {
    revisions: Revisions,
    version: &'a str,
    project_name: &'a str,
    framework: &'a str,
}

impl<'a> App<'a> {
    #[must_use]
    pub const fn revisions(&self) -> Revisions {
        self.revisions
    }

    #[must_use]
    pub const fn version(&self) -> &'a str {
        self.version
    }

    #[must_use]
    pub const fn project_name(&self) -> &'a str {
        self.project_name
    }

    #[must_use]
    pub const fn framework(&self) -> &'a str {
        self.framework
    }
}

/// Checks that the first bytes of an app image suit an ESP32-P4 of the chip revision.
///
/// The check reads the first [`PREFIX_BYTES`] bytes and ignores the rest.
/// It refuses a segment count of zero, which the framework leaves to its later checks, because the descriptor lives in the first segment.
/// A text holds the printable ASCII characters before the first zero byte of its field.
/// The core takes printable ASCII alone, so no control character reaches the screen or a terminal.
/// The framework skips the highest revision on a chip whose eFuse turns that check off, and the core applies it on every chip.
///
/// # Errors
///
/// Returns the first fault in the order of the checks.
/// The checks of the header take the magic, the chip, the lowest and the highest revision, and the segment count in turn.
/// The length of the first segment, the descriptor magic, and the texts in descriptor order follow.
/// An input that ends before a byte that the check needs gives [`ImageFault::Truncated`], and any other fault holds for every image that starts with the input.
pub fn check(image: &[u8], chip: Revision) -> Result<App<'_>, ImageFault> {
    let (header, rest) = image
        .split_first_chunk::<HEADER_BYTES>()
        .ok_or(ImageFault::Truncated(Part::Header))?;
    if header[MAGIC_AT] != IMAGE_MAGIC {
        return Err(ImageFault::Magic(header[MAGIC_AT]));
    }
    let id = u16::from_le_bytes([header[CHIP_AT], header[CHIP_AT + 1]]);
    if id != ESP32P4 {
        return Err(ImageFault::Chip(id));
    }
    let revisions = Revisions {
        lowest: Revision(u16::from_le_bytes([
            header[LOWEST_AT],
            header[LOWEST_AT + 1],
        ])),
        highest: match u16::from_le_bytes([header[HIGHEST_AT], header[HIGHEST_AT + 1]]) {
            0 | u16::MAX => None,
            highest => Some(Revision(highest)),
        },
    };
    if chip < revisions.lowest {
        return Err(ImageFault::OldChip {
            lowest: revisions.lowest,
            chip,
        });
    }
    if let Some(highest) = revisions.highest.filter(|highest| chip > *highest) {
        return Err(ImageFault::NewChip { highest, chip });
    }
    let segments = header[SEGMENT_COUNT_AT];
    if !(1..=MOST_SEGMENTS).contains(&segments) {
        return Err(ImageFault::Segments(segments));
    }
    let (segment, rest) = rest
        .split_first_chunk::<SEGMENT_HEADER_BYTES>()
        .ok_or(ImageFault::Truncated(Part::Segment))?;
    let length = u32::from_le_bytes([
        segment[SEGMENT_LENGTH_AT],
        segment[SEGMENT_LENGTH_AT + 1],
        segment[SEGMENT_LENGTH_AT + 2],
        segment[SEGMENT_LENGTH_AT + 3],
    ]);
    if length < DESCRIPTOR_BYTES as u32 {
        return Err(ImageFault::FirstSegment(length));
    }
    let descriptor = rest
        .first_chunk::<DESCRIPTOR_BYTES>()
        .ok_or(ImageFault::Truncated(Part::Descriptor))?;
    let magic = u32::from_le_bytes([descriptor[0], descriptor[1], descriptor[2], descriptor[3]]);
    if magic != DESCRIPTOR_MAGIC {
        return Err(ImageFault::DescriptorMagic(magic));
    }
    Ok(App {
        revisions,
        version: text(
            &descriptor[VERSION_AT..VERSION_AT + TEXT_BYTES],
            Field::Version,
        )?,
        project_name: text(
            &descriptor[PROJECT_NAME_AT..PROJECT_NAME_AT + TEXT_BYTES],
            Field::ProjectName,
        )?,
        framework: text(
            &descriptor[FRAMEWORK_AT..FRAMEWORK_AT + TEXT_BYTES],
            Field::Framework,
        )?,
    })
}

/// An update that a host opened, with the length of its image and the bytes that the device took so far.
///
/// The device takes the bytes in order, and the first chunk has to carry the [`PREFIX_BYTES`] bytes that [`check`] reads.
/// A refusal changes nothing, so the host can send the right chunk next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transfer {
    length: u32,
    taken: u32,
}

/// Why the device refuses to open an update, to take a chunk, or to finish an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferFault {
    /// The opened length can't hold the bytes that the check reads.
    Prefix { length: u32 },
    /// The chunk starts elsewhere than at the end of the bytes so far.
    Order { expected: u32, offset: u32 },
    /// The chunk ends past the opened length.
    Long { length: u32, end: u64 },
    /// The first chunk fails the check of the first bytes for the chip revision.
    Image(ImageFault),
    /// The image holds fewer bytes than its opened length.
    Short { length: u32, taken: u32 },
}

impl Transfer {
    /// Opens an update of an image of `length` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`TransferFault::Prefix`] for a length below [`PREFIX_BYTES`], so each whole image has passed the check.
    pub const fn open(length: u32) -> Result<Self, TransferFault> {
        if length < PREFIX_BYTES as u32 {
            Err(TransferFault::Prefix { length })
        } else {
            Ok(Self { length, taken: 0 })
        }
    }

    #[must_use]
    pub const fn length(self) -> u32 {
        self.length
    }

    #[must_use]
    pub const fn taken(self) -> u32 {
        self.taken
    }

    /// Takes the chunk that starts at `offset`, and checks the first bytes of the image in the first chunk for the chip revision.
    ///
    /// # Errors
    ///
    /// Returns [`TransferFault::Order`] for a chunk that starts elsewhere than at the end of the bytes so far.
    /// Returns [`TransferFault::Long`] next for a chunk that ends past the opened length.
    /// Returns [`TransferFault::Image`] last for a first chunk that fails [`check`].
    pub fn take(self, offset: u32, chunk: &[u8], chip: Revision) -> Result<Self, TransferFault> {
        if offset != self.taken {
            return Err(TransferFault::Order {
                expected: self.taken,
                offset,
            });
        }
        let end = u64::from(offset).saturating_add(chunk.len() as u64);
        let taken = u32::try_from(end)
            .ok()
            .filter(|taken| *taken <= self.length)
            .ok_or(TransferFault::Long {
                length: self.length,
                end,
            })?;
        if self.taken == 0 {
            check(chunk, chip).map_err(TransferFault::Image)?;
        }
        Ok(Self {
            length: self.length,
            taken,
        })
    }

    /// Ends the image.
    ///
    /// # Errors
    ///
    /// Returns [`TransferFault::Short`] while the image holds fewer bytes than its opened length.
    pub const fn finish(self) -> Result<(), TransferFault> {
        if self.taken < self.length {
            Err(TransferFault::Short {
                length: self.length,
                taken: self.taken,
            })
        } else {
            Ok(())
        }
    }
}

/// The counts of a running program at one status statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The reads of the knob sampler since the start.
    pub reads: u32,
    /// The waits of the thread that polls the tasks since the start.
    pub waits: u32,
}

/// The status statements that a running image needs before it confirms itself.
pub const PROOF_STATEMENTS: usize = 3;

/// Whether the status statements show a running program, so the image confirms itself and no reset returns to the image before it.
///
/// The reads have to grow from each statement to the next and the waits from the first statement to the last, as the emulator probe requires of a run.
#[must_use]
pub fn proven(statements: &[Progress; PROOF_STATEMENTS]) -> bool {
    let reads_grow = statements
        .windows(2)
        .all(|pair| matches!(pair, [earlier, later] if later.reads > earlier.reads));
    let [first, .., last] = statements;
    reads_grow && last.waits > first.waits
}

/// Reads the characters before the first zero byte of a text field.
fn text(bytes: &[u8], field: Field) -> Result<&str, ImageFault> {
    let length = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or(ImageFault::Unterminated(field))?;
    let text = &bytes[..length];
    if let Some(at) = text.iter().position(|byte| !matches!(byte, 0x20..=0x7E)) {
        return Err(ImageFault::Character { field, at });
    }
    core::str::from_utf8(text).map_err(|error| ImageFault::Character {
        field,
        at: error.valid_up_to(),
    })
}
