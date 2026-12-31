//! One bounded queue per CPU. A claim removes exactly one ready bit.
//! No borrowed buffers or locks cross CPUs. This batch precedes the runtime queue.
use core::{
    fmt::Write,
    sync::atomic::{AtomicUsize, Ordering},
};
const LANES: usize = 8;
const SHARDS: usize = 32;
#[repr(align(64))]
struct Queue {
    ready: AtomicUsize,
    completed: AtomicUsize,
    stolen: AtomicUsize,
}
static QUEUES: [Queue; LANES] = [const {
    Queue {
        ready: AtomicUsize::new(0),
        completed: AtomicUsize::new(0),
        stolen: AtomicUsize::new(0),
    }
}; LANES];
pub(super) fn init(count: usize) {
    for (i, q) in QUEUES[..count].iter().enumerate() {
        let mask = (i..SHARDS).step_by(count).fold(0, |v, j| v | (1usize << j));
        q.ready.store(mask, Ordering::Release);
    }
}
fn claim(q: &Queue) -> Option<usize> {
    q.ready
        .try_update(Ordering::AcqRel, Ordering::Acquire, |v| {
            (v != 0).then(|| v & (v - 1))
        })
        .ok()
        .map(|v| v.trailing_zeros() as usize)
}
pub(super) fn run(lane: usize, count: usize, width: usize, height: usize) {
    let here = &QUEUES[lane];
    // The first dispatch is affinity-bound. No other CPU may take it.
    crate::graphics::font::prepare(lane, SHARDS + count);
    crate::desktop::theme::prepare_photo(lane, SHARDS + count, width, height);
    here.completed.fetch_add(1, Ordering::Release);
    for offset in 0..count {
        let victim = &QUEUES[(lane + offset) % count];
        while let Some(job) = claim(victim) {
            if offset != 0 {
                here.stolen.fetch_add(1, Ordering::Relaxed);
            }
            crate::graphics::font::prepare(job + count, SHARDS + count);
            crate::desktop::theme::prepare_photo(job + count, SHARDS + count, width, height);
            here.completed.fetch_add(1, Ordering::Release);
        }
    }
    // Resumable kernel jobs yield at band boundaries.
    if count > 1 {
        while crate::desktop::theme::photo_band(width, height) {
            here.completed.fetch_add(1, Ordering::Release);
        }
    }
}
pub(super) fn report(out: &mut impl Write, count: usize) {
    for (i, q) in QUEUES[..count].iter().enumerate() {
        let _ = writeln!(
            out,
            "CPU {i} boot jobs={} stolen={} queued={}",
            q.completed.load(Ordering::Acquire),
            q.stolen.load(Ordering::Relaxed),
            q.ready.load(Ordering::Acquire).count_ones()
        );
    }
}
