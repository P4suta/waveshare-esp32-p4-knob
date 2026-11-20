//! The check of the first bytes of an app image that an over-the-air update would write.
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
