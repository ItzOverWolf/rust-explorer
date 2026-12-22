//! Creates, renames, moves and deletes real files in a temp folder and checks that the index keeps up.
use rust_explorer::index::{Engine, State};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Temp {
        let p = std::env::temp_dir().join(format!("rx-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        // The temp folder can be a short name like SOMEON~1; the index reports long ones.
        Temp(PathBuf::from(p.canonicalize().unwrap().to_str().unwrap().trim_start_matches(r"\\?\")))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait(what: &str, mut ok: impl FnMut() -> bool) {
    let t = Instant::now();
    while !ok() {
        assert!(t.elapsed() < Duration::from_secs(10), "gave up waiting for: {what}");
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn names(e: &Arc<Engine>, q: &str) -> Vec<String> {
    let mut v: Vec<_> = e.search(q, None, true, 100_000).hits.into_iter().map(|h| h.path).collect();
    v.sort();
    v
}

#[test]
fn keeps_up_with_changes() {
    let t = Temp::new("live");
    let p = &t.0;
    fs::create_dir_all(p.join("alpha/deep")).unwrap();
    fs::write(p.join("alpha/deep/findme.txt"), "x").unwrap();
    let e = Engine::new(None, || {});
    let d = e.add_root(p.to_str().unwrap(), 0);
    wait("first read", || d.state() == State::Ready);
    assert_eq!(names(&e, "findme"), [p.join("alpha").join("deep").join("findme.txt").to_str().unwrap()]);

    fs::write(p.join("new file.png"), "x").unwrap();
    wait("new file", || names(&e, "new file").len() == 1);
    fs::rename(p.join("new file.png"), p.join("renamed.png")).unwrap();
    wait("rename", || names(&e, "new file").is_empty() && names(&e, "renamed").len() == 1);
    fs::rename(p.join("alpha"), p.join("beta")).unwrap();
    wait("folder rename", || names(&e, "findme").first().is_some_and(|x| x.contains("beta")));
    fs::create_dir_all(p.join("a/b/c/d/e")).unwrap();
    fs::write(p.join("a/b/c/d/e/bottom.rs"), "x").unwrap();
    wait("nested new folders", || names(&e, "bottom.rs").len() == 1);
    fs::remove_dir_all(p.join("a")).unwrap();
    wait("folder delete", || names(&e, "bottom.rs").is_empty());
    fs::remove_file(p.join("beta/deep/findme.txt")).unwrap();
    wait("file delete", || names(&e, "findme").is_empty());
}

#[test]
fn survives_a_storm() {
    let t = Temp::new("storm");
    let p = t.0.clone();
    let e = Engine::new(None, || {});
    let d = e.add_root(p.to_str().unwrap(), 0);
    wait("first read", || d.state() == State::Ready);
    // Eight threads creating, renaming and deleting at once: more than Windows reports reliably.
    std::thread::scope(|s| {
        for k in 0..8 {
            let p = p.clone();
            s.spawn(move || {
                for i in 0..600 {
                    let dir = p.join(format!("t{k}/{}", i % 20));
                    fs::create_dir_all(&dir).unwrap();
                    let f = dir.join(format!("storm-{k}-{i}.tmp"));
                    fs::write(&f, "x").unwrap();
                    match i % 3 {
                        0 => fs::remove_file(&f).unwrap(),
                        1 => fs::rename(&f, dir.join(format!("kept-{k}-{i}.txt"))).unwrap(),
                        _ => {}
                    }
                }
            });
        }
    });
    wait("everything to settle", || names(&e, "storm-").len() == 1600 && names(&e, "kept-").len() == 1600);
}

#[test]
fn remembers_between_runs() {
    let t = Temp::new("saved");
    let store = Temp::new("saved-store");
    let p = &t.0;
    fs::write(p.join("old.txt"), "x").unwrap();
    fs::write(p.join("stays.txt"), "x").unwrap();
    {
        let e = Engine::new(Some(store.0.clone()), || {});
        let d = e.add_root(p.to_str().unwrap(), 7);
        wait("first read", || d.state() == State::Ready);
        e.save_all();
        d.stop_for_test();
    }
    // Changes while the app is closed must be noticed on the next start.
    fs::remove_file(p.join("old.txt")).unwrap();
    fs::write(p.join("while away.txt"), "x").unwrap();
    let e = Engine::new(Some(store.0.clone()), || {});
    let d = e.add_root(p.to_str().unwrap(), 7);
    wait("saved copy", || !names(&e, "stays").is_empty());
    wait("refresh", || d.state() == State::Ready);
    assert!(names(&e, "old.txt").is_empty());
    assert_eq!(names(&e, "away").len(), 1);
}

#[test]
fn search_inside_a_folder() {
    let t = Temp::new("scope");
    let p = &t.0;
    fs::create_dir_all(p.join("one")).unwrap();
    fs::create_dir_all(p.join("one more")).unwrap();
    fs::write(p.join("one/same.txt"), "x").unwrap();
    fs::write(p.join("one more/same.txt"), "x").unwrap();
    let e = Engine::new(None, || {});
    let d = e.add_root(p.to_str().unwrap(), 0);
    wait("first read", || d.state() == State::Ready);
    let r = e.search("same", Some(p.join("one").to_str().unwrap()), false, 100);
    assert_eq!(r.total, 1);
    assert!(r.hits[0].path.ends_with(r"one\same.txt"));
}
