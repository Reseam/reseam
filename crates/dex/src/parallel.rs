// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What `map` gives for each index below `len`, in index order, computed
/// across the thread pool with the calling thread taking part. A caller
/// outside the pool would otherwise sleep until the pool's idle workers wake,
/// which on a phone's slower cores takes longer than much of the work.
pub fn map_in_order<T: Send>(len: usize, map: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let mapped: Vec<Mutex<Option<T>>> = (0..len).map(|_| Mutex::new(None)).collect();
    let work = || {
        std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed))
            .take_while(|&index| index < len)
            .for_each(|index| {
                let value = map(index);
                *mapped[index]
                    .lock()
                    .expect("no mapping panics while it holds its slot") = Some(value);
            });
    };
    rayon::in_place_scope(|scope| {
        for _ in 1..rayon::current_num_threads().min(len) {
            scope.spawn(|_| work());
        }
        work();
    });
    mapped
        .into_iter()
        .map(|slot| {
            slot.into_inner()
                .expect("no mapping panics while it holds its slot")
                .expect("every index was mapped")
        })
        .collect()
}
