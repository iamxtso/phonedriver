use crate::Bounds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PointI32 {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PointF64 {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct Polygon {
    pub vertices: Vec<PointF64>,
    pub area: f64,
    pub bounding_box: Bounds,
    #[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
    pub perimeter: f64,
    pub circularity: f64,
    pub rectangularity: f64,
}

impl Polygon {
    fn from_vertices(vertices: Vec<PointI32>) -> Polygon {
        let data: Vec<PointF64> = vertices
            .into_iter()
            .map(|p| PointF64 {
                x: p.x as f64,
                y: p.y as f64,
            })
            .collect();
        let area = area_simple(&data);
        let mut p0x = data[0].x;
        let mut p0y = data[0].y;
        let mut p1x = data[0].x;
        let mut p1y = data[0].y;
        for p in &data {
            if p.x < p0x {
                p0x = p.x;
            } else if p.x > p1x {
                p1x = p.x;
            }
            if p.y < p0y {
                p0y = p.y;
            } else if p.y > p1y {
                p1y = p.y;
            }
        }
        let bounding_box = Bounds {
            min_x: p0x as i32,
            min_y: p0y as i32,
            max_x: p1x as i32,
            max_y: p1y as i32,
        };
        let mut perimeter = 0.0;
        for i in 0..data.len() {
            let a = data[i];
            let b = data[(i + 1) % data.len()];
            let dx = a.x - b.x;
            let dy = a.y - b.y;
            perimeter += (dx * dx + dy * dy).sqrt();
        }
        let mut circularity = 0.0;
        if perimeter > 0.0 {
            circularity = 12.566370614359172 * area / (perimeter * perimeter);
        }
        let bounding_box_area = (p1x - p0x) * (p1y - p0y);
        let mut rectangularity = 0.0;
        if bounding_box_area > 0.0 {
            rectangularity = area / bounding_box_area;
        }
        Polygon {
            vertices: data,
            area,
            bounding_box,
            perimeter,
            circularity,
            rectangularity,
        }
    }

    pub(crate) fn min_distance(&self, other: &Polygon, x_weight: f64, y_weight: f64) -> f64 {
        let (poly_a, poly_b) = if x_weight == 1.0 && y_weight == 1.0 {
            (self.vertices.clone(), other.vertices.clone())
        } else {
            let sx = x_weight.sqrt();
            let sy = y_weight.sqrt();
            let transform = |v: &[PointF64]| -> Vec<PointF64> {
                v.iter()
                    .map(|p| PointF64 {
                        x: sx * p.x,
                        y: sy * p.y,
                    })
                    .collect()
            };
            (transform(&self.vertices), transform(&other.vertices))
        };
        let mut min_dist = f64::MAX;
        for p in &poly_a {
            let dist = distance_polygon_point(&poly_b, *p);
            min_dist = java_min(min_dist, dist);
        }
        for p in &poly_b {
            let dist = distance_polygon_point(&poly_a, *p);
            min_dist = java_min(min_dist, dist);
        }
        min_dist
    }
}

fn area_simple(points: &[PointF64]) -> f64 {
    let mut total = 0.0;
    let mut v0 = points[0];
    let mut v1 = points[1];
    for &v2 in points.iter().skip(2) {
        total += v1.x * (v2.y - v0.y);
        v0 = v1;
        v1 = v2;
    }
    let mut v2 = points[0];
    total += v1.x * (v2.y - v0.y);
    v0 = v1;
    v1 = v2;
    v2 = points[1];
    total += v1.x * (v2.y - v0.y);
    (total / 2.0).abs()
}

fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}

fn distance_polygon_point(poly: &[PointF64], p: PointF64) -> f64 {
    let mut minimum = f64::MAX;
    let n = poly.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let d = distance_line_sq(poly[i], poly[j], p);
        if d < minimum {
            minimum = d;
        }
    }
    minimum.sqrt()
}

