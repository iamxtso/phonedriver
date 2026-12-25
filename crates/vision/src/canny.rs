pub(crate) fn detect_edges(
    gray: &[u8],
    width: usize,
    height: usize,
    blur_radius: u32,
    thresh_low: f32,
    thresh_high: f32,
) -> Vec<u8> {
    let blurred = gaussian_blur(gray, width, height, blur_radius as usize);
    let (deriv_x, deriv_y) = gradient_three(&blurred, width, height);

    let mut intensity = vec![0f32; width * height];
    let mut angle = vec![0f32; width * height];
    let mut direction = vec![0i8; width * height];

    for i in 0..width * height {
        let dx = deriv_x[i] as f32;
        let dy = deriv_y[i] as f32;
        let dx_i = deriv_x[i] as i32;
        let dy_i = deriv_y[i] as i32;
        intensity[i] = dx.abs() + dy.abs();
        let pi_over_2 = std::f64::consts::FRAC_PI_2;
        let a = if dx_i == 0 {
            pi_over_2 as f32
        } else {
            ((dy_i as f64) / (dx_i as f64)).atan() as f32
        };
        angle[i] = a;
        let half_pi_over_4 = (std::f64::consts::PI / 8.0) as f32;
        let pi_over_4 = (std::f64::consts::PI / 4.0) as f32;
        let val = if a >= 0.0 {
            ((a + half_pi_over_4) / pi_over_4) as i32
        } else {
            ((a - half_pi_over_4) / pi_over_4) as i32
        };
        direction[i] = if val == -2 { 2 } else { val as i8 };
    }

    let suppressed = non_max_suppression(&intensity, &direction, width, height);
    hysteresis_threshold(
        &suppressed,
        &direction,
        width,
        height,
        thresh_low,
        thresh_high,
    )
}

fn gaussian_kernel(radius: usize) -> Vec<i32> {
    let radius_f = radius as f64;
    let sigma = (radius_f * 2.0 + 1.0) / 5.0;
    let mut values = Vec::with_capacity(radius * 2 + 1);
    let sqrt_2_pi = (2.0 * std::f64::consts::PI).sqrt();
    for i in (0..=radius).rev().chain(1..=radius) {
        let x = i as f64;
        let pdf = (-(x * x) / (2.0 * sigma * sigma)).exp() / (sigma * sqrt_2_pi);
        values.push(pdf as f32);
    }
    let total: f32 = values.iter().sum();
    for value in &mut values {
        *value /= total;
    }
    let max_abs = values.iter().fold(0f32, |acc, v| acc.max(v.abs()));
    let min_abs = values
        .iter()
        .map(|v| v.abs())
        .filter(|v| *v >= max_abs * (1.0 / 100.0))
        .fold(f32::MAX, f32::min);
    values.iter().map(|v| (v / min_abs) as i32).collect()
}

#[cfg(feature = "diagnostics")]
pub(crate) fn blur_gray(input: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
    gaussian_blur(input, width, height, radius)
}

fn gaussian_blur(input: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
    let kernel = gaussian_kernel(radius);
    let horizontal = convolve_horizontal_u8(&kernel, input, width, height);
    convolve_vertical_u8(&kernel, &horizontal, width, height)
}

fn convolve_horizontal_u8(kernel: &[i32], input: &[u8], width: usize, height: usize) -> Vec<u8> {
    let k_width = kernel.len();
    let offset = k_width / 2;
    let sum: i32 = kernel.iter().sum();
    let mut output = vec![0u8; width * height];
    if k_width >= width {
        for y in 0..height {
            for x in 0..width {
                let mut total = 0i32;
                let mut weight = 0i32;
                let start = (x as isize - offset as isize).max(0) as usize;
                let end = ((x as isize - offset as isize) + k_width as isize).min(width as isize)
                    as usize;
                for j in start..end {
                    let v = kernel[(j as isize - x as isize + offset as isize) as usize];
                    total += input[y * width + j] as i32 * v;
                    weight += v;
                }
                output[y * width + x] = ((total + weight / 2) / weight) as u8;
            }
        }
        return output;
    }
    let half_divisor = sum / 2;
    for y in 0..height {
        for x in 0..width {
            let mut total = 0i32;
            let mut weight = 0i32;
            if x < offset {
                let start = 0usize;
                let end = x + offset + 1;
                for j in start..end {
                    let k = j + offset - x;
                    let v = kernel[k];
                    total += input[y * width + j] as i32 * v;
                    weight += v;
                }
                output[y * width + x] = ((total + weight / 2) / weight) as u8;
            } else if x >= width - (k_width - offset - 1) {
                let start = x - offset;
                for j in start..width {
                    let k = j + offset - x;
                    let v = kernel[k];
                    total += input[y * width + j] as i32 * v;
                    weight += v;
                }
                output[y * width + x] = ((total + weight / 2) / weight) as u8;
            } else {
                for (k, &weight) in kernel.iter().enumerate() {
                    let j = x + k - offset;
                    total += input[y * width + j] as i32 * weight;
                }
                output[y * width + x] = ((total + half_divisor) / sum) as u8;
            }
        }
    }
    output
}

