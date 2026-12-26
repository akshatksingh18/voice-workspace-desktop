//! The two things a question needs from Windows: the pixels inside the box,
//! and a window that lets clicks through everywhere but on the card.

use super::Area;

/// A 24-bit BMP file from rows of blue, green and red, the bottom row first,
/// each padded to four bytes. The picture model takes it as it is.
#[cfg_attr(not(windows), allow(dead_code))]
fn bmp(width: i32, height: i32, pixels: &[u8]) -> Vec<u8> {
    const HEADERS: u32 = 54;
    let mut file = Vec::with_capacity(HEADERS as usize + pixels.len());
    file.extend_from_slice(b"BM");
    file.extend_from_slice(&(HEADERS + pixels.len() as u32).to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&HEADERS.to_le_bytes());
    file.extend_from_slice(&40u32.to_le_bytes());
    file.extend_from_slice(&width.to_le_bytes());
    file.extend_from_slice(&height.to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes());
    file.extend_from_slice(&24u16.to_le_bytes());
    // No compression; the size, resolution and colours are not needed.
    file.extend_from_slice(&[0; 24]);
    file.extend_from_slice(pixels);
    file
}

#[cfg(windows)]
pub use native::{capture, let_clicks_through};

#[cfg(windows)]
mod native {
    use super::{bmp, Area};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CombineRgn, CreateCompatibleBitmap, CreateCompatibleDC, CreateRoundRectRgn,
        DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, SetWindowRgn,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HRGN, RGN_DIFF, RGN_OR,
        SRCCOPY,
    };

    /// What the screen shows inside `area` (physical pixels), as a BMP file in
    /// memory. Windows leaves protected windows out, this app's own included.
    pub fn capture(area: Area) -> Result<Vec<u8>, String> {
        let Area {
            x,
            y,
            width,
            height,
        } = area;
        if width <= 0 || height <= 0 {
            return Err("an empty box".into());
        }
        // Rows are padded to four bytes.
        let row = (width as usize * 3).div_ceil(4) * 4;
        let mut pixels = vec![0u8; row * height as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: height,
                biPlanes: 1,
                biBitCount: 24,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let copied = unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let before = SelectObject(memory, bitmap.into());
            let drawn = BitBlt(
                memory,
                0,
                0,
                width,
                height,
                Some(screen),
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            );
            // Reading a bitmap back needs it out of its device context.
            SelectObject(memory, before);
            let rows = GetDIBits(
                memory,
                bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            drawn.is_ok() && rows == height
        };
        if copied {
            Ok(bmp(width, height, &pixels))
        } else {
            Err("Windows gave no picture of the screen".into())
        }
    }

    /// Cuts `window` down to a frame around the box, if any, and the card, both within
    /// the window: what is cut away is neither drawn nor clickable. `None`
    /// gives the whole window back.
    pub fn let_clicks_through(window: HWND, parts: Option<(Option<Area>, Area, f64)>) {
        let round = |area: Area, grow: i32, corner: i32| unsafe {
            CreateRoundRectRgn(
                area.x - grow,
                area.y - grow,
                // The right and bottom edges are left out.
                area.x + area.width + grow + 1,
                area.y + area.height + grow + 1,
                corner,
                corner,
            )
        };
        unsafe {
            let region = parts.map(|(frame, card, scale)| {
                let px = |points: f64| (points * scale).round() as i32;
                let card = round(card, 0, px(32.0));
                let Some(frame) = frame else { return card };
                let shape = round(frame, px(3.0), px(20.0));
                let inside = round(frame, -px(2.0), px(12.0));
                CombineRgn(Some(shape), Some(shape), Some(inside), RGN_DIFF);
                CombineRgn(Some(shape), Some(shape), Some(card), RGN_OR);
                let delete = |region: HRGN| {
                    let _ = DeleteObject(region.into());
                };
                delete(inside);
                delete(card);
                shape
            });
            // Windows owns the region from here on.
            SetWindowRgn(window, region, true);
        }
    }
}

#[cfg(not(windows))]
pub fn capture(_area: Area) -> Result<Vec<u8>, String> {
    Err("Windows only".into())
}

#[cfg(test)]
mod tests {
    use super::bmp;

    #[test]
    fn a_picture_is_a_bmp_file_with_its_size() {
        // 3 x 2 pixels: nine bytes a row, padded to twelve.
        let file = bmp(3, 2, &[7; 24]);
        assert!(file.starts_with(b"BM"));
        let number =
            |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("four bytes"));
        assert_eq!(number(2) as usize, file.len());
        assert_eq!((number(10), number(14)), (54, 40));
        assert_eq!((number(18), number(22)), (3, 2));
        assert_eq!(file[28], 24);
        assert_eq!(&file[54..], &[7; 24]);
    }

    #[cfg(windows)]
    #[test]
    fn an_empty_box_gives_no_picture() {
        let area = super::Area {
            x: 0,
            y: 0,
            width: 0,
            height: 10,
        };
        assert!(super::capture(area).is_err());
    }
}