fn distance_line_sq(a: PointF64, b: PointF64, p: PointF64) -> f64 {
    let ab_x = b.x - a.x;
    let ab_y = b.y - a.y;
    let mut t = ab_x * (p.x - a.x) + ab_y * (p.y - a.y);
    t /= ab_x * ab_x + ab_y * ab_y;
    if t < 0.0 {
        point_distance_sq(a.x, a.y, p.x, p.y)
    } else if t > 1.0 {
        point_distance_sq(b.x, b.y, p.x, p.y)
    } else {
        point_distance_sq(a.x + t * ab_x, a.y + t * ab_y, p.x, p.y)
    }
}

fn point_distance_sq(x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let dx = x1 - x0;
    let dy = y1 - y0;
    dx * dx + dy * dy
}

pub(crate) fn contours_to_polygons(contours: &[Vec<PointI32>]) -> Vec<Polygon> {
    let mut polygons = Vec::new();
    for contour in contours {
        if contour.is_empty() {
            continue;
        }
        let vertices = PolylineSplitFit::new(contour).fit();
        if !vertices.is_empty() {
            polygons.push(Polygon::from_vertices(vertices));
        }
    }
    polygons
}

const MINIMUM_SIDE_LENGTH: i32 = 1;
const MINIMUM_SIDES: i32 = 3;
const MAXIMUM_SIDE_SAMPLES: i32 = 50;
const CORNER_PENALTY: f64 = 0.05;
const SPLIT_SCORE_THRESHOLD: f64 = 0.0;

struct PolylineSplitFit<'a> {
    contour: &'a [PointI32],
    points: i32,

    corner_at: Vec<i32>,
    corner_side_error: Vec<f64>,
    corner_split_at: Vec<i32>,
    corner_split_error_a: Vec<f64>,
    corner_split_error_b: Vec<f64>,
    corner_splittable: Vec<bool>,
    corner_prev: Vec<i32>,
    corner_next: Vec<i32>,
    corner_merged_error: Vec<f64>,
    corner_merged_valid: Vec<bool>,

    corners_used: i32,
    head: i32,
    tail: i32,
    sides: i32,

    best_score_of_size: Vec<f64>,
    winner_at: Vec<i32>,
    winner_error: Vec<f64>,
    winner_sides: i32,
    winner_score: f64,

    removed_side_error: f64,
}

#[derive(Clone, Copy)]
struct SplitResult {
    index: i32,
    score: f64,
}

impl<'a> PolylineSplitFit<'a> {
    fn new(contour: &'a [PointI32]) -> Self {
        let points = contour.len() as i32;
        let slots = contour.len() + 1;
        PolylineSplitFit {
            contour,
            points,
            corner_at: vec![0; slots],
            corner_side_error: vec![0.0; slots],
            corner_split_at: vec![0; slots],
            corner_split_error_a: vec![0.0; slots],
            corner_split_error_b: vec![0.0; slots],
            corner_splittable: vec![false; slots],
            corner_prev: vec![0; slots],
            corner_next: vec![0; slots],
            corner_merged_error: vec![0.0; slots],
            corner_merged_valid: vec![false; slots],
            corners_used: 0,
            head: -1,
            tail: -1,
            sides: 0,
            best_score_of_size: vec![f64::MAX; slots],
            winner_at: vec![0; slots],
            winner_error: vec![0.0; slots],
            winner_sides: 0,
            winner_score: f64::MAX,
            removed_side_error: 0.0,
        }
    }

    fn fit(mut self) -> Vec<PointI32> {
        if self.points < 3 {
            return Vec::new();
        }
        self.initial_triangle();
        self.save();
        self.split_until_no_size_left();
        self.vertices()
    }

    fn vertices(&self) -> Vec<PointI32> {
        if self.winner_sides < MINIMUM_SIDES {
            return Vec::new();
        }
        for i in 0..self.winner_sides as usize {
            let j = if i == 0 {
                (self.winner_sides - 1) as usize
            } else {
                i - 1
            };
            let a = self.contour[self.winner_at[i] as usize];
            let b = self.contour[self.winner_at[j] as usize];
            let dx = (a.x - b.x) as i64;
            let dy = (a.y - b.y) as i64;
            let length = ((dx * dx + dy * dy) as f64).sqrt();
            let limit = (0.1 * length).max(3.0);
            if self.winner_error[i] >= limit * limit {
                return Vec::new();
            }
        }
        (0..self.winner_sides as usize)
            .map(|i| self.contour[self.winner_at[i] as usize])
            .collect()
    }

