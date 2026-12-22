//! Thumbnails and program icons, supplied by Windows (so videos, PDFs and models work too).
use super::item;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;
use windows::core::Interface;

pub struct Pixels {
    pub w: usize,
    pub h: usize,
    /// Red, green, blue, alpha; colour already multiplied by alpha.
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Want {
    Thumbnail,
    Icon,
}

/// Slow (reads the file). Call from a shell thread.
pub fn load(path: &str, px: u32, want: Want) -> Option<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = item(path).ok()?.cast().ok()?;
        let flags = match want {
            Want::Thumbnail => SIIGBF_THUMBNAILONLY,
            Want::Icon => SIIGBF_ICONONLY,
        };
        let bmp = f.GetImage(SIZE { cx: px as i32, cy: px as i32 }, flags).ok()?;
        let r = read_bitmap(bmp);
        let _ = DeleteObject(bmp.into());
        r
    }
}

unsafe fn read_bitmap(bmp: HBITMAP) -> Option<Pixels> {
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _)) == 0 {
            return None;
        }
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        if w <= 0 || h <= 0 || w > 4096 || h > 4096 {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let got = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if got == 0 {
            return None;
        }
        // Some sources leave alpha empty, meaning "fully solid".
        let solid = b.bmBitsPixel < 32 || px.chunks_exact(4).all(|p| p[3] == 0);
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2);
            if solid {
                p[3] = 255;
            } else {
                for i in 0..3 {
                    p[i] = p[i].min(p[3]);
                }
            }
        }
        Some(Pixels { w: w as usize, h: h as usize, rgba: px })
    }
}

/// Built-in Windows pictures such as drives and the Recycle Bin.
pub fn stock(id: SHSTOCKICONID, px: u32) -> Option<Pixels> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let mut i = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..Default::default() };
        SHGetStockIconInfo(id, SHGSI_ICONLOCATION, &mut i).ok()?;
        let mut icon = HICON::default();
        PrivateExtractIconsW(&i.szPath, i.iIcon, px as i32, px as i32, Some(std::slice::from_mut(&mut icon)), None, 0);
        if icon.is_invalid() {
            return None;
        }
        let mut ii = ICONINFO::default();
        let r = GetIconInfo(icon, &mut ii).ok().and_then(|_| read_bitmap(ii.hbmColor));
        let _ = DeleteObject(ii.hbmColor.into());
        let _ = DeleteObject(ii.hbmMask.into());
        let _ = DestroyIcon(icon);
        // Icon colours are not pre-multiplied yet.
        r.map(|mut p| {
            for c in p.rgba.chunks_exact_mut(4) {
                for k in 0..3 {
                    c[k] = (c[k] as u16 * c[3] as u16 / 255) as u8;
                }
            }
            p
        })
    }
}