fn convolve_vertical_u8(kernel: &[i32], input: &[u8], width: usize, height: usize) -> Vec<u8> {
    let k_width = kernel.len();
    let offset = k_width / 2;
    let sum: i32 = kernel.iter().sum();
    let half_divisor = sum / 2;
    let mut output = vec![0u8; width * height];
    if k_width >= height {
        for y in 0..height {
            for x in 0..width {
                let mut total = 0i32;
                let mut weight = 0i32;
                let start = (y as isize - offset as isize).max(0) as usize;
                let end = ((y as isize - offset as isize) + k_width as isize).min(height as isize)
                    as usize;
                for i in start..end {
                    let v = kernel[(i as isize - y as isize + offset as isize) as usize];
                    total += input[i * width + x] as i32 * v;
                    weight += v;
                }
                output[y * width + x] = ((total + weight / 2) / weight) as u8;
            }
        }
        return output;
    }
    let unrolled = k_width == 3 || k_width == 5 || k_width == 7 || k_width == 9 || k_width == 11;
    let right_border = k_width - offset - 1;
    for y in 0..height {
        for x in 0..width {
            let mut total = 0i32;
            let mut weight = 0i32;
            if y < offset {
                let end = y + offset + 1;
                for i in 0..end {
                    let k = i + offset - y;
                    let v = kernel[k];
                    total += input[i * width + x] as i32 * v;
                    weight += v;
                }
                output[y * width + x] = ((total + weight / 2) / weight) as u8;
            } else if y >= height - right_border {
                let start = y - offset;
                for i in start..height {
                    let k = i + offset - y;
                    let v = kernel[k];
                    total += input[i * width + x] as i32 * v;
                    weight += v;
                }
                output[y * width + x] = ((total + weight / 2) / weight) as u8;
            } else {
                for (k, &weight) in kernel.iter().enumerate() {
                    let i = y + k - offset;
                    total += input[i * width + x] as i32 * weight;
                }
                if unrolled {
                    output[y * width + x] = ((total + half_divisor) / sum) as u8;
                } else {
                    output[y * width + x] =
                        (((total + half_divisor) as f64) * (1.0 / sum as f64)) as u8;
                }
            }
        }
    }
    output
}

fn gradient_three(input: &[u8], width: usize, height: usize) -> (Vec<i16>, Vec<i16>) {
    let mut dx = vec![0i16; width * height];
    let mut dy = vec![0i16; width * height];
    for y in 0..height {
        let y_prev = y.saturating_sub(1);
        let y_next = (y + 1).min(height - 1);
        for x in 0..width {
            let x_prev = x.saturating_sub(1);
            let x_next = (x + 1).min(width - 1);
            let left = input[y * width + x_prev] as i32;
            let right = input[y * width + x_next] as i32;
            dx[y * width + x] = (right - left) as i16;
            let up = input[y_prev * width + x] as i32;
            let down = input[y_next * width + x] as i32;
            dy[y * width + x] = (down - up) as i16;
        }
    }
    (dx, dy)
}

fn non_max_suppression(
    intensity: &[f32],
    direction: &[i8],
    width: usize,
    height: usize,
) -> Vec<f32> {
    let mut output = vec![0f32; width * height];
    for y in 0..height {
        for x in 0..width {
            let dir = direction[y * width + x];
            let (dx, dy): (isize, isize) = if dir == 0 {
                (1, 0)
            } else if dir == 1 {
                (1, 1)
            } else if dir == 2 {
                (0, 1)
            } else {
                (1, -1)
            };
            let middle = intensity[y * width + x];
            let lx = x as isize - dx;
            let ly = y as isize - dy;
            let rx = x as isize + dx;
            let ry = y as isize + dy;
            let left = if lx >= 0 && lx < width as isize && ly >= 0 && ly < height as isize {
                intensity[ly as usize * width + lx as usize]
            } else {
                0.0
            };
            let right = if rx >= 0 && rx < width as isize && ry >= 0 && ry < height as isize {
                intensity[ry as usize * width + rx as usize]
            } else {
                0.0
            };
            output[y * width + x] = if left > middle || right > middle {
                0.0
            } else {
                middle
            };
        }
    }
    output
}

const MARK_TRAVERSED: f32 = -1.0;

struct Segment {
    points: Vec<(i32, i32)>,
}

