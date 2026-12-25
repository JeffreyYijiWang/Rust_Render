use crate::{
    hittable::{HitRecord, Hittable, Interval},
    math::Vec3,
    ray::Ray,
    settings::Accel,
};
use rand::rngs::StdRng;
use std::cell::Cell;
pub type Object = Box<dyn Hittable>;
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}
impl Bounds {
    pub fn union(self, b: Self) -> Self {
        Self {
            min: self.min.min(b.min),
            max: self.max.max(b.max),
        }
    }
    pub fn area(self) -> f64 {
        let d = self.max - self.min;
        2. * (d.x * d.y + d.x * d.z + d.y * d.z)
    }
    pub fn center(self) -> Vec3 {
        self.min * 0.5 + self.max * 0.5
    }
    pub fn pad(self) -> Self {
        let e = ((Vec3::splat(1e-6) - (self.max - self.min)) * 0.5).max(Vec3::ZERO);
        Self {
            min: self.min - e,
            max: self.max + e,
        }
    }
    pub fn entry(self, ray: &Ray, mut r: Interval) -> Option<f64> {
        if !ray.origin.is_finite() || !ray.direction.is_finite() || r.min > r.max {
            return None;
        }
        for i in 0..3 {
            let d = ray.direction[i];
            let o = ray.origin[i];
            if d == 0. {
                if o < self.min[i] || o > self.max[i] {
                    return None;
                }
                continue;
            }
            let a = (self.min[i] - o) / d;
            let b = (self.max[i] - o) / d;
            r.min = r.min.max(a.min(b));
            r.max = r.max.min(a.max(b));
            if r.max < r.min {
                return None;
            }
        }
        Some(r.min)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub bounds: Bounds,
    pub first: u32,
    pub count: u32,
    pub right: u32,
}
pub struct Tree {
    pub nodes: Vec<Node>,
    pub order: Vec<usize>,
}
const BINS: usize = 12;
fn split(bounds: &[Bounds], ids: &mut [usize], mode: Accel) -> usize {
    let mut lo = Vec3::splat(f64::INFINITY);
    let mut hi = -lo;
    for &id in ids.iter() {
        let p = bounds[id].center();
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let extent = hi - lo;
    if mode == Accel::Sah {
        let mut best = (f64::INFINITY, 0, 0);
        let bin = |id: usize, a: usize| {
            (((bounds[id].center()[a] - lo[a]) / extent[a] * BINS as f64) as usize).min(BINS - 1)
        };
        for axis in 0..3 {
            if extent[axis] <= 1e-12 {
                continue;
            }
            let mut bins = [(0usize, None::<Bounds>); BINS];
            for &id in ids.iter() {
                let (n, bb) = &mut bins[bin(id, axis)];
                *n += 1;
                *bb = Some(bb.map_or(bounds[id], |b| b.union(bounds[id])));
            }
            let mut costs = [0.; BINS];
            for reverse in [false, true] {
                let mut n = 0;
                let mut bb = None::<Bounds>;
                for k in 0..BINS {
                    let i = if reverse { BINS - 1 - k } else { k };
                    if reverse {
                        costs[i] += bb.map_or(0., |b| b.area() * n as f64);
                    }
                    n += bins[i].0;
                    if let Some(b) = bins[i].1 {
                        bb = Some(bb.map_or(b, |a| a.union(b)));
                    }
                    if !reverse {
                        costs[i] += bb.map_or(0., |b| b.area() * n as f64);
                    }
                }
            }
            for (i, &v) in costs[..BINS - 1].iter().enumerate() {
                if v < best.0 {
                    best = (v, axis, i);
                }
            }
        }
        if best.0.is_finite() {
            let mut mid = 0;
            for i in 0..ids.len() {
                if bin(ids[i], best.1) <= best.2 {
                    ids.swap(i, mid);
                    mid += 1;
                }
            }
            if mid > 0 && mid < ids.len() {
                return mid;
            }
        }
    }
    let axis = extent.max_position();
    let mid = ids.len() / 2;
    ids.select_nth_unstable_by(mid, |&i, &j| {
        bounds[i].center()[axis]
            .total_cmp(&bounds[j].center()[axis])
            .then(i.cmp(&j))
    });
    mid
}
pub fn flatten(bounds: &[Bounds], mode: Accel, leaf: usize) -> Tree {
    let mut tree = Tree {
        nodes: Vec::new(),
        order: (0..bounds.len()).collect(),
    };
    fn build(
        nodes: &mut Vec<Node>,
        b: &[Bounds],
        ids: &mut [usize],
        base: usize,
        mode: Accel,
        leaf: usize,
        depth: u32,
    ) -> u32 {
        let idx = nodes.len();
        let bounds = ids.iter().map(|&i| b[i]).reduce(Bounds::union).unwrap();
        nodes.push(Node {
            bounds,
            first: base as u32,
            count: ids.len() as u32,
            right: 0,
        });
        // A depth cap bounds both construction recursion and the traversal stack.
        if ids.len() > leaf.max(1) && depth < 60 && mode != Accel::None {
            let mid = split(b, ids, mode);
            let (a, c) = ids.split_at_mut(mid);
            let (left, right) = if a.len() + c.len() >= 4096 && depth < 6 {
                // Both tasks own disjoint index slices. Rebase just the right
                // subtree's internal links before appending it in preorder.
                let mut sibling = Vec::new();
                let (left, _) = rayon::join(
                    || build(nodes, b, a, base, mode, leaf, depth + 1),
                    || build(&mut sibling, b, c, base + mid, mode, leaf, depth + 1),
                );
                let right = nodes.len() as u32;
                for node in &mut sibling {
                    if node.count == 0 {
                        node.first += right;
                        node.right += right;
                    }
                }
                nodes.extend(sibling);
                (left, right)
            } else {
                (
                    build(nodes, b, a, base, mode, leaf, depth + 1),
                    build(nodes, b, c, base + mid, mode, leaf, depth + 1),
                )
            };
            nodes[idx] = Node {
                bounds,
                first: left,
                count: 0,
                right,
            };
        }
        idx as u32
    }
    if !bounds.is_empty() {
        build(&mut tree.nodes, bounds, &mut tree.order, 0, mode, leaf, 0);
    }
    tree
}
pub struct World {
    objects: Vec<Object>,
    nodes: Vec<Node>,
    brute: bool,
}
pub fn build(objects: Vec<Object>) -> Object {
    configured(objects, Accel::Median, 4)
}
pub fn configured(objects: Vec<Object>, mode: Accel, leaf: usize) -> Object {
    let boxes: Vec<_> = objects.iter().map(|o| o.bounds().pad()).collect();
    let tree = flatten(&boxes, mode, leaf);
    let mut slots: Vec<_> = objects.into_iter().map(Some).collect();
    let objects = tree
        .order
        .into_iter()
        .map(|id| slots[id].take().unwrap())
        .collect();
    Box::new(World {
        objects,
        nodes: tree.nodes,
        brute: mode == Accel::None,
    })
}
thread_local! {pub static COUNTS:Cell<Option<[u64;3]>>=const{Cell::new(None)};}
impl World {
    fn search(
        &self,
        ray: &Ray,
        mut range: Interval,
        rng: &mut StdRng,
        any: bool,
    ) -> Option<HitRecord<'_>> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut stack = [(0u32, 0f64); 64];
        let mut len = 1;
        stack[0].1 = range.min;
        let mut hit = None;
        let mut counts = [0u64; 3];
        while len > 0 {
            len -= 1;
            let (id, t) = stack[len];
            if t >= range.max {
                continue;
            }
            let node = &self.nodes[id as usize];
            counts[0] += 1;
            if id == 0 && !self.brute {
                counts[1] += 1;
                if node.bounds.entry(ray, range).is_none() {
                    break;
                }
            }
            if node.count != 0 {
                let start = node.first as usize;
                for object in &self.objects[start..start + node.count as usize] {
                    counts[2] += 1;
                    if let Some(h) = object.hit(ray, range, rng) {
                        range.max = h.t;
                        hit = Some(h);
                        if any {
                            len = 0;
                            break;
                        }
                    }
                }
            } else {
                counts[1] += 2;
                let entry = |i: u32| {
                    (
                        i,
                        self.nodes[i as usize]
                            .bounds
                            .entry(ray, range)
                            .unwrap_or(f64::INFINITY),
                    )
                };
                let mut a = entry(node.first);
                let mut b = entry(node.right);
                if a.1 < b.1 {
                    std::mem::swap(&mut a, &mut b);
                }
                for item in [a, b] {
                    if item.1 < range.max {
                        stack[len] = item;
                        len += 1;
                    }
                }
            }
        }
        if let Some(mut c) = COUNTS.get() {
            for i in 0..3 {
                c[i] += counts[i];
            }
            COUNTS.set(Some(c));
        }
        hit
    }
}
impl Hittable for World {
    fn bounds(&self) -> Bounds {
        self.nodes.first().map_or(
            Bounds {
                min: Vec3::ZERO,
                max: Vec3::ZERO,
            },
            |x| x.bounds,
        )
    }
    fn hit(&self, r: &Ray, range: Interval, rng: &mut StdRng) -> Option<HitRecord<'_>> {
        self.search(r, range, rng, false)
    }
    fn occluded(&self, r: &Ray, range: Interval, rng: &mut StdRng) -> bool {
        self.search(r, range, rng, true).is_some()
    }
}
