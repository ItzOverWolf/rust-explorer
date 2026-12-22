//! Runs the real Windows file actions on dummy files in a temp folder.
use rust_explorer::shell::{self, Hwnd, bin, image, ops};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rx-ops-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    PathBuf::from(p.canonicalize().unwrap().to_str().unwrap().trim_start_matches(r"\\?\"))
}
fn s(p: PathBuf) -> String {
    p.to_str().unwrap().to_string()
}
fn go(op: ops::Op) -> ops::Outcome {
    let (tx, rx) = mpsc::channel();
    ops::run(op, Hwnd(0), move |_, r| tx.send(r).unwrap());
    rx.recv_timeout(Duration::from_secs(30)).expect("the action never finished")
}

#[test]
fn copy_move_rename_create() {
    let d = temp("basic");
    fs::create_dir_all(d.join("to")).unwrap();
    fs::write(d.join("a file.txt"), "hello").unwrap();
    assert_eq!(go(ops::Op::Copy { from: vec![s(d.join("a file.txt"))], to: s(d.join("to")) }), ops::Outcome::Done);
    assert_eq!(fs::read_to_string(d.join("to/a file.txt")).unwrap(), "hello");
    assert!(d.join("a file.txt").exists());

    // Copying into the same folder keeps both.
    assert_eq!(go(ops::Op::Copy { from: vec![s(d.join("a file.txt"))], to: s(d.clone()) }), ops::Outcome::Done);
    assert_eq!(fs::read_dir(&d).unwrap().count(), 3);

    assert_eq!(go(ops::Op::Rename { path: s(d.join("a file.txt")), name: "ünïcode کتاب.txt".into() }), ops::Outcome::Done);
    assert!(d.join("ünïcode کتاب.txt").exists() && !d.join("a file.txt").exists());

    fs::write(d.join("mover.txt"), "m").unwrap();
    assert_eq!(go(ops::Op::Move { from: vec![s(d.join("mover.txt"))], to: s(d.join("to")) }), ops::Outcome::Done);
    assert!(d.join("to/mover.txt").exists() && !d.join("mover.txt").exists());
    assert_eq!(go(ops::Op::Relocate(vec![(s(d.join("to/mover.txt")), s(d.join("back again.txt")))])), ops::Outcome::Done);
    assert!(d.join("back again.txt").exists());

    let n = ops::free_name(&s(d.clone()), "New folder", "");
    assert_eq!(go(ops::Op::NewFolder { dir: s(d.clone()), name: n }), ops::Outcome::Done);
    assert!(d.join("New folder").is_dir());
    assert_eq!(ops::free_name(&s(d.clone()), "New folder", ""), "New folder (2)");
    assert_eq!(go(ops::Op::NewFile { dir: s(d.clone()), name: "New text.txt".into() }), ops::Outcome::Done);
    assert_eq!(fs::read(d.join("New text.txt")).unwrap(), b"");
    assert!(matches!(go(ops::Op::Rename { path: s(d.join("not there")), name: "x".into() }), ops::Outcome::Failed(_)));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn delete_goes_to_the_bin_and_comes_back() {
    let d = temp("bin");
    let f = d.join(format!("rx-dummy-{}.txt", std::process::id()));
    fs::write(&f, "precious").unwrap();
    assert_eq!(go(ops::Op::Delete(vec![s(f.clone())])), ops::Outcome::Done);
    assert!(!f.exists());
    let (tx, rx) = mpsc::channel();
    shell::on_shell_thread("list", move || tx.send(bin::list()).unwrap());
    let stem = format!("rx-dummy-{}", std::process::id());
    let all = rx.recv_timeout(Duration::from_secs(30)).unwrap();
    let mine: Vec<_> = all.iter().filter(|b| b.name.starts_with(&stem)).collect();
    assert_eq!(mine.len(), 1, "it should be in the Recycle Bin");
    assert!(mine[0].from.eq_ignore_ascii_case(&s(d.clone())), "remembers where it came from: {}", mine[0].from);
    assert!(mine[0].deleted > 0);
    let (tx, rx) = mpsc::channel();
    bin::restore(move |b| b.name.starts_with(&stem), Hwnd(0), move |n| tx.send(n).unwrap());
    assert_eq!(rx.recv_timeout(Duration::from_secs(30)).unwrap(), 1);
    assert_eq!(fs::read_to_string(&f).unwrap(), "precious");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn pictures_from_windows() {
    let d = temp("img");
    let f = d.join("p.bmp");
    // A 2x2 red bitmap.
    let mut b = b"BM\x46\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x02\0\0\0\x02\0\0\0\x01\0\x18\0\0\0\0\0\x10\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    b.extend([0, 0, 255, 0, 0, 255, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0]);
    fs::write(&f, b).unwrap();
    let (tx, rx) = mpsc::channel();
    shell::on_shell_thread("img", move || {
        let icon = image::load("C:\\Windows\\notepad.exe", 48, image::Want::Icon).map(|p| (p.w, p.h));
        let drive = image::stock(windows::Win32::UI::Shell::SIID_DRIVEFIXED, 48).map(|p| (p.w, p.h, p.rgba.iter().any(|&x| x > 0)));
        let t = image::load(&s(f), 48, image::Want::Thumbnail).map(|p| p.rgba[..4].to_vec());
        tx.send((icon, drive, t)).unwrap();
    });
    let (icon, drive, thumb) = rx.recv_timeout(Duration::from_secs(30)).unwrap();
    assert_eq!(icon, Some((48, 48)));
    assert_eq!(drive, Some((48, 48, true)));
    let t = thumb.expect("thumbnail");
    assert!(t[0] > 200 && t[1] < 60 && t[2] < 60 && t[3] == 255, "should be solid red: {t:?}");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn names_are_checked() {
    for bad in ["", "  ", "a/b", "a:b", "what?", "CON", "com1.txt", "ends."] {
        assert!(ops::name_problem(bad).is_some(), "{bad:?} should be refused");
    }
    for good in ["a.txt", ".gitignore", "context", "کتاب", "a b (2).tar.gz", "com10"] {
        assert_eq!(ops::name_problem(good), None, "{good:?} should be fine");
    }
}