    fn initial_triangle(&mut self) {
        let seed = self.corner_seed();
        let result = self.select_split_point(0, seed);
        let first_index = result.index;
        let first_score = result.score;
        let result = self.select_split_point(seed, 0);
        if first_score >= result.score {
            self.append_corner(first_index);
            self.append_corner(seed);
        } else {
            self.append_corner(seed);
            self.append_corner(result.index);
        }
        let third = self.maximum_distance(
            self.corner_at[self.head as usize],
            self.corner_at[self.corner_next[self.head as usize] as usize],
        );
        self.append_corner(third);
        self.order_triangle();
        self.score_every_side();
    }

    fn corner_seed(&self) -> i32 {
        let a = self.contour[0];
        let mut best = -1;
        let mut best_distance = -f64::MAX;
        for i in 1..self.points {
            let d = distance_sq_points(a, self.contour[i as usize]);
            if d > best_distance {
                best_distance = d;
                best = i;
            }
        }
        best
    }

    fn maximum_distance(&self, index_a: i32, index_b: i32) -> i32 {
        let a = self.contour[index_a as usize];
        let b = self.contour[index_b as usize];
        let mut best = -1;
        let mut best_distance = -f64::MAX;
        for i in 0..self.points {
            let c = self.contour[i as usize];
            let d = distance_abs(a, c) + distance_abs(b, c);
            if d > best_distance {
                best_distance = d;
                best = i;
            }
        }
        best
    }

    fn order_triangle(&mut self) {
        let a = self.head;
        let b = self.corner_next[a as usize];
        let c = self.corner_next[b as usize];
        if circular_distance_p(
            self.corner_at[a as usize],
            self.corner_at[b as usize],
            self.points,
        ) <= circular_distance_p(
            self.corner_at[a as usize],
            self.corner_at[c as usize],
            self.points,
        ) {
            return;
        }
        self.head = a;
        self.tail = b;
        self.corner_prev[a as usize] = -1;
        self.corner_next[a as usize] = c;
        self.corner_prev[c as usize] = a;
        self.corner_next[c as usize] = b;
        self.corner_prev[b as usize] = c;
        self.corner_next[b as usize] = -1;
    }

    fn score_every_side(&mut self) {
        let mut corner = self.head;
        while corner >= 0 {
            let at = self.corner_at[corner as usize];
            let succ = self.successor(corner);
            self.corner_side_error[corner as usize] =
                self.compute_side_error(at, self.corner_at[succ as usize]);
            corner = self.corner_next[corner as usize];
        }
        corner = self.head;
        while corner >= 0 {
            self.compute_potential_split(corner, self.sides < MINIMUM_SIDES);
            corner = self.corner_next[corner as usize];
        }
    }

    fn split_until_no_size_left(&mut self) {
        while self.sides < self.points {
            if !self.increase_sides_by_one() {
                break;
            }
        }
        while let Some(corner) = self.select_corner_to_remove() {
            self.remove_corner_and_save(corner);
        }
    }

    fn increase_sides_by_one(&mut self) -> bool {
        let selected = match self.select_corner_to_split() {
            Some(c) => c,
            None => return false,
        };
        self.corner_side_error[selected as usize] = self.corner_split_error_a[selected as usize];
        let corner = self.allocate_corner(
            self.corner_split_at[selected as usize],
            self.corner_split_error_b[selected as usize],
        );
        self.insert_after(selected, corner);
        self.compute_potential_split(corner, self.sides < MINIMUM_SIDES);
        self.compute_potential_split(selected, self.sides < MINIMUM_SIDES);
        self.save();
        true
    }

