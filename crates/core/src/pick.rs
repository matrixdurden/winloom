//! Windows'un dosya ve klasör seçme penceresi.

use std::path::PathBuf;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::{PCWSTR, Result};

use crate::win::wide;

pub fn folder() -> Option<PathBuf> {
    show(None).pop()
}

/// `filter`: ("Videolar", "*.mp4;*.webm"). Vazgeçilirse boş döner.
pub fn files(name: &str, filter: &str) -> Vec<PathBuf> {
    show(Some((name.into(), filter.into())))
}

fn show(filter: Option<(String, String)>) -> Vec<PathBuf> {
    // Pencere tek iş parçacıklı COM dairesi ister; çağıranınki öyle olmayabilir.
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = open(filter);
        CoUninitialize();
        r.unwrap_or_default()
    })
    .join()
    .unwrap_or_default()
}

unsafe fn open(filter: Option<(String, String)>) -> Result<Vec<PathBuf>> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        match filter {
            None => d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?,
            Some((name, spec)) => {
                let (name, spec) = (wide(name), wide(spec));
                d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }])?;
                d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM)?;
            }
        }
        d.Show(Some(GetForegroundWindow()))?;
        let path = |i: IShellItem| -> Result<PathBuf> {
            let p = i.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0.cast()));
            Ok(s.into())
        };
        let list = d.GetResults()?;
        (0..list.GetCount()?).map(|n| path(list.GetItemAt(n)?)).collect()
    }
}
