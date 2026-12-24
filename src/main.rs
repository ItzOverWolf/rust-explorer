#![windows_subsystem = "windows"]

use eframe::egui;
use rust_explorer::{app::App, settings::{Settings, data_dir}, takeover, window};

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // `--folders on` and `--folders off` do the same as the switch in Customize. The uninstaller uses this.
    if let [a, b] = &args[..]
        && a == "--folders"
    {
        let ok = match b.as_str() {
            "on" => takeover::on().is_ok(),
            "off" => {
                takeover::off();
                true
            }
            _ => false,
        };
        std::process::exit(!ok as i32);
    }
    if let Some(p) = args.first()
        && takeover::only_file_explorer(p)
    {
        return takeover::file_explorer(p);
    }
    let alone = std::env::var_os("RUST_EXPLORER_DATA").is_some() && std::env::var_os("RUST_EXPLORER_JOIN").is_none();
    // Already open? Then show the folder there instead of starting a second copy.
    if !alone && window::hand_over(args.first().map_or("::home", |s| s.as_str())) {
        return;
    }
    // Windows starts us inside the folder that was opened. Staying there would keep it from being deleted or its drive removed.
    if let Some(d) = std::env::var_os("SystemRoot") {
        let _ = std::env::set_current_dir(d);
    }
    std::panic::set_hook(Box::new(|p| {
        let text = format!("{p}\n\n{}", std::backtrace::Backtrace::force_capture());
        let log = data_dir().join("crash.txt");
        let _ = std::fs::write(&log, &text);
        eprintln!("{text}");
        // Trouble on a background thread doesn't take the window down, so it isn't worth interrupting for.
        if std::thread::current().name() == Some("main") {
            window::fatal(&format!("Rust Explorer ran into a problem and has to close. Your files are fine.\n\n{p}\n\nDetails were saved to {}", log.display()));
        }
    }));
    let s = Settings::load();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rust Explorer")
            .with_inner_size(s.window)
            .with_min_inner_size([560.0, 380.0])
            .with_maximized(s.maximized)
            .with_decorations(false)
            .with_has_shadow(true)
            .with_transparent(true)
            .with_icon(icon),
        centered: true,
        clipboard_shortcuts: false,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("Rust Explorer", options, Box::new(move |cc| Ok(Box::new(App::new(cc, args))))) {
        window::fatal(&format!("Rust Explorer couldn't start.\n\n{e}"));
    }
}