    fn select_corner_to_split(&self) -> Option<i32> {
        let mut selected = -1;
        let mut best_change = -f64::MAX;
        let mut corner = self.head;
        while corner >= 0 {
            if self.corner_splittable[corner as usize] {
                let mut change = self.corner_side_error[corner as usize] * 2.0
                    - self.corner_split_error_a[corner as usize]
                    - self.corner_split_error_b[corner as usize];
                if change < 0.0 {
                    change = -change;
                }
                if change > best_change {
                    best_change = change;
                    selected = corner;
                }
            }
            corner = self.corner_next[corner as usize];
        }
        if selected < 0 {
            None
        } else {
            Some(selected)
        }
    }

    fn select_corner_to_remove(&mut self) -> Option<i32> {
        if self.sides <= MINIMUM_SIDES {
            return None;
        }
        let mut target = self.head;
        let mut best = -1;
        let mut best_score = -f64::MAX;
        while target >= 0 {
            let pred = self.predecessor(target);
            let before = (self.corner_side_error[pred as usize]
                + self.corner_side_error[target as usize])
                / 2.0
                + CORNER_PENALTY;
            let after = self.merged_side_error(target);
            if before - after > best_score {
                best_score = before - after;
                best = target;
                self.removed_side_error = after;
            }
            target = self.corner_next[target as usize];
        }
        if best >= 0 {
            Some(best)
        } else {
            panic!("no corner to remove from {} sides", self.sides)
        }
    }

    fn merged_side_error(&mut self, corner: i32) -> f64 {
        if !self.corner_merged_valid[corner as usize] {
            let pred = self.predecessor(corner);
            let succ = self.successor(corner);
            self.corner_merged_error[corner as usize] = self
                .compute_side_error(self.corner_at[pred as usize], self.corner_at[succ as usize]);
            self.corner_merged_valid[corner as usize] = true;
        }
        self.corner_merged_error[corner as usize]
    }

    fn remove_corner_and_save(&mut self, corner: i32) {
        let previous = self.predecessor(corner);
        let following = self.successor(corner);
        self.corner_side_error[previous as usize] = self.removed_side_error;
        self.unlink(corner);
        self.corner_merged_valid[previous as usize] = false;
        self.corner_merged_valid[following as usize] = false;
        self.save();
    }

    fn compute_potential_split(&mut self, corner: i32, must_split: bool) {
        let following = self.successor(corner);
        self.corner_splittable[corner as usize] = self.can_be_split(corner, must_split);
        if !self.corner_splittable[corner as usize] {
            return;
        }
        let from = circular_plus_p_offset(
            self.corner_at[corner as usize],
            MINIMUM_SIDE_LENGTH,
            self.points,
        );
        let to = circular_minus_p_offset(
            self.corner_at[following as usize],
            MINIMUM_SIDE_LENGTH,
            self.points,
        );
        let result = self.select_split_point(from, to);
        let location = result.index;
        let split_length =
            circular_distance_p(self.corner_at[corner as usize], location, self.points);
        debug_assert!(split_length >= MINIMUM_SIDE_LENGTH);
        debug_assert!(self.points - split_length >= MINIMUM_SIDE_LENGTH);
        self.corner_split_at[corner as usize] = location;
        self.corner_split_error_a[corner as usize] =
            self.compute_side_error(self.corner_at[corner as usize], location);
        self.corner_split_error_b[corner as usize] =
            self.compute_side_error(location, self.corner_at[following as usize]);
    }

    fn can_be_split(&self, corner: i32, must_split: bool) -> bool {
        let length = circular_distance_p(
            self.corner_at[corner as usize],
            self.corner_at[self.successor(corner) as usize],
            self.points,
        );
        if length <= 2 * MINIMUM_SIDE_LENGTH {
            return false;
        }
        must_split || self.corner_side_error[corner as usize] > SPLIT_SCORE_THRESHOLD
    }

    fn save(&mut self) {
        if CORNER_PENALTY * self.sides as f64 > self.winner_score {
            return;
        }
        let score = self.compute_score();
        let slot = (self.sides - MINIMUM_SIDES) as usize;
        if not_greater(self.best_score_of_size[slot], score) {
            return;
        }
        self.best_score_of_size[slot] = score;
        if not_less(score, self.winner_score)
            && !(score == self.winner_score && self.sides < self.winner_sides)
        {
            return;
        }
        self.winner_score = score;
        self.winner_sides = self.sides;
        let mut i = 0usize;
        let mut corner = self.head;
        while corner >= 0 {
            self.winner_at[i] = self.corner_at[corner as usize];
            self.winner_error[i] = self.corner_side_error[corner as usize];
            i += 1;
            corner = self.corner_next[corner as usize];
        }
    }

