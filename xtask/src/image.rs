use device_core::update::{
    self, CHIP_AT, ESP32P4, HEADER_BYTES, IMAGE_MAGIC, Revision, SEGMENT_COUNT_AT,
    SEGMENT_HEADER_BYTES, SEGMENT_LENGTH_AT,
};
use std::fmt;

pub const FLASH_BYTES: usize = 32 * 1024 * 1024;
pub const BOOTLOADER_OFFSET: usize = 0x2000;
const PARTITION_BYTES: usize = 32;
const PARTITION_MAGIC: [u8; 2] = [0xAA, 0x50];
const PARTITION_KIND_OFFSET: usize = 2;
const PARTITION_ADDRESS_OFFSET: usize = 4;
const PARTITION_SIZE_OFFSET: usize = 8;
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
    Size {
        actual: usize,
        expected: usize,
    },
    Truncated {
        part: Part,
    },
    Magic {
        part: Part,
    },
    Chip {
        part: Part,
        actual: u16,
    },
    BootloaderOverlapsTable {
        end: usize,
    },
    NoPartitionTable,
    NoAppPartition,
    Revision {
        actual: u16,
    },
    NoAppDescriptor,
    Framework {
        actual: String,
    },
    Update(update::ImageFault),
    /// The app image that an update sends differs from the app of the merged image at a byte.
    UpdateDiffers {
        at: usize,
    },
    /// The app image that an update sends exceeds the smallest app slot of the partition table.
    UpdateExceedsSlot {
        length: usize,
        slot: usize,
    },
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
            Self::Update(fault) => {
                write!(
                    formatter,
                    "app fails the update check of the core: {fault:?}"
                )
            }
            Self::UpdateDiffers { at } => write!(
                formatter,
                "update image differs from the app of the merged image at byte {at:#x}"
            ),
            Self::UpdateExceedsSlot { length, slot } => write!(
                formatter,
                "update image of {length} bytes exceeds the app slot of {slot} bytes"
            ),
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
        let chip = firmware.u16_at(CHIP_AT)?;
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
            .get(SEGMENT_COUNT_AT)
            .copied()
            .ok_or_else(|| self.truncated())?;
        let mut length = HEADER_BYTES;
        for _ in 0..segments {
            let data = usize::try_from(self.u32_at(length + SEGMENT_LENGTH_AT)?)
                .map_err(|_| self.truncated())?;
            length = length
                .checked_add(SEGMENT_HEADER_BYTES)
                .and_then(|length| length.checked_add(data))
                .filter(|length| *length <= self.bytes.len())
                .ok_or_else(|| self.truncated())?;
        }
        Ok(length)
    }
}

/// The offset and the size of each app partition of the table, in the order of the table.
fn app_partitions(image: &[u8], table: usize) -> Result<Vec<(usize, usize)>, ImageFault> {
    let mut apps = Vec::new();
    for index in 0..PARTITION_CAPACITY {
        let start = table + index * PARTITION_BYTES;
        let entry = image
            .get(start..start + PARTITION_BYTES)
            .ok_or(ImageFault::NoPartitionTable)?;
        if entry.get(..PARTITION_MAGIC.len()) != Some(&PARTITION_MAGIC[..]) {
            if index == 0 {
                return Err(ImageFault::NoPartitionTable);
            }
            break;
        }
        if entry.get(PARTITION_KIND_OFFSET) == Some(&PARTITION_KIND_APP) {
            let word = |at: usize| {
                entry
                    .get(at..at + 4)
                    .and_then(|bytes| bytes.try_into().ok())
                    .map(u32::from_le_bytes)
                    .and_then(|word| usize::try_from(word).ok())
                    .ok_or(ImageFault::NoAppPartition)
            };
            apps.push((
                word(PARTITION_ADDRESS_OFFSET)?,
                word(PARTITION_SIZE_OFFSET)?,
            ));
        }
    }
    if apps.is_empty() {
        Err(ImageFault::NoAppPartition)
    } else {
        Ok(apps)
    }
}

fn first_app(image: &[u8], table: usize) -> Result<usize, ImageFault> {
    app_partitions(image, table)?
        .first()
        .map(|(offset, _)| *offset)
        .ok_or(ImageFault::NoAppPartition)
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
    let app = image
        .get(first_app(image, expectation.partition_table_offset)?..)
        .ok_or(ImageFault::Truncated { part: Part::App })?;
    let app = update::check(app, Revision::new(expectation.lowest_revision)).map_err(app_fault)?;
    let revision = app.revisions().lowest.full();
    if revision != expectation.lowest_revision {
        return Err(ImageFault::Revision { actual: revision });
    }
    if app.framework() != expectation.framework {
        return Err(ImageFault::Framework {
            actual: app.framework().to_owned(),
        });
    }
    Ok(())
}

/// Names a refusal of the app check of the core with the fault of the merged image that states it.
fn app_fault(fault: update::ImageFault) -> ImageFault {
    match fault {
        update::ImageFault::Truncated(_) => ImageFault::Truncated { part: Part::App },
        update::ImageFault::Magic(_) => ImageFault::Magic { part: Part::App },
        update::ImageFault::Chip(actual) => ImageFault::Chip {
            part: Part::App,
            actual,
        },
        update::ImageFault::OldChip { lowest, .. } => ImageFault::Revision {
            actual: lowest.full(),
        },
        update::ImageFault::FirstSegment(_) | update::ImageFault::DescriptorMagic(_) => {
            ImageFault::NoAppDescriptor
        }
        update::ImageFault::NewChip { .. }
        | update::ImageFault::Segments(_)
        | update::ImageFault::Unterminated(_)
        | update::ImageFault::Character { .. } => ImageFault::Update(fault),
    }
}

/// Compares the app image that `knobctl update` sends with the merged image of the same program.
///
/// # Errors
///
/// Returns the fault of the merged image, of the update check of the core, of a differing byte, or of a slot that the image exceeds.
pub fn check_update(
    image: &[u8],
    merged: &[u8],
    expectation: &Expectation<'_>,
) -> Result<(), ImageFault> {
    check(merged, expectation)?;
    update::check(image, Revision::new(expectation.lowest_revision)).map_err(app_fault)?;
    let apps = app_partitions(merged, expectation.partition_table_offset)?;
    let flashed = apps
        .first()
        .and_then(|(offset, _)| merged.get(*offset..))
        .ok_or(ImageFault::Truncated { part: Part::App })?;
    if let Some(at) = image
        .iter()
        .zip(flashed)
        .position(|(sent, kept)| sent != kept)
    {
        return Err(ImageFault::UpdateDiffers { at });
    }
    if image.len() > flashed.len() {
        return Err(ImageFault::UpdateDiffers { at: flashed.len() });
    }
    let slot = apps.iter().map(|(_, size)| *size).min().unwrap_or(0);
    if image.len() > slot {
        return Err(ImageFault::UpdateExceedsSlot {
            length: image.len(),
            slot,
        });
    }
    Ok(())
}
