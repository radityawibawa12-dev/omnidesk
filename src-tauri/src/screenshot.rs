use std::io::Cursor;
use std::path::Path;

use base64::Engine as _;
use image::{DynamicImage, ImageFormat, RgbaImage};

use crate::error::{AppError, Result};

pub struct RawCapture {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[cfg(windows)]
pub fn capture_virtual_screen() -> Result<RawCapture> {
    use std::ffi::c_void;

    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        HGDIOBJ, SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

        if width <= 0 || height <= 0 {
            return Err(AppError::msg("Could not measure the virtual screen."));
        }
        if width > 20_000 || height > 20_000 {
            return Err(AppError::msg("Virtual screen is too large to capture."));
        }

        let screen_dc = GetDC(HWND::default());
        if screen_dc.is_invalid() {
            return Err(AppError::msg("GetDC failed."));
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_invalid() {
            ReleaseDC(HWND::default(), screen_dc);
            return Err(AppError::msg("CreateCompatibleDC failed."));
        }
        let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
        if bitmap.is_invalid() {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(HWND::default(), screen_dc);
            return Err(AppError::msg("CreateCompatibleBitmap failed."));
        }

        let previous = SelectObject(mem_dc, HGDIOBJ(bitmap.0));
        let copied = BitBlt(
            mem_dc, 0, 0, width, height, screen_dc, x, y, SRCCOPY,
        )
        .is_ok();

        let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };

        let lines = if copied {
            GetDIBits(
                mem_dc,
                bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr() as *mut c_void),
                &mut info,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        let _ = SelectObject(mem_dc, previous);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(HWND::default(), screen_dc);

        if !copied {
            return Err(AppError::msg("BitBlt failed while capturing the screen."));
        }
        if lines == 0 {
            return Err(AppError::msg("GetDIBits returned no pixel data."));
        }

        // BGRA -> RGBA
        for chunk in pixels.chunks_exact_mut(4) {
            chunk.swap(0, 2);
            chunk[3] = 255;
        }

        Ok(RawCapture {
            rgba: pixels,
            width: width as u32,
            height: height as u32,
        })
    }
}

#[cfg(not(windows))]
pub fn capture_virtual_screen() -> Result<RawCapture> {
    Err(AppError::msg("Screen capture is only available on Windows."))
}

pub fn encode_png(capture: &RawCapture) -> Result<Vec<u8>> {
    let image = RgbaImage::from_raw(capture.width, capture.height, capture.rgba.clone())
        .ok_or_else(|| AppError::msg("Invalid capture buffer"))?;
    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image).write_to(&mut cursor, ImageFormat::Png)?;
    Ok(cursor.into_inner())
}

pub fn save_png(path: &Path, capture: &RawCapture) -> Result<()> {
    let png = encode_png(capture)?;
    std::fs::write(path, png)?;
    Ok(())
}

pub fn preview_data_url(capture: &RawCapture, max_width: u32) -> Result<String> {
    let image = RgbaImage::from_raw(capture.width, capture.height, capture.rgba.clone())
        .ok_or_else(|| AppError::msg("Invalid capture buffer"))?;

    let (target_w, target_h) = if capture.width > max_width {
        let ratio = max_width as f32 / capture.width as f32;
        (
            max_width.max(1),
            ((capture.height as f32 * ratio) as u32).max(1),
        )
    } else {
        (capture.width, capture.height)
    };

    let small = if target_w == capture.width {
        image
    } else {
        image::imageops::resize(&image, target_w, target_h, image::imageops::FilterType::Triangle)
    };

    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(small).write_to(&mut cursor, ImageFormat::Png)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(cursor.into_inner());
    Ok(format!("data:image/png;base64,{encoded}"))
}

/// Read a previously captured PNG into arboard's image format.
pub fn png_to_arboard(path: &Path) -> Result<arboard::ImageData<'static>> {
    let image = image::open(path)?.to_rgba8();
    Ok(arboard::ImageData {
        width: image.width() as usize,
        height: image.height() as usize,
        bytes: std::borrow::Cow::Owned(image.into_raw()),
    })
}