    fn compute_score(&self) -> f64 {
        let mut sum = 0.0;
        let mut corner = self.head;
        while corner >= 0 {
            sum += self.corner_side_error[corner as usize];
            corner = self.corner_next[corner as usize];
        }
        sum / self.sides as f64 + CORNER_PENALTY * self.sides as f64
    }

    fn compute_side_error(&self, index_a: i32, index_b: i32) -> f64 {
        let a = self.contour[index_a as usize];
        let ax = a.x as f64;
        let ay = a.y as f64;
        let b = self.contour[index_b as usize];
        let bx = b.x as f64;
        let by = b.y as f64;
        let mut sum = 0.0;
        let (length, samples);
        if index_b >= index_a {
            length = index_b - index_a - 1;
            samples = length.min(MAXIMUM_SIDE_SAMPLES);
            for i in 0..samples {
                let offset = index_a + 1 + length * i / samples;
                let point = self.contour[offset as usize];
                sum += distance_line_sq_f64(ax, ay, bx, by, point.x as f64, point.y as f64);
            }
            if samples > 0 {
                sum /= samples as f64;
            }
        } else {
            length = self.points - index_a - 1 + index_b;
            samples = length.min(MAXIMUM_SIDE_SAMPLES);
            for i in 0..samples {
                let where_ = length * i / samples;
                let offset = (index_a + 1 + where_) % self.points;
                let point = self.contour[offset as usize];
                sum += distance_line_sq_f64(ax, ay, bx, by, point.x as f64, point.y as f64);
            }
            if samples > 0 {
                sum /= samples as f64;
            }
        }
        if samples > 0 {
            sum
        } else {
            0.0
        }
    }

    fn select_split_point(&self, index_a: i32, index_b: i32) -> SplitResult {
        let start = self.contour[index_a as usize];
        let end = self.contour[index_b as usize];
        let px = start.x as f64;
        let py = start.y as f64;
        let sx = (end.x - start.x) as f64;
        let sy = (end.y - start.y) as f64;
        let mut result = SplitResult {
            index: index_a,
            score: -1.0,
        };
        if index_b >= index_a {
            for i in (index_a + 1)..index_b {
                let point = self.contour[i as usize];
                let distance =
                    distance_sq_line_param(px, py, sx, sy, point.x as f64, point.y as f64);
                if distance > result.score {
                    result.score = distance;
                    result.index = i;
                }
            }
        } else {
            let span = self.points - index_a + index_b;
            for i in 1..span {
                let offset = (index_a + i) % self.points;
                let point = self.contour[offset as usize];
                let distance =
                    distance_sq_line_param(px, py, sx, sy, point.x as f64, point.y as f64);
                if distance > result.score {
                    result.score = distance;
                    result.index = offset;
                }
            }
        }
        result
    }

    fn allocate_corner(&mut self, at: i32, side_error: f64) -> i32 {
        let corner = self.corners_used;
        self.corners_used += 1;
        let idx = corner as usize;
        self.corner_at[idx] = at;
        self.corner_side_error[idx] = side_error;
        self.corner_split_at[idx] = -1;
        self.corner_split_error_a[idx] = -1.0;
        self.corner_split_error_b[idx] = -1.0;
        self.corner_splittable[idx] = true;
        self.corner_prev[idx] = -1;
        self.corner_next[idx] = -1;
        self.corner_merged_valid[idx] = false;
        corner
    }

    fn append_corner(&mut self, at: i32) -> i32 {
        let corner = self.allocate_corner(at, -1.0);
        self.corner_prev[corner as usize] = self.tail;
        if self.tail >= 0 {
            self.corner_next[self.tail as usize] = corner;
        } else {
            self.head = corner;
        }
        self.tail = corner;
        self.sides += 1;
        corner
    }

