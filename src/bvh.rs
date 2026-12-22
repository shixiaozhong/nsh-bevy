//! A local-space BVH over equal-sized instances. Moving the batch does not
//! invalidate it. A leaf is only a broad phase; the mesh still decides the hit.
use bevy::{
    prelude::*,
    shape::{Aabb3d, RayCast3d},
};

pub struct Index {
    nodes: Vec<Node>,
    order: Vec<usize>,
}

struct Node {
    bounds: Aabb3d,
    first: usize,
    end: usize,
    skip: usize,
}

impl Index {
    pub fn build(points: &[[f32; 3]], size: [f32; 3]) -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            order: (0..points.len()).collect(),
        };
        if !points.is_empty() {
            tree.partition(points, Vec3::from(size) * 0.5, 0, points.len());
        }
        tree
    }

    // Pre-order storage makes a missed subtree a single jump.
    fn partition(&mut self, points: &[[f32; 3]], half: Vec3, first: usize, end: usize) {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &i in &self.order[first..end] {
            let p = Vec3::from(points[i]);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let slot = self.nodes.len();
        let pad = half + (lo.abs().max(hi.abs()) + Vec3::ONE) * 1e-6;
        self.nodes.push(Node {
            bounds: Aabb3d::from_min_max(lo - pad, hi + pad),
            first,
            end,
            skip: 0,
        });
        if end - first > 8 {
            let axis = (hi - lo).max_position();
            let mid = (first + end) / 2;
            self.order[first..end].select_nth_unstable_by(mid - first, |&a, &b| {
                points[a][axis].total_cmp(&points[b][axis])
            });
            self.partition(points, half, first, mid);
            self.partition(points, half, mid, end);
        }
        self.nodes[slot].skip = self.nodes.len();
    }

    pub fn visit(&self, origin: Vec3, dir: Vec3, mut emit: impl FnMut(usize, &RayCast3d)) {
        // Only membership matters here. Distances are compared in world space later.
        let Ok(direction) = Dir3::new(dir) else {
            return;
        };
        let ray = RayCast3d::new(origin, direction, f32::INFINITY);
        let mut at = 0;
        while at < self.nodes.len() {
            let n = &self.nodes[at];
            if ray.aabb_intersection_at(&n.bounds).is_none() {
                at = n.skip;
                continue;
            }
            at += 1;
            if at == n.skip {
                for &i in &self.order[n.first..n.end] {
                    emit(i, &ray);
                }
            }
        }
    }
}
