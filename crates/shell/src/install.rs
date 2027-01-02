//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
use smooth_core::APP;
use smooth_platform::{apps, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Error, HSTRING, PCWSTR};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The task that does not wait.
const TASK: &str = "Charmillion - abrir com o Windows";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Kept with the entry in Installed apps. Whatever is not `BESIDE_MODE` is in place of the taskbar.
const MODE: &str = "Mode";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Charmillion";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    starts(APP)
}
/// Whether Windows starts the program of that name.
fn starts(name: &str) -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, name).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, name).is_some()
}
/// Nothing starts it any more, by the entry or by the task.
pub fn forget_start(name: &str, task: &str) {
    smooth_platform::logon::remove(task);
    util::reg_delete(HKEY_CURRENT_USER, RUN, name);
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, name);
}
pub fn set_autostart(on: bool) -> Done {
    if on && is_setup() {
        // Windows would open the installer every time.
        return Err(wrong("Para abrir junto com o Windows, instale antes: abra o arquivo Instalar Charmillion"));
    }
    start_with_windows(on, &exe())
}
fn start_with_windows(on: bool, exe: &Path) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        // The entry is what Windows shows and switches. The task only does the same sooner, and whoever comes second leaves.
        // Without it, it is as before.
        let _ = smooth_platform::logon::add(TASK, &exe.to_string_lossy(), "--boot");
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\" --boot", exe.display()))
    } else {
        smooth_platform::logon::remove(TASK);
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Charmillion")
}
/// The installed program.
pub fn target() -> PathBuf {
    home().join("charmillion.exe")
}
pub fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Charmillion.lnk")
}

const BESIDE_MODE: u32 = 2;
fn mode(full: bool) -> u32 {
    if full { 1 } else { BESIDE_MODE }
}
/// Whether this is the installed copy.
pub fn installed() -> bool {
    exe() == home().join("charmillion.exe")
}
/// The installed copy may stay beside the taskbar of Windows instead of taking its place.
pub fn beside() -> bool {
    installed() && util::reg_u32(HKEY_CURRENT_USER, REMOVE, MODE) == Some(BESIDE_MODE)
}
/// Take the place of the taskbar from the next start on, or stay beside it. The next start is now: whoever calls this ends.
pub fn set_full(on: bool) -> Done {
    if installed() {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, MODE, mode(on))?;
    }
    Command::new(exe()).args(["--after", &std::process::id().to_string()]).args((!on).then_some("--try")).spawn().map(drop).map_err(wrong)
}
/// The file that people download is called that way, and asks before it does anything.
pub fn is_setup() -> bool {
    exe().file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("instalar"))
}
/// The window of the installer.
pub fn setup() -> Done {
    const GO: i32 = 101;
    const GONE: i32 = 102;
    const BESIDE: i32 = 201;
    const FULL: i32 = 202;
    let own = target().is_file() && util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_some();
    // Under its old name it is an update too.
    let before = !own && crate::adopt::installed();
    let there = own || before;
    let (key, name) = if before { (crate::adopt::REMOVE, smooth_core::adopt::OLD) } else { (REMOVE, APP) };
    let full = !there || util::reg_u32(HKEY_CURRENT_USER, key, MODE) != Some(BESIDE_MODE);
    let auto = !there || starts(name);
    // What is there, what comes, and what is new in it.
    let mine = smooth_core::release::Version::own();
    let had = util::reg_text(HKEY_CURRENT_USER, key, "DisplayVersion").unwrap_or_default();
    let which = match (before, had == mine.to_string()) {
        (true, _) => format!("O Horizonte agora se chama {APP}. Esta é a versão {mine}."),
        (_, true) => format!("A versão {mine} já está instalada. Atualizar instala de novo."),
        _ => format!("Você tem a versão {had}. Esta é a {mine}."),
    };
    let update = HSTRING::from(format!("{which}\n\nSuas pastas, temas e configurações continuam como estão."));
    let title = HSTRING::from(if there { format!("Atualizar para o {APP} {mine}") } else { format!("Instalar o {APP} {mine}") });
    let news = HSTRING::from(news());
    let button = |id, text| TASKDIALOG_BUTTON { nButtonID: id, pszButtonText: text };
    let mut buttons = vec![button(GO, if there { w!("Atualizar") } else { w!("Instalar") })];
    if own {
        buttons.push(button(GONE, w!("Desinstalar")));
    }
    let radios = [
        button(FULL, w!("Só o Charmillion, no lugar da barra do Windows")),
        button(BESIDE, w!("Junto com a barra do Windows")),
    ];
    // Not tried enough there yet, so the bar of Windows stays unless the user wants otherwise.
    let old = !util::win11();
    let mut config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | if auto { TDF_VERIFICATION_FLAG_CHECKED } else { TASKDIALOG_FLAGS(0) },
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: w!("Charmillion"),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: if there {
            PCWSTR(update.as_ptr())
        } else if old {
            w!("Seu Windows é o 10, e nele o Charmillion ainda está em teste. Para começar, escolha junto com a barra do Windows.\n\nEle fica só no seu usuário, sem pedir senha de administrador.\n\nComo ele deve aparecer?")
        } else {
            w!("Ele fica só no seu usuário do Windows, sem pedir senha de administrador. A barra do Windows volta quando você fecha o Charmillion.\n\nComo ele deve aparecer?")
        },
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: GO,
        cRadioButtons: 2,
        pRadioButtons: radios.as_ptr(),
        nDefaultRadioButton: if full && (there || !old) { FULL } else { BESIDE },
        pszVerificationText: w!("Abrir junto com o Windows"),
        pszExpandedInformation: PCWSTR(news.as_ptr()),
        pszCollapsedControlText: w!("Novidades desta versão"),
        pszExpandedControlText: w!("Novidades desta versão"),
        ..Default::default()
    };
    config.Anonymous1.pszMainIcon = PCWSTR(TD_SHIELD_ICON.0);
    let (mut pressed, mut radio, mut start) = (0, FULL, windows::core::BOOL(0));
    unsafe { TaskDialogIndirect(&config, Some(&mut pressed), Some(&mut radio), Some(&mut start))? };
    match pressed {
        GO => {}
        GONE => return uninstall(),
        _ => return Ok(()),
    }
    install_as(Some(radio == FULL), Some(start.as_bool()))?;
    if there {
        // The new copy shows its notes by itself. A window in front of them would only be in the way.
        return Ok(());
    }
    let done = "Instalado. O Charmillion já está aberto, e fica também no menu Iniciar.\n\nO arquivo que você baixou pode ser apagado.";
    unsafe { MessageBoxW(None, &HSTRING::from(done), w!("Charmillion"), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND) };
    Ok(())
}