    fn insert_after(&mut self, after: i32, corner: i32) {
        self.corner_prev[corner as usize] = after;
        self.corner_next[corner as usize] = self.corner_next[after as usize];
        if self.corner_next[after as usize] >= 0 {
            let next = self.corner_next[after as usize];
            self.corner_prev[next as usize] = corner;
        } else {
            self.tail = corner;
        }
        self.corner_next[after as usize] = corner;
        self.sides += 1;
    }

    fn unlink(&mut self, corner: i32) {
        let previous = self.corner_prev[corner as usize];
        let following = self.corner_next[corner as usize];
        if previous >= 0 {
            self.corner_next[previous as usize] = following;
        } else {
            self.head = following;
        }
        if following >= 0 {
            self.corner_prev[following as usize] = previous;
        } else {
            self.tail = previous;
        }
        self.sides -= 1;
    }

    fn successor(&self, corner: i32) -> i32 {
        if self.corner_next[corner as usize] >= 0 {
            self.corner_next[corner as usize]
        } else {
            self.head
        }
    }

    fn predecessor(&self, corner: i32) -> i32 {
        if self.corner_prev[corner as usize] >= 0 {
            self.corner_prev[corner as usize]
        } else {
            self.tail
        }
    }
}

fn distance_sq_points(a: PointI32, b: PointI32) -> f64 {
    let dx = (b.x - a.x) as f64;
    let dy = (b.y - a.y) as f64;
    dx * dx + dy * dy
}

fn distance_abs(a: PointI32, b: PointI32) -> f64 {
    let dx = (b.x - a.x) as f64;
    let dy = (b.y - a.y) as f64;
    dx.abs() + dy.abs()
}

fn circular_distance_p(index0: i32, index1: i32, size: i32) -> i32 {
    let mut difference = index1 - index0;
    if difference < 0 {
        difference += size;
    }
    difference
}

fn not_greater(a: f64, b: f64) -> bool {
    a.partial_cmp(&b) != Some(std::cmp::Ordering::Greater)
}

fn not_less(a: f64, b: f64) -> bool {
    a.partial_cmp(&b) != Some(std::cmp::Ordering::Less)
}

fn circular_plus_p_offset(index: i32, offset: i32, size: i32) -> i32 {
    (index + offset) % size
}

fn circular_minus_p_offset(index: i32, offset: i32, size: i32) -> i32 {
    let index = index - offset;
    if index < 0 {
        size + index
    } else {
        index
    }
}

fn distance_line_sq_f64(ax: f64, ay: f64, bx: f64, by: f64, px: f64, py: f64) -> f64 {
    let ab_x = bx - ax;
    let ab_y = by - ay;
    let mut t = ab_x * (px - ax) + ab_y * (py - ay);
    t /= ab_x * ab_x + ab_y * ab_y;
    if t < 0.0 {
        point_distance_sq_xy(ax, ay, px, py)
    } else if t > 1.0 {
        point_distance_sq_xy(bx, by, px, py)
    } else {
        point_distance_sq_xy(ax + t * ab_x, ay + t * ab_y, px, py)
    }
}

fn point_distance_sq_xy(x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let dx = x1 - x0;
    let dy = y1 - y0;
    dx * dx + dy * dy
}

