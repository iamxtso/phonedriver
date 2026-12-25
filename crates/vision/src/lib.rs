mod binary;
mod canny;
mod cluster;
mod gray;
mod polygon;

#[cfg(feature = "diagnostics")]
pub mod diagnostics;

use std::fmt;

/// Pixel layout of an [`ImageView`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// One byte per pixel.
    Gray8,
    /// Three bytes per pixel: red, green, blue.
    Rgb8,
    /// Four bytes per pixel: red, green, blue, alpha. Alpha is ignored.
    Rgba8,
}

impl PixelFormat {
    fn channels(self) -> usize {
        match self {
            PixelFormat::Gray8 => 1,
            PixelFormat::Rgb8 => 3,
            PixelFormat::Rgba8 => 4,
        }
    }
}

/// Borrowed, row-strided image view.
#[derive(Debug, Clone, Copy)]
pub struct ImageView<'a> {
    pub width: usize,
    pub height: usize,
    /// Distance in bytes between the start of consecutive rows.
    pub stride: usize,
    pub format: PixelFormat,
    pub data: &'a [u8],
}

impl<'a> ImageView<'a> {
    pub fn validate(&self) -> Result<(), DetectionError> {
        if self.width == 0 || self.height == 0 {
            return Err(DetectionError::InvalidDimensions {
                width: self.width,
                height: self.height,
            });
        }
        let row_bytes = self.width.checked_mul(self.format.channels()).ok_or(
            DetectionError::InvalidDimensions {
                width: self.width,
                height: self.height,
            },
        )?;
        if self.stride < row_bytes {
            return Err(DetectionError::InvalidStride {
                stride: self.stride,
                minimum: row_bytes,
            });
        }
        let required = (self.height - 1)
            .checked_mul(self.stride)
            .and_then(|offset| offset.checked_add(row_bytes))
            .ok_or(DetectionError::BufferTooShort {
                required: usize::MAX,
            })?;
        if self.data.len() < required {
            return Err(DetectionError::BufferTooShort { required });
        }
        Ok(())
    }

    pub(crate) fn row(&self, y: usize) -> &'a [u8] {
        let start = y * self.stride;
        &self.data[start..start + self.width * self.format.channels()]
    }
}

/// Metric between polygon vertices for clustering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceMetric {
    MinEuclidean,
    /// Distances use `x` and `9 * y` scaling before taking the minimum.
    MinAnisotropic,
}

/// Clustering algorithm applied to the polygon minimum spanning tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureAlgorithm {
    Greedy,
    Fh,
}

/// Density-dependent detector configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectionConfig {
    pub canny_blur_radius: u32,
    pub canny_thresh_low: f32,
    pub canny_thresh_high: f32,
    /// Device density in dots per inch. Thresholds scale relative to `160` dpi.
    pub density_dpi: f64,
    pub min_shape_area_dp: f64,
    pub min_rectangularity: f64,
    pub min_circularity: f64,
    pub distance_metric: DistanceMetric,
    pub feature_algorithm: FeatureAlgorithm,
    pub cluster_threshold_dp: f64,
    pub parent_area_dp: f64,
}

impl Default for DetectionConfig {
    fn default() -> Self {
        Self {
            canny_blur_radius: 1,
            canny_thresh_low: 0.05,
            canny_thresh_high: 0.1,
            density_dpi: 160.0,
            min_shape_area_dp: 10.0,
            min_rectangularity: 0.2,
            min_circularity: 0.2,
            distance_metric: DistanceMetric::MinEuclidean,
            feature_algorithm: FeatureAlgorithm::Fh,
            cluster_threshold_dp: 15.0,
            parent_area_dp: 1000.0,
        }
    }
}

