use std::fmt;

pub const FLASH_BYTES: usize = 32 * 1024 * 1024;
pub const BOOTLOADER_OFFSET: usize = 0x2000;
const HEADER_BYTES: usize = 24;
const SEGMENT_HEADER_BYTES: usize = 8;
const SEGMENT_LENGTH_OFFSET: usize = 4;
const IMAGE_MAGIC: u8 = 0xE9;
const SEGMENT_COUNT_OFFSET: usize = 1;
const CHIP_OFFSET: usize = 12;
const LOWEST_REVISION_OFFSET: usize = 15;
const ESP32P4: u16 = 0x0012;
const DESCRIPTOR_MAGIC: u32 = 0xABCD_5432;
const FRAMEWORK_OFFSET: usize = 112;
const FRAMEWORK_BYTES: usize = 32;
const PARTITION_BYTES: usize = 32;
const PARTITION_MAGIC: [u8; 2] = [0xAA, 0x50];
const PARTITION_KIND_OFFSET: usize = 2;
const PARTITION_ADDRESS_OFFSET: usize = 4;
const PARTITION_KIND_APP: u8 = 0;
const PARTITION_CAPACITY: usize = 95;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Bootloader,
    App,
}

impl fmt::Display for Part {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Bootloader => "bootloader",
            Self::App => "app",
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Expectation<'a> {
    pub flash_bytes: usize,
    pub partition_table_offset: usize,
    pub lowest_revision: u16,
    pub framework: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ImageFault {
    Size { actual: usize, expected: usize },
    Truncated { part: Part },
    Magic { part: Part },
    Chip { part: Part, actual: u16 },
    BootloaderOverlapsTable { end: usize },
    NoPartitionTable,
    NoAppPartition,
    Revision { actual: u16 },
    NoAppDescriptor,
    Framework { actual: String },
}

impl fmt::Display for ImageFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { actual, expected } => {
                write!(formatter, "image has {actual} bytes instead of {expected}")
            }
            Self::Truncated { part } => write!(formatter, "{part} image runs past the flash"),
            Self::Magic { part } => write!(formatter, "{part} image lacks its header magic"),
            Self::Chip { part, actual } => write!(
                formatter,
                "{part} image targets chip {actual:#06x} instead of {ESP32P4:#06x}"
            ),
            Self::BootloaderOverlapsTable { end } => write!(
                formatter,
                "bootloader ends at {end:#x}, past the partition table offset"
            ),
            Self::NoPartitionTable => formatter.write_str("partition table is absent"),
            Self::NoAppPartition => formatter.write_str("partition table names no app partition"),
            Self::Revision { actual } => {
                write!(formatter, "app accepts chip revision {actual} and newer")
            }
            Self::NoAppDescriptor => formatter.write_str("app image lacks its descriptor"),
            Self::Framework { actual } => {
                write!(formatter, "app reports framework release `{actual}`")
            }
        }
    }
}

impl std::error::Error for ImageFault {}

struct Firmware<'a> {
    part: Part,
    bytes: &'a [u8],
}

impl<'a> Firmware<'a> {
    fn at(image: &'a [u8], offset: usize, part: Part) -> Result<Self, ImageFault> {
        let bytes = image.get(offset..).ok_or(ImageFault::Truncated { part })?;
        let header = bytes
            .get(..HEADER_BYTES)
            .ok_or(ImageFault::Truncated { part })?;
        if header.first() != Some(&IMAGE_MAGIC) {
            return Err(ImageFault::Magic { part });
        }
        let firmware = Self { part, bytes };
        let chip = firmware.u16_at(CHIP_OFFSET)?;
        if chip != ESP32P4 {
            return Err(ImageFault::Chip { part, actual: chip });
        }
        Ok(firmware)
    }

    fn truncated(&self) -> ImageFault {
        ImageFault::Truncated { part: self.part }
    }