fn hysteresis_threshold(
    input_intensity: &[f32],
    direction: &[i8],
    width: usize,
    height: usize,
    thresh_low: f32,
    thresh_high: f32,
) -> Vec<u8> {
    let max = input_intensity.iter().fold(0f32, |acc, v| acc.max(*v));
    let lower = max * thresh_low;
    let upper = max * thresh_high;
    let mut output = vec![0u8; width * height];
    if lower <= 0.0 && upper <= 0.0 {
        return output;
    }
    let mut intensity = input_intensity.to_vec();
    let mut open: Vec<usize> = Vec::new();
    let mut contours: Vec<Vec<Segment>> = Vec::new();

    for y in 0..height {
        for x in 0..width {
            let idx = y * width + x;
            if intensity[idx] >= upper {
                let mut segments: Vec<Segment> = Vec::new();
                segments.push(Segment {
                    points: vec![(x as i32, y as i32)],
                });
                open.push(0);
                intensity[idx] = MARK_TRAVERSED;

                while let Some(seg_idx) = open.pop() {
                    let mut p = segments[seg_idx].points[0];
                    let mut index_inten = p.1 as usize * width + p.0 as usize;
                    let mut index_dir = index_inten;
                    let mut first = true;
                    let current_index = seg_idx;

                    loop {
                        let dir_value = direction[index_dir];
                        let (dx, dy): (i32, i32) = match dir_value {
                            0 => (0, 1),
                            1 => (1, -1),
                            2 => (1, 0),
                            -1 => (1, 1),
                            _ => panic!("unknown direction {dir_value}"),
                        };
                        let index_forward =
                            index_inten as isize + (dy * width as i32 + dx) as isize;
                        let index_backward =
                            index_inten as isize - (dy * width as i32 + dx) as isize;
                        let prev_index_dir = index_dir as isize;
                        let mut matched = false;
                        let (px, py) = (p.0, p.1);
                        let (fx, fy) = (px + dx, py + dy);
                        let (bx, by) = (px - dx, py - dy);

                        if in_bounds(fx, fy, width, height)
                            && intensity[index_forward as usize] >= lower
                        {
                            intensity[index_forward as usize] = MARK_TRAVERSED;
                            p = (fx, fy);
                            segments[current_index].points.push(p);
                            matched = true;
                            index_inten = index_forward as usize;
                            index_dir =
                                (prev_index_dir + (dy * width as i32 + dx) as isize) as usize;
                        }
                        if in_bounds(bx, by, width, height)
                            && intensity[index_backward as usize] >= lower
                        {
                            intensity[index_backward as usize] = MARK_TRAVERSED;
                            if matched {
                                let point = (bx, by);
                                let index = segments.len();
                                segments.push(Segment {
                                    points: vec![point],
                                });
                                open.push(index);
                            } else {
                                p = (bx, by);
                                segments[current_index].points.push(p);
                                matched = true;
                                index_inten = index_backward as usize;
                                index_dir =
                                    (prev_index_dir - (dy * width as i32 + dx) as isize) as usize;
                            }
                        }

                        if first || !matched {
                            let prior_match = matched;
                            for (ndx, ndy) in [
                                (1, 0),
                                (0, 1),
                                (-1, 0),
                                (0, -1),
                                (1, 1),
                                (1, -1),
                                (-1, 1),
                                (-1, -1),
                            ] {
                                let nx = px + ndx;
                                let ny = py + ndy;
                                if in_bounds(nx, ny, width, height) {
                                    let nidx = ny as usize * width + nx as usize;
                                    if intensity[nidx] >= lower {
                                        intensity[nidx] = MARK_TRAVERSED;
                                        if !matched {
                                            segments[current_index].points.push((nx, ny));
                                        } else {
                                            let index = segments.len();
                                            segments.push(Segment {
                                                points: vec![(nx, ny)],
                                            });
                                            open.push(index);
                                        }
                                        matched = true;
                                    }
                                }
                            }
                            if !matched {
                                break;
                            }
                            first = false;
                            if !prior_match {
                                p = *segments[current_index].points.last().unwrap();
                                index_inten = p.1 as usize * width + p.0 as usize;
                                index_dir = index_inten;
                            }
                        }
                    }
                }
                contours.push(segments);
            }
        }
    }
    for segments in contours {
        for segment in segments {
            for (x, y) in segment.points {
                output[y as usize * width + x as usize] = 1;
            }
        }
    }
    output
}

fn in_bounds(x: i32, y: i32, width: usize, height: usize) -> bool {
    x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height
}

#[cfg(test)]
mod tests {
    use super::gaussian_kernel;

    #[test]
    fn gaussian_kernels_match_boofcv_integer_conversion() {
        assert_eq!(gaussian_kernel(1), vec![1, 4, 1]);
        assert_eq!(gaussian_kernel(2), vec![1, 4, 7, 4, 1]);
        assert_eq!(gaussian_kernel(3), vec![1, 3, 7, 9, 7, 3, 1]);
        assert_eq!(gaussian_kernel(4), vec![1, 2, 6, 10, 11, 10, 6, 2, 1]);
    }
}
