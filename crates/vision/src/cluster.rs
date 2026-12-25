use crate::polygon::Polygon;
use crate::{DistanceMetric, FeatureAlgorithm};

#[derive(Clone, Copy)]
pub(crate) struct Feature {
    pub bounds: crate::Bounds,
}

struct Edge {
    a: usize,
    b: usize,
    weight: f64,
}

fn spanning_tree(shapes: &[Polygon], metric: DistanceMetric) -> Vec<Edge> {
    let n = shapes.len();
    let mut weights = vec![f64::MAX; n * n];
    for i in 0..n {
        for j in i..n {
            if i == j {
                weights[i * n + j] = f64::MAX;
            } else {
                let w = match metric {
                    DistanceMetric::MinEuclidean => shapes[i].min_distance(&shapes[j], 1.0, 1.0),
                    DistanceMetric::MinAnisotropic => shapes[i].min_distance(&shapes[j], 1.0, 9.0),
                };
                weights[i * n + j] = w;
                weights[j * n + i] = w;
            }
        }
    }
    let mut costs = vec![f64::MAX; n];
    let mut parent_for: Vec<Option<usize>> = vec![None; n];
    let mut order: Vec<usize> = Vec::new();
    let mut positions: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut explored = vec![false; n];
    let mut remaining = n;

    while remaining > 0 {
        let mut best: Option<usize> = None;
        for idx in 0..n {
            if explored[idx] {
                continue;
            }
            best = Some(match best {
                None => idx,
                Some(b) => {
                    if costs[b] > costs[idx] {
                        idx
                    } else {
                        b
                    }
                }
            });
        }
        let cur = best.unwrap();
        explored[cur] = true;
        remaining -= 1;
        for other in 0..n {
            if explored[other] {
                continue;
            }
            let w = weights[cur * n + other];
            if w < costs[other] {
                costs[other] = w;
                if parent_for[other].is_none() {
                    positions.insert(other, order.len());
                    order.push(other);
                }
                parent_for[other] = Some(cur);
            }
        }
    }
    order
        .into_iter()
        .filter_map(|child| {
            parent_for[child].map(|parent| Edge {
                a: child,
                b: parent,
                weight: weights[child * n + parent],
            })
        })
        .collect()
}

struct DisjointSet {
    parent: Vec<usize>,
    size: Vec<usize>,
}

impl DisjointSet {
    fn new(n: usize) -> Self {
        DisjointSet {
            parent: (0..n).collect(),
            size: vec![1; n],
        }
    }

    fn find(&mut self, element: usize) -> usize {
        let mut current = element;
        loop {
            let p = self.parent[current];
            if p != current {
                let grandparent = self.parent[p];
                current = p;
                self.parent[current] = grandparent;
            } else {
                return current;
            }
        }
    }

    fn union(&mut self, a: usize, b: usize) -> usize {
        let root_a = self.find(a);
        let root_b = self.find(b);
        if root_a != root_b {
            self.parent[root_a] = root_b;
            self.size[root_b] += self.size[root_a];
        }
        root_b
    }

    fn size_of(&mut self, element: usize) -> usize {
        let root = self.find(element);
        self.size[root]
    }

    fn groups(mut self) -> Vec<Vec<usize>> {
        let mut group_of_root: std::collections::HashMap<usize, usize> =
            std::collections::HashMap::new();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let n = self.parent.len();
        for element in 0..n {
            let root = self.find(element);
            let group_index = match group_of_root.get(&root) {
                Some(index) => *index,
                None => {
                    let index = groups.len();
                    group_of_root.insert(root, index);
                    groups.push(Vec::new());
                    index
                }
            };
            groups[group_index].push(element);
        }
        groups
    }
}

fn segment_tree(n: usize, edges: &[Edge], k: f64) -> Vec<Vec<usize>> {
    let mut ds = DisjointSet::new(n);
    let mut internal_diff = vec![0.0f64; n];
    let mut sorted: Vec<&Edge> = edges.iter().collect();
    sorted.sort_by(|a, b| java_double_cmp(a.weight, b.weight));
    for edge in sorted {
        let ca = ds.find(edge.a);
        let cb = ds.find(edge.b);
        if ca != cb {
            let tau_a = k / ds.size_of(ca) as f64;
            let tau_b = k / ds.size_of(cb) as f64;
            let threshold = java_min(internal_diff[ca] + tau_a, internal_diff[cb] + tau_b);
            if edge.weight <= threshold {
                let merged = ds.union(ca, cb);
                internal_diff[merged] = edge.weight;
            }
        }
    }
    ds.groups()
}

