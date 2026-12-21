//! A local-space BVH over equal-sized instances. Moving the batch does not
//! invalidate it. A leaf is only a broad phase; the mesh still decides the hit.
use crate::picking::overlaps;
use bevy::{camera::primitives::Aabb, prelude::*};

pub struct Index {
    nodes: Vec<Node>,
    order: Vec<usize>,
}

struct Node {
    bounds: Aabb,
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
            bounds: Aabb::from_min_max(lo - pad, hi + pad),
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

    pub fn visit(&self, origin: Vec3, dir: Vec3, mut emit: impl FnMut(usize)) {
        let mut at = 0;
        while at < self.nodes.len() {
            let n = &self.nodes[at];
            if !overlaps(origin, dir, &n.bounds, f32::INFINITY) {
                at = n.skip;
                continue;
            }
            at += 1;
            if at == n.skip {
                for &i in &self.order[n.first..n.end] {
                    emit(i);
                }
            }
        }
    }
}

// At most one worker per interactive canvas. Queued jobs hold weak references
// so replacing a scene does not pin its buffers. A full queue falls back to
// the same lazy path as a small batch.
use std::sync::{Arc, OnceLock, Weak, mpsc};
struct Job {
    points: Weak<[[f32; 3]]>,
    size: [f32; 3],
    slot: Weak<OnceLock<Index>>,
}

#[derive(Default)]
pub struct Builder(Option<mpsc::SyncSender<Job>>);
impl Builder {
    pub fn schedule(
        &mut self,
        points: &Arc<[[f32; 3]]>,
        size: [f32; 3],
        slot: &Arc<OnceLock<Index>>,
    ) {
        if points.len() < 1000 || slot.get().is_some() || Arc::weak_count(slot) > 0 {
            return;
        }
        if self.0.is_none() {
            let (tx, rx) = mpsc::sync_channel::<Job>(50);
            let worker = std::thread::Builder::new()
                .name("nsh-bevy-picking".into())
                .spawn(move || {
                    for job in rx {
                        if let (Some(slot), Some(points)) =
                            (job.slot.upgrade(), job.points.upgrade())
                        {
                            slot.get_or_init(|| Index::build(&points, job.size));
                        }
                    }
                });
            if let Err(e) = worker {
                log::warn!("拾取索引改用按需构建：{e}");
                return;
            }
            self.0 = Some(tx);
        }
        let job = Job {
            points: Arc::downgrade(points),
            size,
            slot: Arc::downgrade(slot),
        };
        if let Err(mpsc::TrySendError::Disconnected(_)) = self.0.as_ref().unwrap().try_send(job) {
            self.0 = None;
            log::warn!("拾取索引线程已退出，改用按需构建");
        }
    }
}
