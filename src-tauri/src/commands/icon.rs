use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{
    collections::HashMap,
    mem::size_of,
    sync::{LazyLock, Mutex},
    time::UNIX_EPOCH,
};
use windows::{
    core::PCWSTR,
    Win32::{
        Graphics::Gdi::{
            CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, DIB_RGB_COLORS,
        },
        UI::{
            Shell::ExtractIconExW,
            WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO},
        },
    },
};

static ICONS: LazyLock<Mutex<HashMap<(String, Option<u64>), Option<String>>>> =
    LazyLock::new(Default::default);

#[tauri::command(async)]
pub fn get_process_icon(exe_path: String) -> Option<String> {
    let mtime = std::fs::metadata(&exe_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    let key = (exe_path, mtime);
    if let Some(cached) = ICONS.lock().unwrap().get(&key) {
        return cached.clone();
    }
    let icon = unsafe { extract_icon(&key.0) };
    ICONS.lock().unwrap().insert(key, icon.clone());
    icon
}

unsafe fn extract_icon(path: &str) -> Option<String> {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut icon = HICON::default();
    if ExtractIconExW(PCWSTR(wide.as_ptr()), 0, Some(&mut icon), None, 1) == 0 || icon.is_invalid()
    {
        return None;
    }
    let mut info = ICONINFO::default();
    if GetIconInfo(icon, &mut info).is_err() {
        DestroyIcon(icon).ok();
        return None;
    }
    let mut bmp = BITMAP::default();
    let (width, height) = if GetObjectW(
        info.hbmColor.into(),
        size_of::<BITMAP>() as i32,
        Some((&mut bmp as *mut BITMAP).cast()),
    ) != 0
        && bmp.bmWidth > 0
        && bmp.bmHeight > 0
    {
        (bmp.bmWidth, bmp.bmHeight)
    } else {
        (32, 32)
    };
    let mut px = vec![0u8; width as usize * height as usize * 4];
    let hdc = CreateCompatibleDC(None);
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let lines = GetDIBits(
        hdc,
        info.hbmColor,
        0,
        height as u32,
        Some(px.as_mut_ptr().cast()),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    if lines != 0 && px.chunks_exact(4).all(|c| c[3] == 0) {
        let mut mask = vec![0u8; px.len()];
        let mask_lines = GetDIBits(
            hdc,
            info.hbmMask,
            0,
            height as u32,
            Some(mask.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if mask_lines == height {
            for (dst, src) in px.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                dst[3] = if src[0] != 0 { 0 } else { 255 };
            }
        }
    }
    let _ = (
        DeleteDC(hdc),
        DeleteObject(info.hbmColor.into()),
        DeleteObject(info.hbmMask.into()),
    );
    DestroyIcon(icon).ok();
    if lines == 0 {
        return None;
    }
    px.chunks_exact_mut(4).for_each(|c| c.swap(0, 2));
    let mut png = Vec::new();
    image::RgbaImage::from_raw(width as u32, height as u32, px)?
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
}