fn segment_tree_greedy(n: usize, edges: &[Edge], threshold: f64) -> Vec<Vec<usize>> {
    let mut ds = DisjointSet::new(n);
    for edge in edges {
        if edge.weight < threshold {
            ds.union(edge.a, edge.b);
        }
    }
    ds.groups()
}

pub(crate) fn segment_shapes(
    shapes: &[Polygon],
    metric: DistanceMetric,
    algorithm: FeatureAlgorithm,
    cluster_threshold: f64,
) -> Vec<Vec<usize>> {
    if shapes.is_empty() {
        return Vec::new();
    }
    let tree = spanning_tree(shapes, metric);
    match algorithm {
        FeatureAlgorithm::Greedy => segment_tree_greedy(shapes.len(), &tree, cluster_threshold),
        FeatureAlgorithm::Fh => segment_tree(shapes.len(), &tree, cluster_threshold),
    }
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

fn java_double_cmp(a: f64, b: f64) -> std::cmp::Ordering {
    if a < b {
        std::cmp::Ordering::Less
    } else if a > b {
        std::cmp::Ordering::Greater
    } else {
        let normalize = |v: f64| -> i64 {
            if v.is_nan() {
                f64::NAN.to_bits() as i64
            } else {
                v.to_bits() as i64
            }
        };
        normalize(a).cmp(&normalize(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polygon::PointF64;

    fn polygon_at(x: f64, y: f64) -> Polygon {
        Polygon {
            vertices: vec![
                PointF64 { x, y },
                PointF64 { x: x + 10.0, y },
                PointF64 {
                    x: x + 10.0,
                    y: y + 10.0,
                },
                PointF64 { x, y: y + 10.0 },
            ],
            area: 100.0,
            bounding_box: crate::Bounds {
                min_x: x as i32,
                min_y: y as i32,
                max_x: x as i32 + 10,
                max_y: y as i32 + 10,
            },
            perimeter: 40.0,
            circularity: 0.78,
            rectangularity: 1.0,
        }
    }

    #[test]
    fn disjoint_set_groups_partition_in_vertex_order() {
        let mut ds = DisjointSet::new(5);
        ds.union(0, 3);
        ds.union(4, 1);
        ds.union(2, 0);
        let groups = ds.groups();
        assert_eq!(groups, vec![vec![0, 2, 3], vec![1, 4]]);
    }

    #[test]
    fn greedy_and_fh_respect_their_threshold_rules() {
        let edges = vec![
            Edge {
                a: 0,
                b: 1,
                weight: 1.0,
            },
            Edge {
                a: 1,
                b: 2,
                weight: 2.0,
            },
            Edge {
                a: 2,
                b: 3,
                weight: 10.0,
            },
        ];
        let greedy = segment_tree_greedy(4, &edges, 5.0);
        assert_eq!(greedy, vec![vec![0, 1, 2], vec![3]]);
        let greedy_equal = segment_tree_greedy(4, &edges, 1.0);
        assert_eq!(greedy_equal, vec![vec![0], vec![1], vec![2], vec![3]]);
        let fh = segment_tree(4, &edges, 10.0);
        assert_eq!(fh, vec![vec![0, 1, 2], vec![3]]);
        let fh_all = segment_tree(4, &edges, 100.0);
        assert_eq!(fh_all, vec![vec![0, 1, 2, 3]]);
    }

    #[test]
    fn spanning_tree_is_deterministic_and_connects_all_shapes() {
        let shapes = vec![
            polygon_at(0.0, 0.0),
            polygon_at(100.0, 0.0),
            polygon_at(0.0, 100.0),
        ];
        let tree = spanning_tree(&shapes, DistanceMetric::MinEuclidean);
        assert_eq!(tree.len(), 2);
        let keys: Vec<usize> = tree.iter().map(|e| e.a).collect();
        assert_eq!(keys, vec![1, 2]);
        assert!(tree.iter().all(|e| e.weight.is_finite() && e.weight >= 0.0));
        let again = spanning_tree(&shapes, DistanceMetric::MinEuclidean);
        let again_keys: Vec<(usize, usize)> = again.iter().map(|e| (e.a, e.b)).collect();
        assert_eq!(again_keys, vec![(1, 0), (2, 0)]);
    }
}