    fn u16_at(&self, offset: usize) -> Result<u16, ImageFault> {
        self.bytes
            .get(offset..offset + 2)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u16::from_le_bytes)
            .ok_or_else(|| self.truncated())
    }

    fn u32_at(&self, offset: usize) -> Result<u32, ImageFault> {
        self.bytes
            .get(offset..offset + 4)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u32::from_le_bytes)
            .ok_or_else(|| self.truncated())
    }

    fn length(&self) -> Result<usize, ImageFault> {
        let segments = self
            .bytes
            .get(SEGMENT_COUNT_OFFSET)
            .copied()
            .ok_or_else(|| self.truncated())?;
        let mut length = HEADER_BYTES;
        for _ in 0..segments {
            let data = usize::try_from(self.u32_at(length + SEGMENT_LENGTH_OFFSET)?)
                .map_err(|_| self.truncated())?;
            length = length
                .checked_add(SEGMENT_HEADER_BYTES)
                .and_then(|length| length.checked_add(data))
                .filter(|length| *length <= self.bytes.len())
                .ok_or_else(|| self.truncated())?;
        }
        Ok(length)
    }

    fn first_segment(&self) -> Result<&'a [u8], ImageFault> {
        self.bytes
            .get(HEADER_BYTES + SEGMENT_HEADER_BYTES..)
            .ok_or_else(|| self.truncated())
    }
}

fn first_app(image: &[u8], table: usize) -> Result<usize, ImageFault> {
    for index in 0..PARTITION_CAPACITY {
        let start = table + index * PARTITION_BYTES;
        let entry = image
            .get(start..start + PARTITION_BYTES)
            .ok_or(ImageFault::NoPartitionTable)?;
        if entry.get(..PARTITION_MAGIC.len()) != Some(&PARTITION_MAGIC[..]) {
            return Err(if index == 0 {
                ImageFault::NoPartitionTable
            } else {
                ImageFault::NoAppPartition
            });
        }
        if entry.get(PARTITION_KIND_OFFSET) == Some(&PARTITION_KIND_APP) {
            return entry
                .get(PARTITION_ADDRESS_OFFSET..PARTITION_ADDRESS_OFFSET + 4)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u32::from_le_bytes)
                .and_then(|address| usize::try_from(address).ok())
                .ok_or(ImageFault::NoAppPartition);
        }
    }
    Err(ImageFault::NoAppPartition)
}

pub fn check(image: &[u8], expectation: &Expectation<'_>) -> Result<(), ImageFault> {
    if image.len() != expectation.flash_bytes {
        return Err(ImageFault::Size {
            actual: image.len(),
            expected: expectation.flash_bytes,
        });
    }
    let bootloader = Firmware::at(image, BOOTLOADER_OFFSET, Part::Bootloader)?;
    let end = BOOTLOADER_OFFSET + bootloader.length()?;
    if end > expectation.partition_table_offset {
        return Err(ImageFault::BootloaderOverlapsTable { end });
    }
    let app = Firmware::at(
        image,
        first_app(image, expectation.partition_table_offset)?,
        Part::App,
    )?;
    let revision = app.u16_at(LOWEST_REVISION_OFFSET)?;
    if revision != expectation.lowest_revision {
        return Err(ImageFault::Revision { actual: revision });
    }
    let descriptor = app.first_segment()?;
    let magic = descriptor
        .get(..4)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes);
    if magic != Some(DESCRIPTOR_MAGIC) {
        return Err(ImageFault::NoAppDescriptor);
    }
    let field = descriptor
        .get(FRAMEWORK_OFFSET..FRAMEWORK_OFFSET + FRAMEWORK_BYTES)
        .ok_or(ImageFault::NoAppDescriptor)?;
    let text = field.split(|byte| *byte == 0).next().unwrap_or(field);
    let framework = String::from_utf8_lossy(text);
    if framework != expectation.framework {
        return Err(ImageFault::Framework {
            actual: framework.into_owned(),
        });
    }
    Ok(())
}
