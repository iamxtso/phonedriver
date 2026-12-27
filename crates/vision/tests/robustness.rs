use phonedriver_vision::{detect, DetectionConfig, DetectionError, ImageView, PixelFormat};

fn rgb(width: usize, height: usize, mut pixel: impl FnMut(usize, usize) -> [u8; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&pixel(x, y));
        }
    }
    data
}

fn gray(width: usize, height: usize, mut pixel: impl FnMut(usize, usize) -> u8) -> Vec<u8> {
    let mut data = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            data.push(pixel(x, y));
        }
    }
    data
}

fn view<'a>(width: usize, height: usize, data: &'a [u8], format: PixelFormat) -> ImageView<'a> {
    let channels = match format {
        PixelFormat::Gray8 => 1,
        PixelFormat::Rgb8 => 3,
        PixelFormat::Rgba8 => 4,
    };
    ImageView {
        width,
        height,
        stride: width * channels,
        format,
        data,
    }
}

fn assert_valid_regions(regions: &[phonedriver_vision::VisualRegion], width: usize, height: usize) {
    for (index, region) in regions.iter().enumerate() {
        assert_eq!(region.label, index);
        let b = region.bounds;
        assert!(b.min_x >= 0 && b.min_y >= 0);
        assert!(b.max_x <= width as i32 && b.max_y <= height as i32);
        assert!(b.min_x <= b.max_x && b.min_y <= b.max_y);
        let (cx, cy) = region.center();
        assert!(b.min_x <= cx && cx <= b.max_x);
        assert!(b.min_y <= cy && cy <= b.max_y);
    }
}

#[test]
fn rejects_invalid_dimensions_and_buffers() {
    let config = DetectionConfig::default();
    let data = [0u8; 12];
    let zero = ImageView {
        width: 0,
        height: 2,
        stride: 3,
        format: PixelFormat::Rgb8,
        data: &data,
    };
    assert!(matches!(
        detect(zero, &config),
        Err(DetectionError::InvalidDimensions { .. })
    ));
    let short = ImageView {
        width: 2,
        height: 2,
        stride: 6,
        format: PixelFormat::Rgb8,
        data: &data[..10],
    };
    assert!(matches!(
        detect(short, &config),
        Err(DetectionError::BufferTooShort { .. })
    ));
    let bad_stride = ImageView {
        width: 2,
        height: 2,
        stride: 5,
        format: PixelFormat::Rgb8,
        data: &data,
    };
    assert!(matches!(
        detect(bad_stride, &config),
        Err(DetectionError::InvalidStride { .. })
    ));
}

#[test]
fn rejects_invalid_configuration() {
    let data = gray(5, 5, |_, _| 255);
    let image = view(5, 5, &data, PixelFormat::Gray8);
    let config = DetectionConfig {
        canny_blur_radius: 0,
        ..DetectionConfig::default()
    };
    assert!(detect(image, &config).is_err());
    let config = DetectionConfig {
        canny_thresh_low: -0.1,
        ..DetectionConfig::default()
    };
    assert!(detect(image, &config).is_err());
    let config = DetectionConfig {
        canny_thresh_high: f32::NAN,
        ..DetectionConfig::default()
    };
    assert!(detect(image, &config).is_err());
    let config = DetectionConfig {
        density_dpi: 0.0,
        ..DetectionConfig::default()
    };
    assert!(detect(image, &config).is_err());
    let config = DetectionConfig {
        min_shape_area_dp: -1.0,
        ..DetectionConfig::default()
    };
    assert!(detect(image, &config).is_err());
}

#[test]
fn uniform_images_produce_no_regions() {
    let config = DetectionConfig::default();
    for (width, height) in [(1, 1), (2, 2), (3, 3), (17, 9), (64, 48)] {
        let gray_data = gray(width, height, |_, _| 128);
        let image = view(width, height, &gray_data, PixelFormat::Gray8);
        let result = detect(image, &config).unwrap();
        assert!(result.is_empty(), "gray {width}x{height}");

        let rgb_data = rgb(width, height, |_, _| [40, 40, 40]);
        let image = view(width, height, &rgb_data, PixelFormat::Rgb8);
        let result = detect(image, &config).unwrap();
        assert!(result.is_empty(), "rgb {width}x{height}");
    }
}

#[test]
fn tiny_images_do_not_panic_and_return_valid_regions() {
    let config = DetectionConfig::default();
    for (width, height) in [(1, 1), (1, 5), (5, 1), (2, 2), (3, 2), (2, 3), (4, 4)] {
        let data = gray(width, height, |x, y| if x == 0 || y == 0 { 0 } else { 255 });
        let image = view(width, height, &data, PixelFormat::Gray8);
        let regions = detect(image, &config).unwrap();
        assert_valid_regions(&regions, width, height);
    }
}

