use std::io::Cursor;

use device_ui::{
    canvas::{PIXELS, SIDE},
    gallery::SAMPLES,
};
use xtask::screens::{ScreenFault, encode, render};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn decoded(image: &[u8]) -> Result<(u32, u32, Vec<u8>), png::DecodingError> {
    let mut reader = png::Decoder::new(Cursor::new(image)).read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let frame = reader.next_frame(&mut pixels)?;
    assert_eq!(frame.color_type, png::ColorType::Grayscale);
    assert_eq!(frame.bit_depth, png::BitDepth::Eight);
    pixels.truncate(frame.buffer_size());
    Ok((frame.width, frame.height, pixels))
}

#[test]
fn a_frame_survives_its_image() -> Result<(), png::DecodingError> {
    let pixels: Vec<u8> = (0..=255).collect();
    let image = encode(16, &pixels).unwrap_or_default();
    assert_eq!(image.get(..8), Some(&SIGNATURE[..]));
    assert_eq!(decoded(&image)?, (16, 16, pixels));
    Ok(())
}

#[test]
fn pixels_have_to_fill_the_square() {
    assert_eq!(
        encode(16, &[0; 255]),
        Err(ScreenFault::Size {
            side: 16,
            pixels: 255
        })
    );
    assert_eq!(
        encode(0, &[]),
        Err(ScreenFault::Size { side: 0, pixels: 0 })
    );
}

#[test]
fn every_sample_renders_a_whole_frame_that_survives_its_image() -> Result<(), png::DecodingError> {
    for sample in SAMPLES {
        let frame = render(&sample);
        assert_eq!(frame.len(), PIXELS, "{}", sample.name);
        assert!(frame.contains(&255), "{}", sample.name);
        assert_eq!(frame.first(), Some(&0), "{}", sample.name);
        let image = encode(u32::from(SIDE), &frame).unwrap_or_default();
        let side = u32::from(SIDE);
        assert_eq!(decoded(&image)?, (side, side, frame), "{}", sample.name);
    }
    Ok(())
}
