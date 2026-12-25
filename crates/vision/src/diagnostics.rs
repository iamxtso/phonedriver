use crate::{DetectionConfig, ImageView, PixelFormat};

pub type PolygonFeature = (i32, i32, i32, i32, f64, f64, f64, f64);

pub struct GrayImage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

pub struct EdgeStage {
    pub width: usize,
    pub height: usize,
    pub gray: Vec<u8>,
    pub edges: Vec<u8>,
    pub dilated: Vec<u8>,
}

pub fn gray(image: ImageView<'_>) -> Result<GrayImage, crate::DetectionError> {
    image.validate()?;
    Ok(GrayImage {
        width: image.width,
        height: image.height,
        data: crate::gray::to_gray_u8(image),
    })
}

pub fn edge_stage(
    image: ImageView<'_>,
    config: &DetectionConfig,
) -> Result<EdgeStage, crate::DetectionError> {
    image.validate()?;
    config.validate()?;
    let gray = crate::gray::to_gray_u8(image);
    let edges = crate::canny::detect_edges(
        &gray,
        image.width,
        image.height,
        config.canny_blur_radius,
        config.canny_thresh_low,
        config.canny_thresh_high,
    );
    let dilated = crate::binary::dilate8(&edges, image.width, image.height);
    Ok(EdgeStage {
        width: image.width,
        height: image.height,
        gray,
        edges,
        dilated,
    })
}

pub fn contours(
    image: ImageView<'_>,
    config: &DetectionConfig,
) -> Result<Vec<Vec<(i32, i32)>>, crate::DetectionError> {
    let stage = edge_stage(image, config)?;
    let contours = crate::binary::external_contours(&stage.dilated, stage.width, stage.height);
    Ok(contours
        .into_iter()
        .map(|c| c.into_iter().map(|p| (p.x, p.y)).collect())
        .collect())
}

pub fn polygon_stage(
    image: ImageView<'_>,
    config: &DetectionConfig,
) -> Result<Vec<Vec<(i32, i32)>>, crate::DetectionError> {
    let stage = edge_stage(image, config)?;
    let contours = crate::binary::external_contours(&stage.dilated, stage.width, stage.height);
    let polygons = crate::polygon::contours_to_polygons(&contours);
    Ok(polygons
        .into_iter()
        .map(|p| {
            p.vertices
                .into_iter()
                .map(|v| (v.x as i32, v.y as i32))
                .collect()
        })
        .collect())
}

pub fn polygon_features(
    image: ImageView<'_>,
    config: &DetectionConfig,
) -> Result<Vec<PolygonFeature>, crate::DetectionError> {
    let stage = edge_stage(image, config)?;
    let contours = crate::binary::external_contours(&stage.dilated, stage.width, stage.height);
    let polygons = crate::polygon::contours_to_polygons(&contours);
    Ok(polygons
        .into_iter()
        .map(|p| {
            (
                p.bounding_box.min_x,
                p.bounding_box.min_y,
                p.bounding_box.max_x,
                p.bounding_box.max_y,
                p.area,
                p.perimeter,
                p.circularity,
                p.rectangularity,
            )
        })
        .collect())
}

pub fn decode_rgb(
    width: usize,
    height: usize,
    rgb: &[u8],
) -> Result<ImageView<'_>, crate::DetectionError> {
    let view = ImageView {
        width,
        height,
        stride: width * 3,
        format: PixelFormat::Rgb8,
        data: rgb,
    };
    view.validate()?;
    Ok(view)
}

pub fn blurred_from_gray(gray: &[u8], width: usize, height: usize, radius: u32) -> Vec<u8> {
    crate::canny::blur_gray(gray, width, height, radius as usize)
}

pub fn edges_from_gray(
    gray: &[u8],
    width: usize,
    height: usize,
    config: &DetectionConfig,
) -> Result<Vec<u8>, crate::DetectionError> {
    config.validate()?;
    Ok(crate::canny::detect_edges(
        gray,
        width,
        height,
        config.canny_blur_radius,
        config.canny_thresh_low,
        config.canny_thresh_high,
    ))
}

pub fn dilate_from_edges(edges: &[u8], width: usize, height: usize) -> Vec<u8> {
    crate::binary::dilate8(edges, width, height)
}

pub fn contours_from_dilated(dilated: &[u8], width: usize, height: usize) -> Vec<Vec<(i32, i32)>> {
    crate::binary::external_contours(dilated, width, height)
        .into_iter()
        .map(|c| c.into_iter().map(|p| (p.x, p.y)).collect())
        .collect()
}

pub fn polygons_from_contours(contours: &[Vec<(i32, i32)>]) -> Vec<Vec<(i32, i32)>> {
    let points: Vec<Vec<crate::polygon::PointI32>> = contours
        .iter()
        .map(|c| {
            c.iter()
                .map(|(x, y)| crate::polygon::PointI32 { x: *x, y: *y })
                .collect()
        })
        .collect();
    crate::polygon::contours_to_polygons(&points)
        .into_iter()
        .map(|p| {
            p.vertices
                .into_iter()
                .map(|v| (v.x as i32, v.y as i32))
                .collect()
        })
        .collect()
}
