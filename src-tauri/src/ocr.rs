use crate::error::Result;
use crate::screenshot::RawCapture;

/// Local OCR through the Windows.Media.Ocr WinRT API (no cloud round-trip).
/// Requires a Windows language pack with OCR support; the caller treats
/// failures as non-fatal so a screenshot still works without OCR.
#[cfg(windows)]
pub fn recognize(capture: &RawCapture) -> Result<String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    if capture.width == 0 || capture.height == 0 {
        return Err(crate::error::AppError::msg("Empty screenshot"));
    }
    // Windows OCR rejects bitmaps beyond 10k px on either side.
    if capture.width > 10_000 || capture.height > 10_000 {
        return Err(crate::error::AppError::msg(
            "Screenshot is too large for Windows OCR (max 10000px).",
        ));
    }

    // The OCR engine expects BGRA8.
    let mut bgra = capture.rgba.clone();
    for chunk in bgra.chunks_exact_mut(4) {
        chunk.swap(0, 2);
    }

    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let initialized = hr.is_ok();

        let outcome = (|| -> Result<String> {
            let buffer = CryptographicBuffer::CreateFromByteArray(&bgra)
                .map_err(|e| crate::error::AppError::msg(format!("OCR buffer: {e}")))?;

            let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
                &buffer,
                BitmapPixelFormat::Bgra8,
                capture.width as i32,
                capture.height as i32,
            )
            .map_err(|e| crate::error::AppError::msg(format!("OCR bitmap: {e}")))?;

            let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| {
                crate::error::AppError::msg(format!(
                    "Windows OCR is unavailable (install a language OCR pack): {e}"
                ))
            })?;

            let operation = engine
                .RecognizeAsync(&bitmap)
                .map_err(|e| crate::error::AppError::msg(format!("OCR start: {e}")))?;

            let result = operation
                .get()
                .map_err(|e| crate::error::AppError::msg(format!("OCR run: {e}")))?;

            let text = result
                .Text()
                .map_err(|e| crate::error::AppError::msg(format!("OCR text: {e}")))?
                .to_string();

            Ok(text.replace("\r\n", "\n").trim().to_string())
        })();

        if initialized {
            CoUninitialize();
        }
        outcome
    }
}

#[cfg(not(windows))]
pub fn recognize(_capture: &RawCapture) -> Result<String> {
    Err(crate::error::AppError::msg(
        "OCR is only available on Windows.",
    ))
}
