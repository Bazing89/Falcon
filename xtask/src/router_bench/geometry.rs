use falcon_engine::geom::V2;
use falcon_engine::geom::rtree::RTree;
use falcon_engine::geom::seg::Seg;

fn cross(o: V2, a: V2, b: V2) -> i128 {
    i128::from(a.x - o.x) * i128::from(b.y - o.y) - i128::from(a.y - o.y) * i128::from(b.x - o.x)
}

pub(super) fn properly_intersect(a: Seg, b: Seg) -> bool {
    let (d1, d2) = (cross(a.a, a.b, b.a).signum(), cross(a.a, a.b, b.b).signum());
    let (d3, d4) = (cross(b.a, b.b, a.a).signum(), cross(b.a, b.b, a.b).signum());
    d1 * d2 < 0 && d3 * d4 < 0
}

pub(super) fn angle_between(a: V2, b: V2) -> f64 {
    let (ax, ay, bx, by) = (f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y));
    (ax * by - ay * bx).atan2(ax * bx + ay * by).abs().to_degrees()
}

pub(super) fn length(seg: Seg) -> f64 {
    f64::from(seg.b.x - seg.a.x).hypot(f64::from(seg.b.y - seg.a.y))
}

pub(super) fn point_at(seg: Seg, along: f64) -> V2 {
    V2::new(seg.a.x + (f64::from(seg.b.x - seg.a.x) * along) as i32, seg.a.y + (f64::from(seg.b.y - seg.a.y) * along) as i32)
}

pub(super) struct Area {
    min: V2,
    max: V2,
    band_height: i64,
    bands: Vec<Vec<Seg>>,
}

const BANDS: i64 = 64;

impl Area {
    pub(super) fn new(points: &[V2]) -> Option<Area> {
        let first = *points.first()?;
        let (min, max) = points.iter().fold((first, first), |(lo, hi), p| (V2::new(lo.x.min(p.x), lo.y.min(p.y)), V2::new(hi.x.max(p.x), hi.y.max(p.y))));
        let band_height = (i64::from(max.y - min.y) / BANDS).max(1);
        let mut bands = vec![Vec::new(); BANDS as usize];
        for (k, &a) in points.iter().enumerate() {
            let b = points[(k + 1) % points.len()];
            let band = |y: i32| ((i64::from(y - min.y) / band_height).clamp(0, BANDS - 1)) as usize;
            for slot in &mut bands[band(a.y.min(b.y))..=band(a.y.max(b.y))] {
                slot.push(Seg::new(a, b));
            }
        }
        Some(Area { min, max, band_height, bands })
    }

    fn near_edges(&self, p: V2) -> &[Seg] {
        &self.bands[((i64::from(p.y - self.min.y) / self.band_height).clamp(0, BANDS - 1)) as usize]
    }

    pub(super) fn contains(&self, p: V2) -> bool {
        if p.x < self.min.x || p.x > self.max.x || p.y < self.min.y || p.y > self.max.y {
            return false;
        }
        let mut inside = false;
        for edge in self.near_edges(p) {
            let (a, b) = (edge.a, edge.b);
            if (a.y > p.y) != (b.y > p.y) {
                let x = f64::from(a.x) + (f64::from(p.y) - f64::from(a.y)) * (f64::from(b.x) - f64::from(a.x)) / (f64::from(b.y) - f64::from(a.y));
                if f64::from(p.x) < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    pub(super) fn touches(&self, seg: Seg) -> bool {
        let (lo, hi) = (V2::new(seg.a.x.min(seg.b.x), seg.a.y.min(seg.b.y)), V2::new(seg.a.x.max(seg.b.x), seg.a.y.max(seg.b.y)));
        if hi.x < self.min.x || lo.x > self.max.x || hi.y < self.min.y || lo.y > self.max.y {
            return false;
        }
        self.contains(seg.a) || self.contains(seg.b) || self.bands.iter().flatten().any(|edge| edge.intersects(&seg))
    }

    pub(super) fn distance(&self, seg: Seg) -> f64 {
        if self.contains(seg.a) || self.contains(seg.b) {
            return 0.0;
        }
        self.bands.iter().flatten().map(|edge| (edge.squared_distance_seg(&seg) as f64).sqrt()).fold(f64::INFINITY, f64::min)
    }
}

pub(super) enum Shape {
    Segment(Seg, i32),
    Area(Area),
}

pub(super) struct Obstacle {
    pub net: i32,
    pub shape: Shape,
}

impl Obstacle {
    fn bounds(&self) -> ([i64; 2], [i64; 2]) {
        let (lo, hi, pad) = match &self.shape {
            Shape::Segment(seg, half) => (V2::new(seg.a.x.min(seg.b.x), seg.a.y.min(seg.b.y)), V2::new(seg.a.x.max(seg.b.x), seg.a.y.max(seg.b.y)), *half),
            Shape::Area(area) => (area.min, area.max, 0),
        };
        ([i64::from(lo.x - pad), i64::from(lo.y - pad)], [i64::from(hi.x + pad), i64::from(hi.y + pad)])
    }
}

pub(super) struct Obstacles {
    items: Vec<Obstacle>,
    tree: RTree<usize, i64>,
}

impl Obstacles {
    pub(super) fn new(items: Vec<Obstacle>) -> Obstacles {
        let mut tree = RTree::new();
        for (index, item) in items.iter().enumerate() {
            let (min, max) = item.bounds();
            tree.insert(min, max, index);
        }
        Obstacles { items, tree }
    }

    pub(super) fn nearest_gap(&self, seg: Seg, half_width: i32, net: i32, reach: i32) -> Option<f64> {
        let grow = i64::from(reach) + i64::from(half_width);
        let min = [i64::from(seg.a.x.min(seg.b.x)) - grow, i64::from(seg.a.y.min(seg.b.y)) - grow];
        let max = [i64::from(seg.a.x.max(seg.b.x)) + grow, i64::from(seg.a.y.max(seg.b.y)) + grow];
        let mut best: Option<f64> = None;
        self.tree.search(min, max, |index| {
            let item = &self.items[index];
            if item.net != net || net == 0 {
                let distance = match &item.shape {
                    Shape::Segment(other, half) => (seg.squared_distance_seg(other) as f64).sqrt() - f64::from(*half),
                    Shape::Area(area) => area.distance(seg),
                };
                let gap = (distance - f64::from(half_width)).max(0.0);
                best = Some(best.map_or(gap, |found| found.min(gap)));
            }
            true
        });
        best.filter(|gap| *gap <= f64::from(reach))
    }
}