fn distance_sq_line_param(px: f64, py: f64, sx: f64, sy: f64, x: f64, y: f64) -> f64 {
    let scale = sx.abs().max(sy.abs());
    let nsx = sx / scale;
    let nsy = sy / scale;
    let mut t = nsx * (x - px) + nsy * (y - py);
    t /= nsx * nsx + nsy * nsy;
    let a = (sx / scale) * t + px;
    let b = (sy / scale) * t + py;
    let dx = x - a;
    let dy = y - b;
    dx * dx + dy * dy
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(size: i32) -> Vec<PointF64> {
        vec![
            PointF64 { x: 0.0, y: 0.0 },
            PointF64 {
                x: size as f64,
                y: 0.0,
            },
            PointF64 {
                x: size as f64,
                y: size as f64,
            },
            PointF64 {
                x: 0.0,
                y: size as f64,
            },
        ]
    }

    #[test]
    fn polygon_area_perimeter_and_features_match_geometry() {
        let square = square(10);
        assert_eq!(area_simple(&square), 100.0);
        let vertices = vec![
            PointI32 { x: 0, y: 0 },
            PointI32 { x: 10, y: 0 },
            PointI32 { x: 10, y: 10 },
            PointI32 { x: 0, y: 10 },
        ];
        let polygon = Polygon::from_vertices(vertices);
        assert_eq!(polygon.area, 100.0);
        assert_eq!(polygon.perimeter, 40.0);
        assert!((polygon.circularity - std::f64::consts::FRAC_PI_4).abs() < 1e-12);
        assert_eq!(polygon.rectangularity, 1.0);
        assert_eq!(polygon.bounding_box.min_x, 0);
        assert_eq!(polygon.bounding_box.max_x, 10);
        assert_eq!(polygon.min_distance(&polygon, 1.0, 1.0), 0.0);
    }

    #[test]
    fn polyline_fit_rectangle_and_circle_are_contained_in_input() {
        let mut rectangle = Vec::new();
        for x in 0..120 {
            rectangle.push(PointI32 { x: 4 + x, y: 3 });
        }
        for y in 0..80 {
            rectangle.push(PointI32 { x: 124, y: 3 + y });
        }
        for x in (1..=120).rev() {
            rectangle.push(PointI32 { x: 4 + x, y: 83 });
        }
        for y in (1..=80).rev() {
            rectangle.push(PointI32 { x: 4, y: 3 + y });
        }
        let vertices = PolylineSplitFit::new(&rectangle).fit();
        assert!(!vertices.is_empty());
        for v in &vertices {
            assert!(rectangle.contains(v));
        }
        assert!(vertices.len() >= 4 && vertices.len() <= 6);

        let steps = 560;
        let mut circle = Vec::new();
        for i in 0..steps {
            let angle = 2.0 * std::f64::consts::PI * i as f64 / steps as f64;
            circle.push(PointI32 {
                x: (100.0 + 70.0 * angle.cos()).round() as i32,
                y: (100.0 + 70.0 * angle.sin()).round() as i32,
            });
        }
        circle.dedup();
        let vertices = PolylineSplitFit::new(&circle).fit();
        assert!(!vertices.is_empty());
        for v in &vertices {
            assert!(circle.contains(v));
        }
        assert!(vertices.len() >= 8);
    }

    #[test]
    fn polyline_fit_random_chains_are_deterministic_and_bounded() {
        let mut state = 7u32;
        let mut next = || {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((state >> 16) % 7) as i32 - 3
        };
        for size in 3..120 {
            let mut x = 60;
            let mut y = 60;
            let chain: Vec<PointI32> = (0..size)
                .map(|_| {
                    x = (x + next()).clamp(0, 200);
                    y = (y + next()).clamp(0, 200);
                    PointI32 { x, y }
                })
                .collect();
            let a = PolylineSplitFit::new(&chain).fit();
            let b = PolylineSplitFit::new(&chain).fit();
            assert_eq!(a, b);
            for v in &a {
                assert!(chain.contains(v));
            }
        }
    }

    #[test]
    fn short_chains_return_no_polygon() {
        assert!(PolylineSplitFit::new(&[]).fit().is_empty());
        assert!(PolylineSplitFit::new(&[PointI32 { x: 1, y: 1 }])
            .fit()
            .is_empty());
        assert!(
            PolylineSplitFit::new(&[PointI32 { x: 1, y: 1 }, PointI32 { x: 2, y: 2 }])
                .fit()
                .is_empty()
        );
    }
}

#[cfg(test)]
mod split_fit_regressions {
    use super::*;

    #[test]
    fn degenerate_chain_stays_bounded() {
        let chain = vec![PointI32 { x: 5, y: 5 }; 8];
        let vertices = PolylineSplitFit::new(&chain).fit();
        assert!(vertices.iter().all(|v| *v == PointI32 { x: 5, y: 5 }));
    }
}
