use crate::{ImageView, PixelFormat};

pub(crate) fn to_gray_u8(image: ImageView<'_>) -> Vec<u8> {
    let mut output = Vec::with_capacity(image.width * image.height);
    for y in 0..image.height {
        let row = image.row(y);
        match image.format {
            PixelFormat::Gray8 => output.extend_from_slice(row),
            PixelFormat::Rgb8 => {
                for pixel in row.chunks_exact(3) {
                    output.push(average(pixel[0], pixel[1], pixel[2]));
                }
            }
            PixelFormat::Rgba8 => {
                for pixel in row.chunks_exact(4) {
                    output.push(average(pixel[0], pixel[1], pixel[2]));
                }
            }
        }
    }
    output
}

fn average(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 + g as u32 + b as u32) / 3) as u8
}