/// The notes of this version as plain text.
fn news() -> String {
    use smooth_core::release::{history, Note};
    let first = history().into_iter().next();
    first.iter().flat_map(|p| &p.notes).map(|n| match n {
        Note::Head(t) => format!("\n{t}"),
        Note::Item(t) => format!("• {t}"),
        Note::Text(t) => t.clone(),
    }).collect::<Vec<_>>().join("\n")
}

/// Ask the running copy to leave, wherever it was started from, and wait until its file is free.
fn stop(file: &Path) -> Done {
    if crate::adopt::quit() {
        // Its guard still reads its notes.
        std::thread::sleep(Duration::from_secs(4));
    }
    if let Some(pid) = call(Call::Quit) {
        crate::guard::ended(pid, Duration::from_secs(12));
    }
    // Its guard needs a moment more.
    for _ in 0..100 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Charmillion is still running")))
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    install_as(None, None)
}
/// `full`: in place of the taskbar of Windows. `auto`: start with it. `None`: as it was.
fn install_as(full: Option<bool>, auto: Option<bool>) -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), target());
    let before = crate::adopt::installed();
    // Without the window of the installer it goes on as it was.
    let full = full.or_else(|| before.then(|| util::reg_u32(HKEY_CURRENT_USER, crate::adopt::REMOVE, MODE) != Some(BESIDE_MODE)));
    let auto = auto.or_else(|| before.then(|| starts(smooth_core::adopt::OLD)));
    if from != to {
        stop(&to)?;
        if before {
            stop(&crate::adopt::exe())?;
        }
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", smooth_core::release::VERSION),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if let Some(full) = full {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, MODE, mode(full))?;
    }
    if let Some(auto) = auto {
        start_with_windows(auto, &to)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\" --boot"))?;
        }
    }
    if before {
        crate::adopt::clear();
    }
    // With the old copy gone the data folder can move instead of being copied.
    crate::adopt::bring().map_err(wrong)?;
    if from != to {
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("charmillion.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", smooth_core::release::VERSION);
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Charmillion from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("charmillion.exe");
    if let Some(pid) = call(Call::Quit) {
        crate::guard::ended(pid, Duration::from_secs(12));
    }
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    // Before the list of what was hidden goes too.
    crate::tuck::release_alone();
    crate::tuck::return_bin();
    if claude_undo().is_ok() {
        // Both were only there to give the status line back.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    set_autostart(false)?;
    let _ = std::fs::remove_file(shortcut());
    crate::update::clean_beside(&to);
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("SMOOTH_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        smooth_core::store::forget(&util::data_dir());
    }
    ask(tr("Charmillion has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Charmillion"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// How the settings of Claude Code were before Charmillion first changed them.
fn before_us(settings: &Path) -> PathBuf {
    settings.with_extension("json.before-charmillion")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of Charmillion that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l).is_none_or(|p| p.is_file())))
}
/// Which copy of Charmillion a status line runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy(line: &str) -> Option<&Path> {
    let before = line.split_once(FLAG)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// A status line that starts that old copy starts this program instead.
pub fn claude_follow(old: &Path) -> Result<(), String> {
    let mut m = read_settings()?;
    // It may be written in its short form.
    let same = |p: &Path| p.file_name() == old.file_name() || std::fs::canonicalize(p).ok().is_some_and(|p| std::fs::canonicalize(old).is_ok_and(|o| o == p));
    if !line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l).is_some_and(same)) {
        return Ok(());
    }
    let path = util::short_path(&target()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    m["statusLine"]["command"] = format!("{path} {FLAG}").into();
    let kept = claude_settings().with_extension("json.before-horizonte");
    if kept.exists() {
        let _ = std::fs::rename(kept, before_us(&claude_settings()));
    }
    write_settings(m)
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    let copy = before_us(&p);
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = smooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == smooth_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::copy;
    use std::path::Path;

    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/charmillion.exe --claude-statusline"), Some(Path::new("C:/Apps/charmillion.exe")));
        assert_eq!(copy("\"C:/My Apps/charmillion.exe\" --claude-statusline"), Some(Path::new("C:/My Apps/charmillion.exe")));
        for own in [
            "bash -c 'C:/Apps/charmillion.exe --claude-statusline | head -1'",
            "& \"C:/Apps/charmillion.exe\" --claude-statusline",
            "C:/wrap.exe C:/Apps/charmillion.exe --claude-statusline",
            "~/charmillion.exe --claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own), None, "{own}");
        }
    }
}
