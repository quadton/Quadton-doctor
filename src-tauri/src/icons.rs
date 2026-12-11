//! App icons and publisher names, read from the exe file itself.
//!
//! A protected process can refuse both reads. That is normal: the caller gets
//! `None` and the UI shows a neutral placeholder, never an error row.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use serde::Serialize;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, DrawIconEx, DI_NORMAL, HICON};

/// Icons are tiny: 32 x 32 is what the list and the details panel show.
const ICON_SIZE: i32 = 32;
/// The version block of a normal exe is far below this.
const MAX_VERSION_BYTES: u32 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AppDetails {
    /// Company name from the exe version information.
    pub publisher: Option<String>,
    /// A `data:image/png;base64,...` URL for the app icon.
    pub icon: Option<String>,
}

/// Read both values for one exe path. Never fails.
pub fn details(path: &str) -> AppDetails {
    let file = Path::new(path);
    if path.trim().is_empty() || !file.is_file() {
        return AppDetails::default();
    }
    AppDetails {
        publisher: publisher(path),
        icon: icon_data_url(path),
    }
}

/// The icon of the exe, as a PNG data URL the webview can show directly.
pub fn icon_data_url(path: &str) -> Option<String> {
    let png = exe_icon_png(path)?;
    Some(format!(
        "data:image/png;base64,{}",
        quadton_core::format::base64_encode(&png)
    ))
}

/// The `CompanyName` from the exe's version block.
pub fn publisher(path: &str) -> Option<String> {
    let file = wide(path);
    // SAFETY: the path is a null-terminated buffer that outlives every call.
    // Windows only writes the size here; the version buffer is then allocated
    // with exactly that size and only read through VerQueryValueW.
    unsafe {
        let size = GetFileVersionInfoSizeW(file.as_ptr(), std::ptr::null_mut());
        if size == 0 || size > MAX_VERSION_BYTES {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        if GetFileVersionInfoW(file.as_ptr(), 0, size, block.as_mut_ptr() as *mut c_void) == 0 {
            return None;
        }

        // The language and code page of the first translation decide the key.
        let mut pointer: *mut c_void = std::ptr::null_mut();
        let mut length: u32 = 0;
        let translation = wide(r"\VarFileInfo\Translation");
        if VerQueryValueW(
            block.as_ptr() as *const c_void,
            translation.as_ptr(),
            &mut pointer,
            &mut length,
        ) == 0
            || pointer.is_null()
            || length < 4
        {
            return None;
        }
        let parts = std::slice::from_raw_parts(pointer as *const u16, 2);
        let key = wide(&format!(
            r"\StringFileInfo\{:04x}{:04x}\CompanyName",
            parts[0], parts[1]
        ));

        let mut text_pointer: *mut c_void = std::ptr::null_mut();
        let mut text_length: u32 = 0;
        if VerQueryValueW(
            block.as_ptr() as *const c_void,
            key.as_ptr(),
            &mut text_pointer,
            &mut text_length,
        ) == 0
            || text_pointer.is_null()
            || text_length == 0
        {
            return None;
        }
        // VerQueryValueW reports string lengths in UTF-16 characters.
        let units = std::slice::from_raw_parts(text_pointer as *const u16, text_length as usize);
        let text = String::from_utf16_lossy(units)
            .trim_end_matches('\0')
            .trim()
            .to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
}

/// Ask the shell for the file's icon and turn it into PNG bytes.
fn exe_icon_png(path: &str) -> Option<Vec<u8>> {
    let file = wide(path);
    let mut info: SHFILEINFOW = SHFILEINFOW {
        hIcon: std::ptr::null_mut(),
        iIcon: 0,
        dwAttributes: 0,
        szDisplayName: [0; 260],
        szTypeName: [0; 80],
    };
    // SAFETY: `file` is a null-terminated path, `info` is a live struct of the
    // size Windows is told about, and the returned HICON is destroyed below.
    let ok = unsafe {
        SHGetFileInfoW(
            file.as_ptr(),
            0,
            &mut info,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if ok == 0 || info.hIcon.is_null() {
        return None;
    }
    let png = render_icon(info.hIcon);
    // SAFETY: `info.hIcon` was created by SHGetFileInfoW and is not used again.
    unsafe {
        DestroyIcon(info.hIcon);
    }
    png
}

/// Draw the icon into a 32-bit top-down bitmap and read the pixels back.
fn render_icon(icon: HICON) -> Option<Vec<u8>> {
    // SAFETY: every handle created here is checked for null, used only inside
    // this function, and released before it returns. The pixel buffer belongs
    // to the DIB section and is read only while that section is alive.
    unsafe {
        let screen: HDC = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(screen);
        if dc.is_null() {
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ICON_SIZE,
            // A negative height means the rows come top-down, like the webview.
            biHeight: -ICON_SIZE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap: HBITMAP = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if bitmap.is_null() || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }

        let previous = SelectObject(dc, bitmap);
        let drawn = DrawIconEx(
            dc,
            0,
            0,
            icon,
            ICON_SIZE,
            ICON_SIZE,
            0,
            std::ptr::null_mut(),
            DI_NORMAL,
        );
        SelectObject(dc, previous);

        let mut png = None;
        if drawn != 0 {
            let count = (ICON_SIZE * ICON_SIZE) as usize;
            let raw = std::slice::from_raw_parts(bits as *const u8, count * 4);
            let mut rgba = Vec::with_capacity(count * 4);
            for pixel in raw.chunks_exact(4) {
                // The DIB is BGRA; the webview wants RGBA.
                rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
            }
            // Old icons have no alpha channel; treat them as fully opaque.
            if rgba.chunks_exact(4).all(|pixel| pixel[3] == 0) {
                for pixel in rgba.chunks_exact_mut(4) {
                    pixel[3] = 255;
                }
            }
            png = encode_png(&rgba);
        }

        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        png
    }
}

fn encode_png(rgba: &[u8]) -> Option<Vec<u8>> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(
            rgba,
            ICON_SIZE as u32,
            ICON_SIZE as u32,
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(out)
}

fn wide(text: &str) -> Vec<u16> {
    std::ffi::OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
