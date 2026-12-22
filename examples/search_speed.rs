//! Times searches over the saved index: `search_speed <data folder>`.
use rust_explorer::{index::{Engine, State}, win};
use std::time::{Duration, Instant};

fn main() {
    let dir = std::env::args().nth(1).expect("data folder").into();
    let t = Instant::now();
    let e = Engine::new(Some(dir), || {});
    e.sync_drives(&win::drives());
    while !matches!(e.status().1, State::Refreshing | State::Ready) {
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("{} items usable after {:?}", e.status().0, t.elapsed());
    while e.status().1 != State::Ready && t.elapsed() < Duration::from_secs(50) {
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("checked against the drives after {:?}", t.elapsed());
    for q in ["a", "report", "rust", "minecraft jar", "*.png", "ext:rs", "type:video", "zzqqxx", "visual studio", "config !json"] {
        let mut ms: Vec<f64> = (0..9).map(|_| e.search(q, None, false, 3000).took.as_secs_f64() * 1e3).collect();
        ms.sort_by(f64::total_cmp);
        println!("{q:>14}  {:>8} found   middle {:5.1} ms   slowest {:5.1} ms", e.search(q, None, false, 3000).total, ms[4], ms[8]);
    }
}
