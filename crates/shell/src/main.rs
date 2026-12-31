#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod adopt;
mod app;
mod clips;
mod desk;
mod drop;
mod files;
mod film;
mod frame;
mod goo;
mod guard;
mod horizon;
mod icons;
mod input;
mod install;
mod jobs;
mod layout;
mod moments;
mod overlay;
mod peek;
mod pick;
mod puff;
mod render;
mod search;
mod snip;
mod state;
mod surface;
mod sweep;
mod take;
mod texts;
mod tools;
mod themes;
mod tuck;
mod ui;
mod uia;
mod update;
mod views;
mod win;

use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "smooth [option]
  (nothing)     start, or open the settings of the running copy
  --try         start beside the Windows taskbar: nothing is hidden, no keys are taken
  --quit        end the running copy
  --restore     bring the Windows taskbar back
  --install     copy to your programs, with a shortcut
  --uninstall   remove that copy
  --version";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if matches!(first, "--render" | "--help" | "-h" | "/?" | "--version") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let end = |r: windows::core::Result<()>| {
        if let Err(e) = r {
            install::failed(&e);
            std::process::exit(1);
        }
    };
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    smooth_core::i18n::set_language(util::system_look().language);
    match first {
        "" if install::is_setup() => end(install::setup()),
        "" => run(install::beside(), false),
        // By Windows, after signing in: by the task or by the older entry, whichever is first.
        "--boot" => {
            if !install::autostart() {
                return;
            }
            smooth_platform::logon::hurry(true);
            let pid = arg(2).parse().unwrap_or(0);
            if pid != 0 {
                guard::ended(pid, Duration::from_secs(10));
            }
            run(install::beside(), true)
        }
        "--try" => run(true, false),
        // The copy before this one is still putting things back.
        "--after" => {
            guard::ended(arg(1).parse().unwrap_or(0), Duration::from_secs(20));
            run(arg(2) == "--try" || install::beside(), false)
        }
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0)),
        "--guard-desk" => guard::detach_desk(arg(1).parse().unwrap_or(0)),
        "--watch-desk" => guard::watch_desk(arg(1).parse().unwrap_or(0)),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0)),
        "--handover" => update::hand_over(arg(1).parse().unwrap_or(0), arg(2), &args[3.min(args.len())..]),
        "--restore" => {
            smooth_platform::banners::release();
            tuck::release_alone();
            taskbar::restore()
        }
        "--quit" => {
            adopt::quit();
            // Come back only when it is gone, so that whatever follows can start a new one.
            if let Some(pid) = win::call(win::Call::Quit) {
                guard::ended(pid, Duration::from_secs(10));
            }
        }
        "--install" => end(install::install()),
        "--uninstall" => end(install::uninstall()),
        smooth_platform::shellmenu::FLAG => std::process::exit(smooth_platform::shellmenu::run(&args[1..])),
        "--claude-statusline" => install::claude_line(),
        "--version" => println!("{} {}", smooth_core::APP, smooth_core::release::VERSION),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
}

fn run(trial: bool, boot: bool) {
    smooth_platform::util::eager();
    let since = Instant::now();
    if adopt::quit() {
        // Its guard still puts things back, and reads its notes for that.
        std::thread::sleep(Duration::from_secs(4));
    }
    if let Err(e) = adopt::bring() {
        // Starting empty would look as if everything were gone.
        let text = format!("Não consegui trazer suas configurações do Horizonte. Nada foi apagado.\n\n{e}");
        return install::failed(&windows::core::Error::new(windows::Win32::Foundation::E_FAIL, text));
    }
    while !guard::alone() {
        if boot {
            return;
        }
        // The other copy may be about to end. Then this one takes its place.
        match win::call(win::Call::Show) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("SMOOTH_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    let how = app::Run { trial, hands_off: var("SMOOTH_TEST").is_some(), screens, boot };
    if boot {
        smooth_platform::logon::wait_for_explorer(Duration::from_secs(40));
    }
    // What was noted then is still right after a restart; showing the taskbar first would only make it flash.
    if !trial && !boot {
        // A copy that did not end properly may have left the taskbar hidden.
        taskbar::give_back(PATIENCE);
    }
    // Starting two programs takes a moment that nobody has to wait for.
    let watcher = std::thread::spawn(move || guard::start(trial));
    if !boot {
        let _ = watcher.join();
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, smooth_core::release::VERSION, std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    match std::panic::catch_unwind(|| app::start(how)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            tuck::release();
            smooth_platform::banners::release();
            taskbar::give_back(PATIENCE);
            // So early the screen may not be ready. A few more tries before anybody is bothered.
            let turn: u32 = std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(0);
            if boot && turn < 5 {
                std::thread::sleep(Duration::from_millis(1200));
                if let Ok(exe) = std::env::current_exe() {
                    let again = std::process::Command::new(exe).args(["--boot", &(turn + 1).to_string(), &std::process::id().to_string()]).spawn();
                    if again.is_ok() {
                        std::process::exit(1);
                    }
                }
            }
            install::failed(&e);
            std::process::exit(1);
        }
        Err(_) => {
            tuck::release();
            smooth_platform::banners::release();
            taskbar::give_back(PATIENCE);
            std::process::exit(guard::PANIC as i32);
        }
    }
}
