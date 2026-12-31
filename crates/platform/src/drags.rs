//! Files that are being dragged in Explorer or from the desktop of Windows, before they are over anything of ours: only
//! those who take them are told about a drag. Looks at nothing but the pointer, and only while a button is held down.
use crate::{util, wins, Post};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static ON: AtomicBool = AtomicBool::new(false);

/// Windows moves the capture to a window of its own while something is dragged.
fn dragging() -> bool {
    let h = wins::foreground();
    if h == 0 || !(wins::is_desktop(h) || wins::class(util::hwnd(h)) == "CabinetWClass") {
        return false;
    }
    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(util::hwnd(h), None), &mut i).is_ok() && !i.hwndCapture.is_invalid() && wins::class(i.hwndCapture) == "CLIPBRDWNDCLASS" }
}
/// The picture Windows hangs on the pointer comes above what of ours has opened since.
pub fn lift() {
    unsafe {
        if let Ok(h) = FindWindowW(windows::core::w!("SysDragImage"), None) {
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
        }
    }
}
/// Where the pointer is while that goes on, and `None` when it is over.
pub fn watch(post: Post<Option<(i32, i32)>>) {
    util::thread("drags", move || {
        let held = || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
        let (mut from, mut was) = (None, None);
        loop {
            if !ON.load(Relaxed) || !held() {
                if was.take().is_some() {
                    post(None);
                }
                from = None;
                std::thread::sleep(Duration::from_millis(if ON.load(Relaxed) { 45 } else { 600 }));
                continue;
            }
            let at = util::cursor();
            let start = *from.get_or_insert(at);
            if was.is_none() && ((at.0 - start.0).abs().max((at.1 - start.1).abs()) < 5 || !dragging()) {
                std::thread::sleep(Duration::from_millis(30));
                continue;
            }
            if was != Some(at) {
                was = Some(at);
                post(was);
            }
            if unsafe { DwmFlush() }.is_err() {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
    });
}