impl DetectionConfig {
    pub fn validate(&self) -> Result<(), DetectionError> {
        if self.canny_blur_radius == 0 {
            return Err(DetectionError::InvalidConfig(
                "canny_blur_radius must be greater than zero",
            ));
        }
        if !self.canny_thresh_low.is_finite()
            || !self.canny_thresh_high.is_finite()
            || self.canny_thresh_low < 0.0
            || self.canny_thresh_high < 0.0
            || self.canny_thresh_low > 1.0
            || self.canny_thresh_high > 1.0
        {
            return Err(DetectionError::InvalidConfig(
                "canny thresholds must be finite values in 0..=1",
            ));
        }
        if !self.density_dpi.is_finite() || self.density_dpi <= 0.0 {
            return Err(DetectionError::InvalidConfig(
                "density_dpi must be finite and greater than zero",
            ));
        }
        for (name, value) in [
            ("min_shape_area_dp", self.min_shape_area_dp),
            ("min_rectangularity", self.min_rectangularity),
            ("min_circularity", self.min_circularity),
            ("cluster_threshold_dp", self.cluster_threshold_dp),
            ("parent_area_dp", self.parent_area_dp),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(DetectionError::InvalidConfig(name));
            }
        }
        Ok(())
    }
}

/// Axis-aligned pixel bounds. `max_x` and `max_y` are exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bounds {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl Bounds {
    pub fn width(self) -> i32 {
        self.max_x - self.min_x
    }

    pub fn height(self) -> i32 {
        self.max_y - self.min_y
    }

    /// Integer floored-toward-zero centre used by the reference implementation.
    pub fn center(self) -> (i32, i32) {
        (
            self.min_x + self.width() / 2,
            self.min_y + self.height() / 2,
        )
    }

    pub fn contains(self, other: Bounds) -> bool {
        other.max_x <= self.max_x
            && other.min_x >= self.min_x
            && other.max_y <= self.max_y
            && other.min_y >= self.min_y
    }

    fn merge(self, other: Bounds) -> Bounds {
        Bounds {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    const EMPTY: Bounds = Bounds {
        min_x: i32::MAX,
        min_y: i32::MAX,
        max_x: i32::MIN,
        max_y: i32::MIN,
    };
}

/// One detected visual region and its dense, deterministic label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualRegion {
    pub label: usize,
    pub bounds: Bounds,
}

impl VisualRegion {
    pub fn center(&self) -> (i32, i32) {
        self.bounds.center()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetectionError {
    InvalidDimensions { width: usize, height: usize },
    InvalidStride { stride: usize, minimum: usize },
    BufferTooShort { required: usize },
    InvalidConfig(&'static str),
}

impl fmt::Display for DetectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DetectionError::InvalidDimensions { width, height } => {
                write!(f, "invalid image dimensions: {width}x{height}")
            }
            DetectionError::InvalidStride { stride, minimum } => {
                write!(f, "row stride {stride} is smaller than minimum {minimum}")
            }
            DetectionError::BufferTooShort { required } => {
                write!(f, "image buffer is shorter than required {required} bytes")
            }
            DetectionError::InvalidConfig(message) => write!(f, "invalid configuration: {message}"),
        }
    }
}

impl std::error::Error for DetectionError {}

/// Detect ordered visual regions from an in-memory image.
pub fn detect(
    image: ImageView<'_>,
    config: &DetectionConfig,
) -> Result<Vec<VisualRegion>, DetectionError> {
    image.validate()?;
    config.validate()?;

    let gray = gray::to_gray_u8(image);
    let edges = canny::detect_edges(
        &gray,
        image.width,
        image.height,
        config.canny_blur_radius,
        config.canny_thresh_low,
        config.canny_thresh_high,
    );
    let dilated = binary::dilate8(&edges, image.width, image.height);
    let contours = binary::external_contours(&dilated, image.width, image.height);
    let polygons = polygon::contours_to_polygons(&contours);
    Ok(regions_from_polygons(&polygons, config))
}

