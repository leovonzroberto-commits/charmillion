//! Being there right after signing in. Programs under `Run` are held back by Windows until it has calmed down;
//! a task that belongs to the user is not, and needs no administrator either.
use crate::util;
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;

fn folder() -> Result<(ITaskService, ITaskFolder)> {
    // Whoever removes the program has not used COM before.
    util::com();
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        let f = s.GetFolder(&BSTR::from("\\"))?;
        Ok((s, f))
    }
}
/// `exe` with `args` at every sign-in of this user.
pub fn add(name: &str, exe: &str, args: &str) -> Result<()> {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    let user = format!("{}\\{}", var("USERDOMAIN"), var("USERNAME"));
    let xml = smooth_core::logon::task(&user, exe, args);
    let (_s, f) = folder()?;
    let none = VARIANT::default();
    unsafe { f.RegisterTask(&BSTR::from(name), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none)? };
    Ok(())
}
pub fn remove(name: &str) {
    if let Ok((_s, f)) = folder() {
        let _ = unsafe { f.DeleteTask(&BSTR::from(name), 0) };
    }
}
/// Seconds since this user has signed in.
pub fn since() -> Option<f32> {
    unsafe {
        let (mut p, mut n) = (PWSTR::null(), 0);
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfo, &mut p, &mut n).ok()?;
        let t = (n as usize >= size_of::<WTSINFOW>()).then(|| (*(p.0 as *const WTSINFOW)).LogonTime);
        WTSFreeMemory(p.0 as _);
        let now = windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime();
        let now = (now.dwHighDateTime as i64) << 32 | now.dwLowDateTime as i64;
        t.filter(|t| *t > 0 && now >= *t).map(|t| (now - t) as f32 / 1e7)
    }
}
/// A little ahead of the others for as long as everybody wants the processor at once.
pub fn hurry(on: bool) {
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), if on { ABOVE_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
    }
}
/// Wait until the taskbar of Windows exists. One of ours before it would keep Explorer from making its own.
pub fn wait_for_explorer(most: std::time::Duration) -> bool {
    let begin = std::time::Instant::now();
    while crate::taskbar::explorer_bars().is_empty() {
        if begin.elapsed() > most {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    true
}
/// Explorer shows its bar several times while it starts. Look more often than usual.
pub fn keep_covered() {
    util::thread("cover", || {
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            crate::taskbar::cover();
        }
    });
}
