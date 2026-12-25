use crate::polygon::PointI32;

pub(crate) fn dilate8(input: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut output = vec![0u8; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0i32;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && nx < width as isize && ny >= 0 && ny < height as isize {
                        sum += input[ny as usize * width + nx as usize] as i32;
                    }
                }
            }
            output[y * width + x] = if sum > 0 { 1 } else { 0 };
        }
    }
    output
}

pub(crate) fn external_contours(input: &[u8], width: usize, height: usize) -> Vec<Vec<PointI32>> {
    let work_width = width + 2;
    let work_height = height + 2;
    let mut work = vec![0i8; work_width * work_height];
    for y in 0..height {
        for x in 0..width {
            work[(y + 1) * work_width + (x + 1)] = input[y * width + x] as i8;
        }
    }
    let offsets: [isize; 8] = [
        1,
        1 + work_width as isize,
        work_width as isize,
        -1 + work_width as isize,
        -1,
        -1 - work_width as isize,
        -(work_width as isize),
        1 - work_width as isize,
    ];
    let next_direction = [6usize, 7, 0, 1, 2, 3, 4, 5];
    let mut contours: Vec<Vec<PointI32>> = Vec::new();
    let mut tracer = Tracer {
        work: &mut work,
        offsets,
        next_direction,
        dir: 0,
        x: 0,
        y: 0,
        index_binary: 0,
    };
    let mut current_points: Vec<PointI32> = Vec::new();

    for y in 1..work_height - 1 {
        let mut x: usize = 1;
        let mut index_binary = y * work_width + 1;
        let end = index_binary + work_width - 2;
        loop {
            let delta = find_not_zero(tracer.work, index_binary, end) - index_binary;
            index_binary += delta;
            if index_binary == end {
                break;
            }
            x += delta;

            if tracer.work[index_binary] == 1 {
                current_points.clear();
                if tracer.trace(x as i32, y as i32, true, &mut current_points) {
                    let n = current_points.len();
                    if n < i32::MAX as usize {
                        contours.push(current_points.clone());
                    }
                }
            }

            let delta = find_zero(tracer.work, index_binary, end) - index_binary;
            index_binary += delta;
            if index_binary == end {
                break;
            }
            x += delta;

            if tracer.work[index_binary - 1] == 1 {
                current_points.clear();
                tracer.trace((x - 1) as i32, y as i32, false, &mut current_points);
            } else {
                tracer.work[index_binary - 1] = -2;
            }
        }
    }
    contours
}

fn find_not_zero(data: &[i8], mut index: usize, end: usize) -> usize {
    while index < end && data[index] == 0 {
        index += 1;
    }
    index
}

fn find_zero(data: &[i8], mut index: usize, end: usize) -> usize {
    while index < end && data[index] != 0 {
        index += 1;
    }
    index
}

struct Tracer<'a> {
    work: &'a mut [i8],
    offsets: [isize; 8],
    next_direction: [usize; 8],
    dir: usize,
    x: i32,
    y: i32,
    index_binary: usize,
}

impl Tracer<'_> {
    fn trace(
        &mut self,
        initial_x: i32,
        initial_y: i32,
        mut external: bool,
        points: &mut Vec<PointI32>,
    ) -> bool {
        if external {
            self.index_binary =
                initial_y as usize * (self.offsets[2] as usize) + initial_x as usize;
            if self.work[(self.index_binary as isize + self.offsets[5]) as usize] != 0
                || self.work[(self.index_binary as isize + self.offsets[6]) as usize] != 0
                || self.work[(self.index_binary as isize + self.offsets[7]) as usize] != 0
            {
                external = false;
            }
        }
        self.dir = if external { 7 } else { 6 };
        self.x = initial_x;
        self.y = initial_y;
        self.index_binary = self.y as usize * (self.offsets[2] as usize) + self.x as usize;
        points.push(PointI32 {
            x: self.x - 1,
            y: self.y - 1,
        });
        self.work[self.index_binary] = -2;

        if !self.search_not_zero() {
            return true;
        }
        let initial_dir = self.dir;
        self.move_to_next();
        self.dir = self.next_direction[self.dir];

        loop {
            let found = self.search_not_zero();
            let _ = found;
            if self.work[self.index_binary] != -2 {
                self.work[self.index_binary] = -1;
            } else if self.x != initial_x || self.y != initial_y {
                return false;
            } else if self.dir == initial_dir {
                return external;
            }
            points.push(PointI32 {
                x: self.x - 1,
                y: self.y - 1,
            });
            self.move_to_next();
            self.dir = self.next_direction[self.dir];
        }
    }

    fn search_not_zero(&mut self) -> bool {
        if self.work[(self.index_binary as isize + self.offsets[self.dir]) as usize] != 0 {
            return true;
        }
        for _ in 0..7 {
            self.dir = (self.dir + 1) % 8;
            if self.work[(self.index_binary as isize + self.offsets[self.dir]) as usize] != 0 {
                return true;
            }
        }
        self.dir = (self.dir + 1) % 8;
        false
    }

    fn move_to_next(&mut self) {
        self.index_binary = (self.index_binary as isize + self.offsets[self.dir]) as usize;
        let stride = self.offsets[2] as usize;
        self.x = (self.index_binary % stride) as i32;
        self.y = (self.index_binary / stride) as i32;
    }
}