#[test]
fn structured_shapes_are_deterministic_and_valid() {
    let width = 220;
    let height = 140;
    let data = rgb(width, height, |x, y| {
        let in_a = (20..=90).contains(&x) && (20..=70).contains(&y);
        let in_b = (120..=200).contains(&x) && (50..=120).contains(&y);
        let in_c = (40..=80).contains(&x) && (90..=130).contains(&y);
        if in_a || in_b || in_c {
            [0, 0, 0]
        } else {
            [255, 255, 255]
        }
    });
    let config = DetectionConfig::default();
    let image = view(width, height, &data, PixelFormat::Rgb8);
    let first = detect(image, &config).unwrap();
    let second = detect(image, &config).unwrap();
    assert_eq!(first, second);
    assert!(!first.is_empty());
    assert_valid_regions(&first, width, height);
}

#[test]
fn dense_texture_is_deterministic_across_formats() {
    let width = 96;
    let height = 64;
    let mut state = 0x1234_5678u32;
    let mut pixels = Vec::with_capacity(width * height * 3);
    for _ in 0..width * height {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let r = (state >> 24) as u8;
        let g = (state >> 16) as u8;
        let b = (state >> 8) as u8;
        pixels.extend_from_slice(&[r, g, b]);
    }
    let mut rgba = Vec::with_capacity(width * height * 4);
    let mut i = 0;
    while i + 2 < pixels.len() {
        rgba.extend_from_slice(&[pixels[i], pixels[i + 1], pixels[i + 2], 17]);
        i += 3;
    }
    let config = DetectionConfig::default();
    let rgb_view = view(width, height, &pixels, PixelFormat::Rgb8);
    let rgba_view = view(width, height, &rgba, PixelFormat::Rgba8);
    let first = detect(rgb_view, &config).unwrap();
    let second = detect(rgba_view, &config).unwrap();
    assert_eq!(first, second);
    assert_eq!(first, detect(rgb_view, &config).unwrap());
    assert_valid_regions(&first, width, height);
}

#[test]
fn gray_and_equal_rgb_match() {
    let width = 80;
    let height = 60;
    let gray_data = gray(width, height, |x, y| ((x * 7 + y * 13) % 251) as u8);
    let rgb_data = rgb(width, height, |x, y| {
        let v = ((x * 7 + y * 13) % 251) as u8;
        [v, v, v]
    });
    let config = DetectionConfig::default();
    let from_gray = detect(view(width, height, &gray_data, PixelFormat::Gray8), &config).unwrap();
    let from_rgb = detect(view(width, height, &rgb_data, PixelFormat::Rgb8), &config).unwrap();
    assert_eq!(from_gray, from_rgb);
}

#[test]
fn padded_stride_matches_contiguous_rows() {
    let width = 50;
    let height = 40;
    let contiguous = rgb(width, height, |x, y| {
        let v = ((x * 11 + y * 5) % 256) as u8;
        [v, v.wrapping_mul(3), 255 - v]
    });
    let padding = 7;
    let mut padded = vec![0xAAu8; (width * 3 + padding) * height];
    for y in 0..height {
        let src = &contiguous[y * width * 3..(y + 1) * width * 3];
        let dst_start = y * (width * 3 + padding);
        padded[dst_start..dst_start + width * 3].copy_from_slice(src);
    }
    let config = DetectionConfig::default();
    let a = detect(view(width, height, &contiguous, PixelFormat::Rgb8), &config).unwrap();
    let padded_view = ImageView {
        width,
        height,
        stride: width * 3 + padding,
        format: PixelFormat::Rgb8,
        data: &padded,
    };
    let b = detect(padded_view, &config).unwrap();
    assert_eq!(a, b);
}

#[test]
fn density_changes_thresholds_without_changing_contract() {
    let width = 120;
    let height = 90;
    let data = gray(width, height, |x, y| {
        let inside = (10..40).contains(&x) && (10..30).contains(&y)
            || (60..110).contains(&x) && (40..80).contains(&y);
        if inside {
            0
        } else {
            255
        }
    });
    let image = view(width, height, &data, PixelFormat::Gray8);
    let low = DetectionConfig {
        density_dpi: 160.0,
        ..DetectionConfig::default()
    };
    let high = DetectionConfig {
        density_dpi: 320.0,
        ..DetectionConfig::default()
    };
    let a = detect(image, &low).unwrap();
    let b = detect(image, &high).unwrap();
    assert_valid_regions(&a, width, height);
    assert_valid_regions(&b, width, height);
    assert_eq!(a, detect(image, &low).unwrap());
}

#[test]
fn random_small_images_are_deterministic() {
    let config = DetectionConfig::default();
    for seed in 0..40u32 {
        let width = 8 + (seed as usize % 17);
        let height = 8 + ((seed as usize * 3) % 19);
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(7);
        let data = rgb(width, height, |_, _| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let r = (state >> 16) as u8;
            let g = (state >> 8) as u8;
            let b = state as u8;
            [r, g, b]
        });
        let image = view(width, height, &data, PixelFormat::Rgb8);
        let first = detect(image, &config).unwrap();
        let second = detect(image, &config).unwrap();
        assert_eq!(first, second, "seed {seed}");
        assert_valid_regions(&first, width, height);
    }
}

#[test]
fn empty_detection_on_tiny_valid_image() {
    let data = [0u8; 3];
    let config = DetectionConfig::default();
    let image = view(1, 1, &data, PixelFormat::Rgb8);
    assert!(detect(image, &config).unwrap().is_empty());
}
