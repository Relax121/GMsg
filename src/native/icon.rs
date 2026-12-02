use std::{
    ffi::OsString,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::{Component, Path, Prefix},
    ptr,
    sync::Arc,
};
use windows::{
    core::{Interface, Result, HRESULT, PCWSTR},
    ApplicationModel::AppDisplayInfo,
    Foundation::Size,
    Win32::{
        Foundation::{ERROR_SUCCESS, SIZE},
        Graphics::{Gdi::DeleteObject, Imaging::*},
        System::{
            Com::{CoCreateInstance, IStream, CLSCTX_INPROC_SERVER},
            Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
            WinRT::*,
        },
        UI::{
            Shell::*,
            WindowsAndMessaging::{DestroyIcon, HICON},
        },
    },
};

use super::wide;

const SIDE: u32 = 32;

pub struct AppIcon {
    pub width: u32,
    pub height: u32,
    pub pixels: Box<[u8]>,
}

pub enum Icon {
    Pending(Option<AppDisplayInfo>),
    Loading,
    Ready(Option<Arc<AppIcon>>),
}

impl Icon {
    pub fn pixels(&self) -> Option<&AppIcon> {
        match self {
            Self::Ready(icon) => icon.as_deref(),
            _ => None,
        }
    }
}

pub fn load(app_id: &str, info: Option<AppDisplayInfo>) -> Option<AppIcon> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED).ok()?;
        let icon = imaging_factory().ok().and_then(|factory| {
            info.as_ref()
                .and_then(|info| from_app_info(&factory, info).ok())
                .or_else(|| from_shell(&factory, app_id).ok())
                .or_else(|| from_registered_sender(&factory, app_id))
        });
        drop(info);
        RoUninitialize();
        icon
    }
}

fn from_registered_sender(factory: &IWICImagingFactory, app_id: &str) -> Option<AppIcon> {
    if !app_id.eq_ignore_ascii_case("Adobe.Acrobat.Notification.Manager") {
        return None;
    }
    // Acrobat's notification helper uses a different ID from its Start menu shortcut.
    from_shell(factory, "AcrobatReader").ok().or_else(|| {
        ["Acrobat.exe", "AcroRd32.exe"]
            .into_iter()
            .find_map(|exe| from_registered_executable(factory, exe))
    })
}

fn from_registered_executable(factory: &IWICImagingFactory, executable: &str) -> Option<AppIcon> {
    let key = wide(&format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{executable}"
    ));
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let mut path = [0u16; 512];
        let mut size = (path.len() * size_of::<u16>()) as u32;
        let status = unsafe {
            RegGetValueW(
                hive,
                PCWSTR(key.as_ptr()),
                None,
                RRF_RT_REG_SZ,
                None,
                Some(path.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            continue;
        }
        let Some(end) = path.iter().position(|&unit| unit == 0) else {
            continue;
        };
        let value = OsString::from_wide(&path[..end]);
        let value = Path::new(&value);
        if !value.is_absolute()
            || !matches!(
                value.components().next(),
                Some(Component::Prefix(prefix))
                    if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
            )
            || !value
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case(executable))
            || !value.is_file()
        {
            continue;
        }
        let icon = unsafe {
            let mut icon = HICON::default();
            ExtractIconExW(PCWSTR(path.as_ptr()), 0, None, Some(&mut icon), 1);
            if icon.is_invalid() {
                continue;
            }
            let result = factory
                .CreateBitmapFromHICON(icon)
                .and_then(|bitmap| copy_pixels(factory, bitmap.cast()?));
            let _ = DestroyIcon(icon);
            result
        };
        if let Ok(icon) = icon {
            return Some(icon);
        }
    }
    None
}

unsafe fn imaging_factory() -> Result<IWICImagingFactory> {
    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
}

fn from_app_info(factory: &IWICImagingFactory, info: &AppDisplayInfo) -> Result<AppIcon> {
    let reference = info.GetLogo(Size {
        Width: SIDE as f32,
        Height: SIDE as f32,
    })?;
    let source = reference.OpenReadAsync()?.get()?;
    let stream: IStream = unsafe { CreateStreamOverRandomAccessStream(&source)? };
    decode(factory, &stream)
}

fn decode(factory: &IWICImagingFactory, stream: &IStream) -> Result<AppIcon> {
    unsafe {
        let decoder =
            factory.CreateDecoderFromStream(stream, ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let source = decoder.GetFrame(0)?.cast()?;
        copy_pixels(factory, source)
    }
}

fn from_shell(factory: &IWICImagingFactory, app_id: &str) -> Result<AppIcon> {
    if app_id.is_empty() {
        return Err(HRESULT(0x80070490_u32 as i32).into());
    }
    let location = wide(&format!("shell:AppsFolder\\{app_id}"));
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(location.as_ptr()), None)?;
        let source = item.cast::<IShellItemImageFactory>()?;
        let bitmap = source.GetImage(
            SIZE {
                cx: SIDE as i32,
                cy: SIDE as i32,
            },
            SIIGBF_ICONONLY,
        )?;
        let result = factory
            .CreateBitmapFromHBITMAP(bitmap, None, WICBitmapUsePremultipliedAlpha)
            .and_then(|image| copy_pixels(factory, image.cast()?));
        let _ = DeleteObject(bitmap);
        result
    }
}

unsafe fn copy_pixels(factory: &IWICImagingFactory, source: IWICBitmapSource) -> Result<AppIcon> {
    let (mut width, mut height) = (0, 0);
    source.GetSize(&mut width, &mut height)?;
    if width.min(height) == 0 || width.max(height) > 1024 {
        return Err(HRESULT(0x8007000D_u32 as i32).into());
    }
    let converter = factory.CreateFormatConverter()?;
    converter.Initialize(
        &source,
        &GUID_WICPixelFormat32bppPBGRA,
        WICBitmapDitherTypeNone,
        None,
        0.0,
        WICBitmapPaletteTypeCustom,
    )?;
    let longest = width.max(height);
    let source = if longest > SIDE {
        width = (width * SIDE / longest).max(1);
        height = (height * SIDE / longest).max(1);
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&converter, width, height, WICBitmapInterpolationModeFant)?;
        scaler.cast::<IWICBitmapSource>()?
    } else {
        converter.cast::<IWICBitmapSource>()?
    };
    let mut pixels = vec![0; (width * height * 4) as usize].into_boxed_slice();
    source.CopyPixels(ptr::null(), width * 4, &mut pixels)?;
    if !pixels.chunks_exact(4).any(|pixel| pixel[3] != 0) {
        return Err(HRESULT(0x8007000D_u32 as i32).into());
    }
    Ok(AppIcon {
        width,
        height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_application_icon_to_a_bounded_premultiplied_bitmap() {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.unwrap();
        let icon = {
            let stream = unsafe {
                SHCreateMemStream(Some(include_bytes!("../../docs/media/branding/icon.png")))
            }
            .unwrap();
            let factory = unsafe { imaging_factory() }.unwrap();
            decode(&factory, &stream).unwrap()
        };
        unsafe { RoUninitialize() };
        assert_eq!((icon.width, icon.height, icon.pixels.len()), (32, 32, 4096));
        assert!(icon.pixels.chunks_exact(4).any(|pixel| pixel[3] == 0));
        assert!(icon
            .pixels
            .chunks_exact(4)
            .all(|pixel| pixel[..3].iter().all(|&channel| channel <= pixel[3])));
    }
}
