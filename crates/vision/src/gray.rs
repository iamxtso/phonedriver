use crate::{ImageView, PixelFormat};

pub(crate) fn to_gray_u8(image: ImageView<'_>) -> Vec<u8> {
    let mut output = Vec::with_capacity(image.width * image.height);
    for y in 0..image.height {
        let row = image.row(y);
        match image.format {
            PixelFormat::Gray8 => output.extend_from_slice(row),
            PixelFormat::Rgb8 => {
                let mut i = 0;
                while i + 2 < row.len() {
                    output.push(average(row[i], row[i + 1], row[i + 2]));
                    i += 3;
                }
            }
            PixelFormat::Rgba8 => {
                let mut i = 0;
                while i + 3 < row.len() {
                    output.push(average(row[i], row[i + 1], row[i + 2]));
                    i += 4;
                }
            }
        }
    }
    output
}

fn average(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 + g as u32 + b as u32) / 3) as u8
}
