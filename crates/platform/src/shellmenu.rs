//! What Windows and the programs installed offer for a file: the menu of Explorer, with all that WinRAR, OneDrive and
//! others have put into it. Their code runs in the process that shows it, so this is one of its own: whatever goes
//! wrong in there, the bar stays.
use crate::util::cursor;
use std::cell::RefCell;
use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const FLAG: &str = "--file-menu";
/// The whole menu, instead of one thing from it.
pub const MENU: &str = "menu";
pub const OPEN_WITH: &str = "openwith";
/// How the process ends when the user wants another name for the file: that is asked for elsewhere.
pub const RENAME: i32 = 7;

/// Do `verb` with a file, or show the menu at the pointer. Waits until that is over, so not for the interface.
/// Tells how the process has ended. `other`: something was chosen that may open a window of another program.
pub fn ask(verb: &str, path: &str, dark: bool, other: impl FnOnce()) -> Option<i32> {
    let (x, y) = cursor();
    let exe = std::env::current_exe().ok()?;
    let mut p = std::process::Command::new(exe).args([FLAG, verb, &x.to_string(), &y.to_string(), if dark { "1" } else { "0" }, path]).stdout(std::process::Stdio::piped()).creation_flags(0x0800_0000).spawn().ok()?;
    // It is to have the keyboard, and the user has clicked here.
    let _ = unsafe { AllowSetForegroundWindow(p.id()) };
    let mut line = String::new();
    if let Some(out) = p.stdout.take() {
        use std::io::BufRead;
        let _ = std::io::BufReader::new(out).read_line(&mut line);
    }
    if line.trim() == "other" {
        other();
    }
    p.wait().ok()?.code()
}

thread_local!(static SHOWN: RefCell<Option<IContextMenu>> = const { RefCell::new(None) });
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        // Some entries are drawn by the program they belong to, and submenus are filled when they open.
        if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
            let menu = SHOWN.with(|s| s.try_borrow().ok().and_then(|s| s.clone()));
            if let Some(menu) = menu {
                if let Ok(m3) = menu.cast::<IContextMenu3>() {
                    let mut r = LRESULT(0);
                    if m3.HandleMenuMsg2(m, w, l, Some(&mut r)).is_ok() {
                        return r;
                    }
                } else if let Ok(m2) = menu.cast::<IContextMenu2>() {
                    if m2.HandleMenuMsg(m, w, l).is_ok() {
                        return LRESULT((m != WM_INITMENUPOPUP) as isize);
                    }
                }
            }
        }
        DefWindowProcW(h, m, w, l)
    }
}
/// Menus follow the theme of programs only when asked to, and only by number.
unsafe fn darken() {
    unsafe {
        let Ok(lib) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        if let (Some(mode), Some(flush)) = (GetProcAddress(lib, PCSTR(135 as *const u8)), GetProcAddress(lib, PCSTR(136 as *const u8))) {
            let mode: extern "system" fn(i32) -> i32 = std::mem::transmute(mode);
            let flush: extern "system" fn() = std::mem::transmute(flush);
            mode(2);
            flush();
        }
    }
}
unsafe extern "system" fn count(h: HWND, n: LPARAM) -> BOOL {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == GetCurrentProcessId() && IsWindowVisible(h).as_bool() {
            *(n.0 as *mut u32) += 1;
            // The panel it was asked for from is above all ordinary windows.
            if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0 {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                let _ = SetForegroundWindow(h);
            }
        }
    }
    true.into()
}

/// The process itself. `args`: what `ask` has written.
pub fn run(args: &[String]) -> i32 {
    let [verb, x, y, dark, path] = args else { return 2 };
    let at = POINT { x: x.parse().unwrap_or(0), y: y.parse().unwrap_or(0) };
    show(verb, at, dark == "1", path).unwrap_or(1)
}
fn show(verb: &str, at: POINT, dark: bool, path: &str) -> Result<i32> {
    unsafe {
        OleInitialize(None)?;
        if dark {
            darken();
        }
        let hi = GetModuleHandleW(None)?;
        let class = w!("CharmillionFileMenu");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: class, ..Default::default() });
        // Not to be seen: menus need a window they belong to.
        let host = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class, w!(""), WS_POPUP, at.x, at.y, 0, 0, None, None, Some(hi.into()), None)?;
        let name = HSTRING::from(path);
        if verb == OPEN_WITH {
            let info = OPENASINFO { pcszFile: PCWSTR(name.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_EXEC | OAIF_ALLOW_REGISTRATION };
            let _ = SHOpenWithDialog(None, &info);
            return Ok(0);
        }
        let item: IShellItem = SHCreateItemFromParsingName(&name, None)?;
        let menu: IContextMenu = item.BindToHandler(None, &BHID_SFUIObject)?;
        let popup = CreatePopupMenu()?;
        const FIRST: u32 = 1;
        // Programs have to have said what they can do before they can be asked for it.
        menu.QueryContextMenu(popup, 0, FIRST, 0x7fff, CMF_NORMAL | CMF_EXPLORE | CMF_CANRENAME).ok()?;
        let mut text = (vec![], vec![]);
        let (ansi, wide) = if verb == MENU {
            SHOWN.set(Some(menu.clone()));
            let _ = SetForegroundWindow(host);
            let n = TrackPopupMenuEx(popup, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, at.x, at.y, host, None).0 as u32;
            SHOWN.set(None);
            if n < FIRST {
                return Ok(0);
            }
            let n = (n - FIRST) as usize;
            let mut b = [0u16; 128];
            let said = menu.GetCommandString(n, GCS_VERBW, None, PSTR(b.as_mut_ptr() as _), b.len() as u32).is_ok();
            let verb = if said { PCWSTR(b.as_ptr()).to_string().unwrap_or_default().to_lowercase() } else { String::new() };
            if verb == "rename" {
                return Ok(RENAME);
            }
            if !matches!(verb.as_str(), "cut" | "copy" | "paste" | "delete" | "link" | "properties" | "pintohome" | "copyaspath") {
                use std::io::Write;
                let _ = writeln!(std::io::stdout(), "other");
            }
            (PCSTR(n as *const u8), PCWSTR(n as *const u16))
        } else {
            text = (verb.bytes().chain([0]).collect::<Vec<u8>>(), verb.encode_utf16().chain([0]).collect::<Vec<u16>>());
            (PCSTR(text.0.as_ptr()), PCWSTR(text.1.as_ptr()))
        };
        let info = CMINVOKECOMMANDINFOEX {
            cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            // Unicode, with a place for windows, and not over before it is done.
            fMask: 0x4000 | 0x2000_0000 | 0x100,
            hwnd: host,
            lpVerb: ansi,
            lpVerbW: wide,
            nShow: SW_SHOWNORMAL.0,
            ptInvoke: at,
            ..Default::default()
        };
        let done = menu.InvokeCommand(&info as *const _ as *const CMINVOKECOMMANDINFO);
        drop(text);
        // What was cut or copied is to outlive this process.
        let _ = OleFlushClipboard();
        // Windows such as that of the properties live here, and close with us.
        let since = Instant::now();
        let mut empty = Instant::now();
        loop {
            MsgWaitForMultipleObjects(None, false, 200, QS_ALLINPUT);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let mut n = 0u32;
            let _ = EnumWindows(Some(count), LPARAM(&mut n as *mut u32 as isize));
            if n > 0 {
                empty = Instant::now();
            }
            if since.elapsed() > Duration::from_millis(1500) && empty.elapsed() > Duration::from_millis(1200) {
                break;
            }
        }
        done.map(|_| 0)
    }
}
