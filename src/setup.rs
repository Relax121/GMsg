#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Glance Notify Setup requires Windows 11.");
}

#[cfg(windows)]
fn main() {
    std::process::exit(installer::run());
}

#[cfg(windows)]
mod installer {
    use std::{
        fs,
        os::windows::ffi::OsStrExt,
        path::{Path, PathBuf},
    };
    use windows::{
        core::{w, Error, Result, HRESULT, HSTRING, PCWSTR, PWSTR},
        Foundation::{Collections::IIterable, Uri},
        Management::Deployment::{DeploymentOptions, PackageManager},
        Win32::{
            Foundation::{CloseHandle, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, HWND, WAIT_OBJECT_0},
            Security::Cryptography::*,
            System::{
                Com::{
                    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
                },
                SystemInformation::GetTickCount64,
                Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE},
                WinRT::*,
            },
            UI::{Shell::*, WindowsAndMessaging::*},
        },
    };

    const PACKAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/setup.msix"));
    const CERTIFICATE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/publisher.cer"));
    const TITLE: PCWSTR = w!("掠影安装程序");
    const PUBLISHER: &str = match option_env!("GLANCE_SETUP_PUBLISHER") {
        Some(value) => value,
        None => "CN=Glance Notify Local Test",
    };

    pub fn run() -> i32 {
        let command = std::env::args().nth(1);
        let result = check_payload();
        match command.as_deref() {
            Some("--check-payload") => return i32::from(result.is_err()),
            Some("--trust-publisher") => {
                return i32::from(result.and_then(|()| trust_publisher()).is_err())
            }
            Some(_) => return 2,
            None => {}
        }

        let result = result.and_then(|()| {
            if !CERTIFICATE.is_empty() && !publisher_is_trusted()? {
                elevate_for_certificate()?;
            }
            install()
        });
        match result {
            Ok(()) => 0,
            Err(error) => {
                let message = if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    "已取消安装。重新双击安装程序可再试一次。".to_owned()
                } else {
                    format!(
                        "安装未完成。\n\n{}\n错误代码 0x{:08X}",
                        error.message(),
                        error.code().0 as u32
                    )
                };
                show(&message, MB_ICONERROR);
                1
            }
        }
    }

    fn check_payload() -> Result<()> {
        if !PACKAGE.starts_with(b"PK\x03\x04") {
            return Err(Error::new(
                HRESULT(0x8007000D_u32 as i32),
                "安装文件缺失或已损坏。",
            ));
        }
        if !CERTIFICATE.is_empty() {
            unsafe {
                let context = CertCreateCertificateContext(X509_ASN_ENCODING, CERTIFICATE);
                if context.is_null() {
                    return Err(Error::from_win32());
                }
                let _ = CertFreeCertificateContext(Some(context));
            }
        }
        Ok(())
    }

    fn open_trusted_people(flags: CERT_OPEN_STORE_FLAGS) -> Result<HCERTSTORE> {
        unsafe {
            CertOpenStore(
                CERT_STORE_PROV_SYSTEM_W,
                CERT_QUERY_ENCODING_TYPE(0),
                None,
                CERT_OPEN_STORE_FLAGS(CERT_SYSTEM_STORE_LOCAL_MACHINE) | flags,
                Some(w!("TrustedPeople").as_ptr().cast()),
            )
        }
    }

    fn publisher_is_trusted() -> Result<bool> {
        unsafe {
            let store =
                match open_trusted_people(CERT_STORE_READONLY_FLAG | CERT_STORE_OPEN_EXISTING_FLAG)
                {
                    Ok(store) => store,
                    Err(error) if error.code() == HRESULT::from_win32(ERROR_FILE_NOT_FOUND.0) => {
                        return Ok(false)
                    }
                    Err(error) => return Err(error),
                };
            let expected = CertCreateCertificateContext(X509_ASN_ENCODING, CERTIFICATE);
            if expected.is_null() {
                let error = Error::from_win32();
                let _ = CertCloseStore(store, 0);
                return Err(error);
            }
            let found = CertFindCertificateInStore(
                store,
                X509_ASN_ENCODING,
                0,
                CERT_FIND_EXISTING,
                Some(expected.cast()),
                None,
            );
            if !found.is_null() {
                let _ = CertFreeCertificateContext(Some(found));
            }
            let _ = CertFreeCertificateContext(Some(expected));
            let _ = CertCloseStore(store, 0);
            Ok(!found.is_null())
        }
    }

    fn trust_publisher() -> Result<()> {
        if CERTIFICATE.is_empty() {
            return Ok(());
        }
        let store = open_trusted_people(CERT_OPEN_STORE_FLAGS(0))?;
        unsafe {
            let result = CertAddEncodedCertificateToStore(
                store,
                X509_ASN_ENCODING,
                CERTIFICATE,
                CERT_STORE_ADD_USE_EXISTING,
                None,
            );
            let _ = CertCloseStore(store, 0);
            result
        }
    }

    fn elevate_for_certificate() -> Result<()> {
        let executable = wide_path(&std::env::current_exe()?);
        unsafe {
            // Elevate only the certificate operation. Package registration stays with the desktop user.
            let mut child = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
                lpVerb: w!("runas"),
                lpFile: PCWSTR(executable.as_ptr()),
                lpParameters: w!("--trust-publisher"),
                nShow: SW_HIDE.0,
                ..Default::default()
            };
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
            let started = ShellExecuteExW(&mut child);
            CoUninitialize();
            started?;
            let outcome = if WaitForSingleObject(child.hProcess, INFINITE) == WAIT_OBJECT_0 {
                let mut code = 1;
                GetExitCodeProcess(child.hProcess, &mut code).map(|()| code)
            } else {
                Err(Error::from_win32())
            };
            let _ = CloseHandle(child.hProcess);
            if outcome? != 0 || !publisher_is_trusted()? {
                return Err(Error::new(
                    HRESULT(0x800B0109_u32 as i32),
                    "Windows 未能信任掠影的本地签名证书。",
                ));
            }
        }
        Ok(())
    }

    struct StagedPackage(PathBuf);

    impl StagedPackage {
        fn write() -> Result<Self> {
            let stamp = unsafe { GetTickCount64() };
            let path = std::env::temp_dir().join(format!(
                "glance-install-{}-{stamp}.msix",
                std::process::id()
            ));
            let mut output = fs::File::create_new(&path)?;
            let staging = Self(path);
            let result = std::io::Write::write_all(&mut output, PACKAGE);
            drop(output);
            result?;
            Ok(staging)
        }
    }

    impl Drop for StagedPackage {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn install() -> Result<()> {
        let package = StagedPackage::write()?;
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        let result = deploy(&package.0);
        unsafe {
            RoUninitialize();
        }
        result
    }

    fn deploy(path: &Path) -> Result<()> {
        let filename = wide_path(path);
        let mut url = [0u16; 4096];
        let mut length = url.len() as u32;
        unsafe {
            UrlCreateFromPathW(
                PCWSTR(filename.as_ptr()),
                PWSTR(url.as_mut_ptr()),
                &mut length,
                0,
            )?;
        }
        let uri = Uri::CreateUri(&HSTRING::from_wide(&url[..length as usize])?)?;
        let manager = PackageManager::new()?;
        let result = manager
            .AddPackageAsync(
                &uri,
                None::<&IIterable<Uri>>,
                DeploymentOptions::ForceTargetApplicationShutdown,
            )?
            .get()?;
        let status = result.ExtendedErrorCode()?;
        if status.is_err() {
            return Err(Error::new(status, result.ErrorText()?.to_string_lossy()));
        }
        if launch(&manager).is_err() {
            show(
                "安装成功。请从开始菜单打开「掠影 · Glance Notify」，点击「通知访问」。",
                MB_ICONINFORMATION,
            );
        }
        Ok(())
    }

    fn launch(manager: &PackageManager) -> Result<()> {
        let packages = manager.FindPackagesByUserSecurityIdNamePublisher(
            &HSTRING::new(),
            &HSTRING::from("GlanceNotify.Desktop"),
            &HSTRING::from(PUBLISHER),
        )?;
        let family = packages
            .into_iter()
            .next()
            .ok_or_else(|| Error::new(HRESULT(0x80070490_u32 as i32), "找不到已安装的掠影。"))?
            .Id()?
            .FamilyName()?;
        let aumid = HSTRING::from(format!("{family}!Glance"));
        unsafe {
            let activation: IApplicationActivationManager =
                CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_INPROC_SERVER)?;
            activation.ActivateApplication(PCWSTR(aumid.as_ptr()), w!(""), AO_NONE)?;
        }
        Ok(())
    }

    fn wide_path(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    fn show(message: &str, icon: MESSAGEBOX_STYLE) {
        let message = HSTRING::from(message);
        unsafe {
            MessageBoxW(
                HWND::default(),
                PCWSTR(message.as_ptr()),
                TITLE,
                MB_OK | icon,
            );
        }
    }
}
