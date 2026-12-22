//! For testing only (feature `drive`): plays clicks and keys from a text file inside the app,
//! so tests never touch the real mouse or keyboard.
use egui::*;
use std::sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}};
use std::time::{Duration, Instant};

pub struct Driver {
    file: std::path::PathBuf,
    seen: usize,
    queue: std::collections::VecDeque<String>,
    wait: Option<Instant>,
    at: Pos2,
    mods: Modifiers,
    shot: Arc<AtomicBool>,
    pub report: Option<String>,
    pub acts: Vec<String>,
}

#[derive(Debug)]
struct Dropped(std::path::PathBuf);
impl DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

impl Driver {
    pub fn new() -> Option<Driver> {
        let file = std::env::var_os("RUST_EXPLORER_DRIVE")?.into();
        Some(Driver { file, seen: 0, queue: Default::default(), wait: None, at: Pos2::ZERO, mods: Modifiers::NONE, shot: Default::default(), report: None, acts: vec![] })
    }

    /// One step per frame, like a very quick person.
    pub fn feed(&mut self, ctx: &Context, raw: &mut RawInput) {
        ctx.request_repaint_after(Duration::from_millis(15));
        // Behave as if the window were in front, whatever the person is really doing.
        raw.focused = true;
        raw.events.retain(|e| !matches!(e, Event::WindowFocused(false) | Event::PointerMoved(_) | Event::PointerGone | Event::MouseMoved(_) | Event::ModifiersChanged(_)));
        for v in raw.viewports.values_mut() {
            v.focused = Some(true);
        }
        raw.events.push(Event::ModifiersChanged(self.mods));
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        if text.ends_with('\n') && lines.len() > self.seen {
            self.queue.extend(lines[self.seen..].iter().map(|s| s.to_string()));
            self.seen = lines.len();
        }
        if self.shot.load(SeqCst) || self.wait.is_some_and(|w| Instant::now() < w) {
            return;
        }
        let Some(l) = self.queue.pop_front() else { return };
        let mut w = l.split(' ');
        let cmd = w.next().unwrap_or("");
        let rest = l[cmd.len()..].trim_start();
        let num: Vec<f32> = rest.split(' ').filter_map(|x| x.parse().ok()).collect();
        let button = if rest.contains("right") { PointerButton::Secondary } else if rest.contains("middle") { PointerButton::Middle } else { PointerButton::Primary };
        let press = |at, pressed, mods| Event::PointerButton { pos: at, button, pressed, modifiers: mods };
        match cmd {
            "move" => {
                self.at = pos2(num[0], num[1]);
                raw.events.push(Event::PointerMoved(self.at));
            }
            "click" | "double" => {
                self.at = pos2(num[0], num[1]);
                raw.events.push(Event::PointerMoved(self.at));
                let again = format!("release {}", if rest.contains("right") { "right" } else if rest.contains("middle") { "middle" } else { "" });
                if cmd == "double" {
                    self.queue.push_front(again.clone());
                    self.queue.push_front("press".into());
                }
                self.queue.push_front(again.clone());
                self.queue.push_front(again.replace("release", "press"));
            }
            "press" => raw.events.push(press(self.at, true, self.mods)),
            "release" => raw.events.push(press(self.at, false, self.mods)),
            "mods" => {
                self.mods = Modifiers { ctrl: rest.contains("ctrl"), command: rest.contains("ctrl"), shift: rest.contains("shift"), alt: rest.contains("alt"), mac_cmd: false };
                raw.events.push(Event::ModifiersChanged(self.mods));
            }
            "key" => {
                let mut m = Modifiers::NONE;
                let mut k = rest;
                for (p, v) in [("ctrl+", Modifiers::CTRL | Modifiers::COMMAND), ("shift+", Modifiers::SHIFT), ("alt+", Modifiers::ALT)] {
                    if let Some(r) = k.strip_prefix(p) {
                        k = r;
                        m |= v;
                    }
                }
                raw.events.push(Event::ModifiersChanged(m));
                if let Some(key) = Key::from_name(k) {
                    for pressed in [true, false] {
                        raw.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: m });
                    }
                }
            }
            "type" => raw.events.push(Event::Text(rest.into())),
            "wheel" => raw.events.push(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, num[0]), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: self.mods }),
            "wait" => self.wait = Some(Instant::now() + Duration::from_millis(num[0] as u64)),
            "size" => ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(num[0], num[1]))),
            "shot" => {
                let (busy, p) = (self.shot.clone(), rest.to_string());
                busy.store(true, SeqCst);
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |image| {
                    let b: Vec<u8> = image.pixels().iter().flat_map(|c| {
                        // Shown over a plain grey, the way it would look over a grey desktop.
                        let k = 1.0 - c.a() as f32 / 255.0;
                        [c.r(), c.g(), c.b()].map(|v| (v as f32 + 70.0 * k).min(255.0) as u8)
                    }).collect();
                    let _ = image::RgbImage::from_raw(image.width() as u32, image.height() as u32, b).map(|i| i.save(&p));
                    busy.store(false, SeqCst);
                })));
            }
            "report" => self.report = Some(rest.into()),
            "act" => self.acts.push(rest.into()),
            "drop" => raw.dropped_files.push(std::sync::Arc::new(Dropped(rest.into()))),
            "quit" => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => {}
        }
    }
}
