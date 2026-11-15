use std::fmt;

use device_ui::{
    canvas::{Canvas, PIXELS},
    gallery::Sample,
};

/// Why a frame gave no image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenFault {
    /// The pixels don't fill a square of the given side.
    Size {
        side: u32,
        pixels: usize,
    },
    Encoding(String),
}

impl fmt::Display for ScreenFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { side, pixels } => write!(
                formatter,
                "{pixels} pixels don't fill a square of side {side}"
            ),
            Self::Encoding(detail) => write!(formatter, "the image encoder failed: {detail}"),
        }
    }
}

impl std::error::Error for ScreenFault {}

/// Draws a sample on a black frame and returns its luminance bytes in row order.
#[must_use]
pub fn render(sample: &Sample) -> Vec<u8> {
    let mut frame = vec![0; PIXELS];
    if let Ok(pixels) = <&mut [u8; PIXELS]>::try_from(frame.as_mut_slice()) {
        (sample.draw)(&mut Canvas::new(pixels));
    }
    frame
}

/// Encodes a square of luminance bytes as a grayscale image file.
///
/// # Errors
///
/// Returns a fault when the pixels don't fill the square or the encoder fails.
pub fn encode(side: u32, pixels: &[u8]) -> Result<Vec<u8>, ScreenFault> {
    let filled = usize::try_from(side)
        .ok()
        .and_then(|side| side.checked_mul(side))
        .is_some_and(|expected| expected == pixels.len());
    if side == 0 || !filled {
        return Err(ScreenFault::Size {
            side,
            pixels: pixels.len(),
        });
    }
    let failed = |fault: png::EncodingError| ScreenFault::Encoding(fault.to_string());
    let mut image = Vec::new();
    let mut encoder = png::Encoder::new(&mut image, side, side);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(failed)?;
    writer.write_image_data(pixels).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(image)
}
