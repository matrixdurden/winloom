//! "Dosya ekle" penceresi: Windows'un kendi dosya seçicisi.

use std::path::PathBuf;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::w;
use winloom_core::t;

/// Seçilen dosyalar; vazgeçilirse boş.
pub fn pick() -> Result<Vec<PathBuf>, String> {
    // Pencere winloom'un önünde açılsın ve onu kilitlesin: düğmeye basıldığında öndeki odur.
    let owner = unsafe { GetForegroundWindow() }.0 as usize;
    // Seçici tek iş parçacıklı COM ister; istekleri karşılayan iş parçacığı öyle olmayabilir.
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = ask(windows::Win32::Foundation::HWND(owner as *mut _));
        CoUninitialize();
        r.map_err(|e| e.message())
    })
    .join()
    .unwrap_or_else(|_| Ok(Vec::new()))
}

unsafe fn ask(owner: windows::Win32::Foundation::HWND) -> windows::core::Result<Vec<PathBuf>> {
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dlg.SetOptions(dlg.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
        dlg.SetTitle(t!(w!("Add sounds"), w!("Ses ekle")))?;
        dlg.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: t!(w!("Sound files"), w!("Ses dosyaları")), pszSpec: w!("*.mp3;*.wav;*.m4a;*.aac;*.wma;*.flac") }])?;
        if dlg.Show(Some(owner)).is_err() {
            return Ok(Vec::new());
        }
        let items = dlg.GetResults()?;
        let mut out = Vec::new();
        for i in 0..items.GetCount()? {
            let p = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            out.push(PathBuf::from(p.to_string()?));
            CoTaskMemFree(Some(p.0 as *const _));
        }
        Ok(out)
    }
}
