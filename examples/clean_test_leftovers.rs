//! Takes leftover test files (rx-dummy*) back out of the Recycle Bin and removes them.
use rust_explorer::shell::{self, Hwnd, bin};
use std::sync::mpsc;
fn main() {
    let (tx, rx) = mpsc::channel();
    shell::on_shell_thread("l", move || tx.send(bin::list()).unwrap());
    let mine: Vec<_> = rx.recv().unwrap().into_iter().filter(|b| b.name.starts_with("rx-dummy")).collect();
    let (tx, rx) = mpsc::channel();
    bin::restore(|b| b.name.starts_with("rx-dummy"), Hwnd(0), move |n| tx.send(n).unwrap());
    println!("restored {}", rx.recv().unwrap());
    for m in mine {
        let p = format!("{}\\{}", m.from, m.name);
        println!("removed {}: {}", m.name, std::fs::remove_file(p).is_ok());
    }
}
