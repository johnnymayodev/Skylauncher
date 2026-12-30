//! The formats of the files on the games' discs that have pictures.

mod archive;
mod texture;

#[cfg(test)]
pub use archive::tests::archive as archive_of;
pub use archive::unpack_largest;
pub use texture::each_pixel;

/// `pixels` has the red, green, blue and opacity of each.
pub fn png(width: usize, height: usize, pixels: &[u8]) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut file,
        u32::try_from(width).ok()?,
        u32::try_from(height).ok()?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(file)
}