fn regions_from_polygons(
    polygons: &[polygon::Polygon],
    config: &DetectionConfig,
) -> Vec<VisualRegion> {
    let density_scale = config.density_dpi / 160.0;
    let area_scale = density_scale * density_scale;
    let min_shape_area_px = config.min_shape_area_dp * area_scale;
    let parent_area_thresh_px = config.parent_area_dp * area_scale;
    let cluster_threshold_px = config.cluster_threshold_dp * density_scale;

    let shapes: Vec<polygon::Polygon> = polygons
        .iter()
        .filter(|p| {
            let is_rectangular = p.rectangularity > config.min_rectangularity;
            let is_circular = p.circularity > config.min_circularity;
            let is_large_enough = p.area >= min_shape_area_px;
            is_large_enough && (is_rectangular || is_circular)
        })
        .cloned()
        .collect();

    let groups = cluster::segment_shapes(
        &shapes,
        config.distance_metric,
        config.feature_algorithm,
        cluster_threshold_px,
    );

    let features: Vec<cluster::Feature> = groups
        .into_iter()
        .map(|group| {
            let bounds = group.into_iter().fold(Bounds::EMPTY, |acc, index| {
                acc.merge(shapes[index].bounding_box)
            });
            cluster::Feature { bounds }
        })
        .collect();

    features
        .iter()
        .enumerate()
        .filter(|(index, feature)| {
            let parent_area = features
                .iter()
                .enumerate()
                .filter(|(other, candidate)| {
                    *other != *index && candidate.bounds.contains(feature.bounds)
                })
                .map(|(_, candidate)| {
                    let area = candidate
                        .bounds
                        .width()
                        .wrapping_mul(candidate.bounds.height());
                    area as f64
                })
                .fold(None, |best: Option<f64>, area| {
                    Some(match best {
                        Some(current) => current.min(area),
                        None => area,
                    })
                });
            match parent_area {
                None => true,
                Some(area) => area >= parent_area_thresh_px,
            }
        })
        .map(|(_, feature)| *feature)
        .enumerate()
        .map(|(label, feature)| VisualRegion {
            label,
            bounds: feature.bounds,
        })
        .collect()
}

/// One edge analysis with all regions and, with `diagnostics`, the intermediate shapes.
#[cfg(feature = "diagnostics")]
pub struct Analysis {
    pub regions: Vec<VisualRegion>,
    /// All features with nested children kept (`parent_area_dp = 0`).
    pub all_regions: Vec<VisualRegion>,
    pub contours: Vec<Vec<(i32, i32)>>,
    pub polygons: Vec<Vec<(i32, i32)>>,
    pub features: Vec<diagnostics::PolygonFeature>,
}

/// Runs the detector and the debug diagnostics from one edge stage; `config` supplies the thresholds.
#[cfg(feature = "diagnostics")]
pub fn analyze(image: ImageView<'_>, config: &DetectionConfig) -> Result<Analysis, DetectionError> {
    image.validate()?;
    config.validate()?;

    let gray = gray::to_gray_u8(image);
    let edges = canny::detect_edges(
        &gray,
        image.width,
        image.height,
        config.canny_blur_radius,
        config.canny_thresh_low,
        config.canny_thresh_high,
    );
    let dilated = binary::dilate8(&edges, image.width, image.height);
    let raw_contours = binary::external_contours(&dilated, image.width, image.height);
    let polygons = polygon::contours_to_polygons(&raw_contours);
    let contour_points: Vec<Vec<(i32, i32)>> = raw_contours
        .iter()
        .map(|c| c.iter().map(|p| (p.x, p.y)).collect())
        .collect();
    let polygon_points: Vec<Vec<(i32, i32)>> = polygons
        .iter()
        .map(|p| {
            p.vertices
                .iter()
                .map(|v| (v.x as i32, v.y as i32))
                .collect()
        })
        .collect();
    let features: Vec<diagnostics::PolygonFeature> = polygons
        .iter()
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
        .collect();
    let regions = regions_from_polygons(&polygons, config);
    let mut all = config.clone();
    all.parent_area_dp = 0.0;
    let all_regions = regions_from_polygons(&polygons, &all);
    Ok(Analysis {
        regions,
        all_regions,
        contours: contour_points,
        polygons: polygon_points,
        features,
    })
}
