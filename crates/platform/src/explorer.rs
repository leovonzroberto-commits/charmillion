//! The windows of Explorer: which folder each of them shows, and what is selected there. And pages of a PDF.
use crate::image::{self, Pixels};
use crate::util::{self, hwnd};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The view of files in a window of Explorer.
struct View {
    top: isize,
    view: IFolderView2,
}
fn views() -> Vec<View> {
    let all = || -> Result<Vec<View>> {
        unsafe {
            let w: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let mut v = vec![];
            for i in 0..w.Count()? {
                let one = || -> Result<Option<View>> {
                    let d = w.Item(&VARIANT::from(i))?;
                    let b: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
                    let h = b.GetWindow()?;
                    // Each tab has a window of its own; only that of the tab in front is to be seen.
                    if !IsWindowVisible(h).as_bool() {
                        return Ok(None);
                    }
                    let view: IFolderView2 = b.QueryActiveShellView()?.cast()?;
                    Ok(Some(View { top: GetAncestor(h, GA_ROOT).0 as isize, view }))
                };
                v.extend(one().ok().flatten());
            }
            Ok(v)
        }
    };
    all().unwrap_or_default()
}
fn desktop() -> Option<IFolderView2> {
    unsafe {
        let w: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        let (loc, root, mut h) = (VARIANT::from(0i32), VARIANT::default(), 0);
        let d = w.FindWindowSW(&loc, &root, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH).ok()?;
        let b: IShellBrowser = d.cast::<IServiceProvider>().ok()?.QueryService(&SID_STopLevelBrowser).ok()?;
        b.QueryActiveShellView().ok()?.cast().ok()
    }
}
fn path(i: &IShellItem) -> Option<String> {
    unsafe { i.GetDisplayName(SIGDN_FILESYSPATH) }.ok().map(util::take).filter(|p| !p.is_empty())
}
/// Each window with the folder it shows.
pub fn folders() -> Vec<(isize, String)> {
    views().into_iter().filter_map(|v| Some((v.top, path(&unsafe { v.view.GetFolder::<IShellItem>() }.ok()?)?))).collect()
}
/// The file that is selected in the window in front, if it is one of Explorer or the desktop.
pub fn selected(front: isize) -> Option<String> {
    let v = if crate::wins::is_desktop(front) { desktop()? } else { views().into_iter().find(|v| v.top == front)?.view };
    unsafe {
        let all = v.GetSelection(false).ok()?;
        if all.GetCount().ok()? < 1 {
            return None;
        }
        path(&all.GetItemAt(0).ok()?)
    }
}
/// All that is selected in this window, or on the desktop if it is no window of files.
pub fn all_selected(front: isize) -> Vec<String> {
    let there = if crate::wins::is_desktop(front) { None } else { views().into_iter().find(|v| v.top == front).map(|v| v.view) };
    let Some(v) = there.or_else(desktop) else { return vec![] };
    unsafe {
        let Ok(all) = v.GetSelection(false) else { return vec![] };
        (0..all.GetCount().unwrap_or(0).min(200)).filter_map(|n| path(&all.GetItemAt(n).ok()?)).collect()
    }
}
/// Whether the keyboard is on the files there, and not in a name that is being changed or in the search.
pub fn on_files(front: isize) -> bool {
    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe {
        let t = GetWindowThreadProcessId(hwnd(front), None);
        if GetGUIThreadInfo(t, &mut i).is_err() || !i.hwndCaret.is_invalid() {
            return false;
        }
        let mut b = [0u16; 64];
        let n = GetClassNameW(i.hwndFocus, &mut b).max(0) as usize;
        matches!(String::from_utf16_lossy(&b[..n]).as_str(), "DirectUIHWND" | "SysListView32" | "SHELLDLL_DefView")
    }
}

/// One page of a PDF, `wide` pixels across, and how many there are.
pub fn page(file: &str, n: u32, wide: u32) -> Result<(Pixels, u32)> {
    use windows::Data::Pdf::*;
    use windows::Storage::{StorageFile, Streams::*};
    let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(file))?.join()?;
    let d = PdfDocument::LoadFromFileAsync(&f)?.join()?;
    let all = d.PageCount()?;
    let p = d.GetPage(n.min(all.saturating_sub(1)))?;
    let (o, s) = (PdfPageRenderOptions::new()?, InMemoryRandomAccessStream::new()?);
    let size = p.Size()?;
    // A long receipt would be a picture nobody has room for.
    let k = (size.Height / size.Width.max(1.0)).max(0.05);
    o.SetDestinationWidth(wide.min((3200.0 / k) as u32).max(64))?;
    p.RenderWithOptionsToStreamAsync(&s, &o)?.join()?;
    let len = s.Size()? as u32;
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    r.LoadAsync(len)?.join()?;
    let mut b = vec![0u8; len as usize];
    r.ReadBytes(&mut b)?;
    Ok((image::decode(&b, 0)?, all))
}
