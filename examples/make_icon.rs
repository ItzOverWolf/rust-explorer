//! Draws assets/icon.ico (the program's icon) and a sheet of all icons for checking by eye.
//! Run with: cargo run --example make_icon
use rust_explorer::icons::{APP, CODE, Mark, Svg, folder_svg};

fn main() {
    let s = Svg::default();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&z| png(&unmultiply(s.render(APP, z).unwrap()), z, z)).collect();
    let mut ico = vec![0u8, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len();
    for (z, p) in sizes.iter().zip(&pngs) {
        let b = if *z == 256 { 0 } else { *z as u8 };
        ico.extend([b, b, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend((at as u32).to_le_bytes());
        at += p.len();
    }
    pngs.iter().for_each(|p| ico.extend(p));
    std::fs::write("assets/icon.ico", ico).unwrap();
    std::fs::write("assets/icon.png", &pngs[8]).unwrap();

    if let Some(sheet) = std::env::args().nth(1) {
        let (w, h) = (1200u32, 700u32);
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([32, 32, 32, 255]));
        let mut put = |svg: &str, x: u32, y: u32, z: u32| {
            let d = s.render(svg, z).unwrap();
            let i = image::RgbaImage::from_raw(z, z, unmultiply(d)).unwrap();
            image::imageops::overlay(&mut img, &i, x as i64, y as i64);
        };
        put(APP, 20, 20, 160);
        put(APP, 200, 20, 48);
        put(APP, 200, 90, 24);
        put(APP, 200, 130, 16);
        let marks = [Mark::None, Mark::Download, Mark::Lines, Mark::Picture, Mark::Play, Mark::Screen, Mark::Code, Mark::Note, Mark::Game,
            Mark::Branch, Mark::Gear, Mark::Box, Mark::House, Mark::Camera, Mark::Person, Mark::Check, Mark::Bolt];
        let colors = [[255, 196, 66], [31, 162, 122], [124, 147, 172], [43, 127, 217], [229, 72, 77], [42, 166, 222]];
        for (i, m) in marks.iter().enumerate() {
            put(&folder_svg(colors[i % 6], *m), 280 + (i as u32 % 9) * 100, 20 + (i as u32 / 9) * 100, 84);
        }
        for (i, (_, l, c)) in CODE.iter().enumerate() {
            let i = i as u32;
            put(&rust_explorer::icons::code_svg(l, *c, 56), 20 + (i % 16) * 72, 230 + (i / 16) * 72, 56);
            put(&rust_explorer::icons::code_svg(l, *c, 20), 20 + (i % 40) * 28, 610 + (i / 40) * 28, 20);
        }
        img.save(sheet).unwrap();
    }
}

fn unmultiply(mut d: Vec<u8>) -> Vec<u8> {
    for p in d.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 {
            (0..3).for_each(|i| p[i] = (p[i] as u32 * 255 / a).min(255) as u8);
        }
    }
    d
}

fn png(d: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::write_buffer_with_format(&mut out, d, w, h, image::ColorType::Rgba8, image::ImageFormat::Png).unwrap();
    out.into_inner()
}
