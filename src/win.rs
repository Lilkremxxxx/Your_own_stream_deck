//! Everything that touches Windows. One thread owns COM, so audio objects never cross threads.
use std::{ffi::c_void, sync::mpsc, thread, time::Duration};
use tokio::sync::oneshot;
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as MediaManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback,
    },
    Win32::{
        Globalization::GetUserDefaultUILanguage,
        Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND, FILETIME, HWND, LPARAM},
        Security::Credentials::*,
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::{Com::*, ProcessStatus::*, Registry::*, Shutdown::LockWorkStation, SystemInformation::*, Threading::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING, PCWSTR, PWSTR, w},
};

use crate::machine::Load;

type Result<T> = std::result::Result<T, String>;
pub type Request = (Cmd, oneshot::Sender<Result<()>>);

#[derive(Debug, PartialEq)]
pub enum Cmd {
    ToggleMic,
    Volume(u8),
    Keys(Vec<u16>),
    Text(String),
    Lock,
}

/// `None` means there is no such device right now.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct State {
    pub muted: Option<bool>,
    pub vol: Option<u8>,
    pub playing: bool,
}

pub fn start(on_state: impl Fn(State) + Send + 'static) -> mpsc::Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    thread::spawn(move || {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().expect("COM init");
        let mut audio = Audio {
            devices: unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.expect("audio service"),
            muted_by_us: vec![],
        };
        let media = MediaManager::RequestAsync().and_then(|r| r.join()).ok();
        let mut last = None;
        loop {
            // Polling catches changes made elsewhere (headset swapped, volume keys) without COM callbacks.
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok((cmd, reply)) => _ = reply.send(audio.run(cmd)),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            let now = State {
                muted: audio.muted(),
                vol: audio.volume(),
                playing: media.as_ref().is_some_and(is_playing),
            };
            if last != Some(now) {
                last = Some(now);
                on_state(now);
            }
        }
    });
    tx
}

fn is_playing(m: &MediaManager) -> bool {
    m.GetCurrentSession()
        .and_then(|s| s.GetPlaybackInfo())
        .and_then(|i| i.PlaybackStatus())
        .is_ok_and(|s| s == Playback::Playing)
}

struct Audio {
    devices: IMMDeviceEnumerator,
    muted_by_us: Vec<String>,
}

impl Audio {
    fn run(&mut self, cmd: Cmd) -> Result<()> {
        match cmd {
            Cmd::ToggleMic => self.toggle_mic(),
            Cmd::Volume(v) => self.set_volume(v).map_err(|e| e.message()),
            Cmd::Keys(keys) => press(&keys),
            Cmd::Text(text) => type_text(&text),
            Cmd::Lock => unsafe { LockWorkStation() }.map_err(|e| e.message()),
        }
    }

    /// Every active microphone, because Discord may use one that is not the Windows default.
    fn mics(&self) -> windows::core::Result<Vec<(String, IAudioEndpointVolume)>> {
        unsafe {
            let all = self.devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            (0..all.GetCount()?).map(|i| open(&all.Item(i)?)).collect()
        }
    }

    /// Muted only when no microphone at all can be heard.
    fn muted(&self) -> Option<bool> {
        let mics = self.mics().ok().filter(|m| !m.is_empty())?;
        Some(mics.iter().all(|(_, v)| is_muted(v)))
    }

    fn toggle_mic(&mut self) -> Result<()> {
        let mics = self.mics().map_err(|e| e.message())?;
        if mics.is_empty() {
            return Err("Máy không có mic nào đang hoạt động".into());
        }
        let mut result = Ok(());
        let mut set = |v: &IAudioEndpointVolume, mute: bool| match unsafe { v.SetMute(mute, std::ptr::null()) } {
            Ok(()) => true,
            Err(e) => {
                result = Err(e.message());
                false
            }
        };
        if mics.iter().all(|(_, v)| is_muted(v)) {
            // Only bring back what we muted: a mic the user silenced on purpose must stay silent.
            let mut back: Vec<_> = mics.into_iter().filter(|(id, _)| self.muted_by_us.contains(id)).collect();
            if back.is_empty() {
                back = [eConsole, eCommunications].into_iter()
                    .filter_map(|role| unsafe { self.devices.GetDefaultAudioEndpoint(eCapture, role) }.ok())
                    .filter_map(|d| open(&d).ok())
                    .collect();
            }
            for (_, v) in &back {
                set(v, false);
            }
            self.muted_by_us.clear();
        } else {
            for (id, v) in mics.iter().filter(|(_, v)| !is_muted(v)) {
                if set(v, true) && !self.muted_by_us.contains(id) {
                    self.muted_by_us.push(id.clone());
                }
            }
        }
        result
    }

    fn speaker(&self) -> windows::core::Result<IAudioEndpointVolume> {
        unsafe { self.devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None) }
    }

    fn volume(&self) -> Option<u8> {
        let v = self.speaker().ok()?;
        if is_muted(&v) {
            return Some(0);
        }
        unsafe { v.GetMasterVolumeLevelScalar() }.ok().map(|x| (x * 100.0).round() as u8)
    }

    fn set_volume(&self, v: u8) -> windows::core::Result<()> {
        let speaker = self.speaker()?;
        unsafe {
            speaker.SetMasterVolumeLevelScalar(f32::from(v.min(100)) / 100.0, std::ptr::null())?;
            speaker.SetMute(v == 0, std::ptr::null())
        }
    }
}

fn open(d: &IMMDevice) -> windows::core::Result<(String, IAudioEndpointVolume)> {
    unsafe {
        let raw = d.GetId()?;
        let id = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        Ok((id, d.Activate(CLSCTX_ALL, None)?))
    }
}

/// An unreadable mic counts as live: never claim silence we cannot confirm.
fn is_muted(v: &IAudioEndpointVolume) -> bool {
    unsafe { v.GetMute() }.is_ok_and(|b| b.as_bool())
}

fn press(keys: &[u16]) -> Result<()> {
    let down = send(keys.iter().map(|&k| input(k, false)).collect());
    // Games and Discord poll the keyboard, so a zero-length press can be missed.
    thread::sleep(Duration::from_millis(30));
    let up = send(keys.iter().rev().map(|&k| input(k, true)).collect());
    down.and(up)
}

fn send(inputs: Vec<INPUT>) -> Result<()> {
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() { Ok(()) } else { Err("Windows đã chặn phím này".into()) }
}

fn input(vk: u16, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if matches!(vk, 0x21..=0x28 | 0x2C..=0x2E | 0x5B | 0x6F | 0x90 | 0xB0..=0xB3) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

pub fn alert(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Deck"), MB_ICONERROR) };
}

/// Whether Windows itself is shown in Vietnamese.
pub fn vietnamese() -> bool { unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x2a } }

/// Windows only lets the copy the user just started hand focus to the running one.
pub fn let_others_take_focus() {
    _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

/// Windows Credential Manager: encrypted for this Windows account, so the password is never in a file of ours.
/// Returns (name, user, password) for every entry whose name starts with `prefix`.
pub fn secrets(prefix: &str) -> Vec<(String, String, String)> {
    let (mut count, mut found) = (0, std::ptr::null_mut());
    unsafe {
        if CredEnumerateW(&HSTRING::from(format!("{prefix}*")), None, &mut count, &mut found).is_err() { return vec![]; }
        let list = std::slice::from_raw_parts(found, count as usize).iter().filter_map(|c| {
            let c = &**c;
            let pass = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
            Some((c.TargetName.to_string().ok()?, c.UserName.to_string().ok()?, String::from_utf8(pass).ok()?))
        }).collect();
        CredFree(found.cast());
        list
    }
}

pub fn set_secret(name: &str, user: &str, pass: &str) -> Result<()> {
    let (mut name, mut user) = (HSTRING::from(name).to_vec(), HSTRING::from(user).to_vec());
    name.push(0);
    user.push(0);
    let mut pass = pass.as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        UserName: PWSTR(user.as_mut_ptr()),
        CredentialBlob: pass.as_mut_ptr(),
        CredentialBlobSize: pass.len() as u32,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&c, 0) }.map_err(|e| e.message())
}

pub fn forget_secret(name: &str) -> Result<()> {
    match unsafe { CredDeleteW(&HSTRING::from(name), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => Err(e.message()),
        _ => Ok(()),
    }
}

/// Text from outside, cut to size and without line breaks or control characters.
pub fn one_line(s: &str, max: usize) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(max).collect::<String>().trim().to_owned()
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

fn run_command() -> Result<HSTRING> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(HSTRING::from(format!("\"{}\" --hidden", exe.display())))
}

/// True only when Windows would start this exact copy.
pub fn autostart() -> bool {
    let mut buf = [0u16; 1024];
    let mut bytes = size_of_val(&buf) as u32;
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Deck"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes)) };
    let text = &buf[..(bytes as usize / 2).saturating_sub(1).min(buf.len())];
    read.is_ok() && run_command().is_ok_and(|c| c[..] == *text)
}

pub fn set_autostart(on: bool) -> Result<()> {
    let done = if on {
        let mut text = run_command()?.to_vec();
        text.push(0);
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Deck"), REG_SZ.0, Some(text.as_ptr().cast()), size_of_val(&text[..]) as u32) }
    } else {
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Deck")) } {
            ERROR_FILE_NOT_FOUND => return Ok(()),
            other => other,
        }
    };
    done.ok().map_err(|e| e.message())
}

pub fn media(cmd: &str) -> Option<Cmd> {
    Some(Cmd::Keys(vec![match cmd {
        "next" => 0xB0,
        "prev" => 0xB1,
        "toggle" => 0xB3,
        _ => return None,
    }]))
}

/// "Ctrl + Shift + M" to a command. Names are the browser's `KeyboardEvent.code` without Key/Digit.
pub fn hotkey(text: &str) -> Option<Cmd> {
    let keys = text.split('+').map(|k| vk(k.trim())).collect::<Option<Vec<_>>>()?;
    let (last, mods) = keys.split_last()?;
    let is_mod = |k: &u16| matches!(k, 0x10..=0x12 | 0x5B);
    if is_mod(last) || !mods.iter().all(is_mod) {
        return None;
    }
    // Windows ignores a simulated Win + L.
    Some(if keys == [0x5B, 0x4C] { Cmd::Lock } else { Cmd::Keys(keys) })
}

/// Typed as characters, not keys, so the keyboard layout and Unikey do not change it.
fn type_text(text: &str) -> Result<()> {
    let key = |unit: u16, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    send(text.encode_utf16().flat_map(|u| [key(u, KEYEVENTF_UNICODE), key(u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]).collect())
}

/// Everything in the Start menu, as (name, id).
pub fn apps() -> Result<Vec<(String, String)>> {
    let read = || unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let text = |i: &IShellItem, form| {
            let p = i.GetDisplayName(form)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0.cast()));
            windows::core::Result::Ok(s)
        };
        let mut list = vec![];
        loop {
            let (mut one, mut got) = ([None], 0);
            _ = items.Next(&mut one, Some(&mut got));
            let [Some(i)] = one else { break };
            list.push((text(&i, SIGDN_NORMALDISPLAY)?, text(&i, SIGDN_PARENTRELATIVEPARSING)?));
        }
        list.sort_by_key(|(name, _)| name.to_lowercase());
        windows::core::Result::Ok(list)
    };
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let list = read().map_err(|e| e.message());
    if com.is_ok() { unsafe { CoUninitialize() }; }
    list
}

/// Starts an app and waits for its window. One that is already open is left alone, so a game keeps the screen
/// and a second "record" press does not start OBS twice.
pub fn open_app(app: &str, name: &str) -> Result<()> {
    if !apps()?.iter().any(|(_, id)| id == app) {
        return Err(format!("Không tìm thấy ứng dụng {name}"));
    }
    // shortcut: only ids that end in .exe can be matched to a window; others (Store apps) are always started, and
    // "opened" means the window in front changed. Read each window's AppUserModelID if that proves too loose.
    let exe = app.rsplit('\\').next().filter(|f| f.to_lowercase().ends_with(".exe"));
    if exe.is_some_and(has_window) { return Ok(()); }
    let front = || unsafe { GetForegroundWindow() };
    let before = front();
    let target = HSTRING::from(format!("shell:AppsFolder\\{app}"));
    if unsafe { ShellExecuteW(None, w!("open"), &target, None, None, SW_SHOWNORMAL) }.0 as usize <= 32 {
        return Err(format!("Windows không mở được {name}"));
    }
    for _ in 0..150 {
        thread::sleep(Duration::from_millis(200));
        if exe.map_or_else(|| front() != before && !front().is_invalid(), has_window) {
            thread::sleep(Duration::from_secs(1)); // let it finish loading its hotkeys
            return Ok(());
        }
    }
    Err(format!("{name} chưa mở xong sau 30 giây"))
}

fn has_window(exe: &str) -> bool {
    windows().iter().any(|(e, _)| *e == exe.to_lowercase())
}

/// The program behind a window: its file name in lower case, and its process id.
fn program(w: HWND) -> Option<(String, u32)> {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(w, Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut path, mut len) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len).is_ok();
        _ = CloseHandle(p);
        let path = String::from_utf16_lossy(&path[..len as usize]).to_lowercase();
        ok.then(|| (path.rsplit('\\').next().unwrap_or("").to_owned(), pid))
    }
}

/// Every visible window with a title, front to back: its program and the title.
fn windows() -> Vec<(String, String)> {
    unsafe extern "system" fn look(w: HWND, list: LPARAM) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<(String, String)>) };
        let mut title = [0u16; 200];
        let n = if unsafe { IsWindowVisible(w) }.as_bool() { unsafe { GetWindowTextW(w, &mut title) } } else { 0 };
        if n > 0 && let Some((exe, _)) = program(w) { list.push((exe, String::from_utf16_lossy(&title[..n as usize]))); }
        true.into()
    }
    let mut list = Vec::new();
    _ = unsafe { EnumWindows(Some(look), LPARAM(&raw mut list as isize)) };
    list
}

/// Programs a page can follow, one line each: those with a window now, without Deck and the parts of Windows itself.
pub fn open_programs() -> Vec<(String, String)> {
    // shortcut: every Store app shares applicationframehost.exe, so they cannot be told apart and are left out.
    // Look at the child window's process if someone needs them.
    const SHELL: [&str; 8] = ["deck.exe", "explorer.exe", "applicationframehost.exe", "textinputhost.exe", "searchhost.exe",
        "startmenuexperiencehost.exe", "shellexperiencehost.exe", "lockapp.exe"];
    let mut list: Vec<(String, String)> = Vec::new();
    for (exe, title) in windows() {
        if !SHELL.contains(&exe.as_str()) && !list.iter().any(|l| l.0 == exe) { list.push((exe, one_line(&title, 40))); }
    }
    list
}

/// The program in front. None when that says nothing: no window, Deck itself, or one Windows will not name.
/// `last` is the previous answer, so a program is looked up once and then left alone while it stays in front.
pub fn front(last: &mut Option<(String, u32)>) -> Option<String> {
    let (w, mut pid) = (unsafe { GetForegroundWindow() }, 0);
    unsafe { GetWindowThreadProcessId(w, Some(&mut pid)) };
    if last.as_ref().is_none_or(|l| l.1 != pid) { *last = program(w); }
    last.as_ref().filter(|l| l.1 != std::process::id()).map(|l| l.0.clone())
}

/// How long the processors have been idle and running so far; their use is the change between two looks.
#[derive(Default)]
pub struct Cpu { idle: u64, all: u64 }

impl Cpu {
    fn percent(&mut self) -> windows::core::Result<f64> {
        let (mut idle, mut kernel, mut user) = Default::default();
        // Kernel time includes the idle time.
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }?;
        let n = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        let now = Self { idle: n(idle), all: n(kernel) + n(user) };
        let (idle, all) = (now.idle.saturating_sub(self.idle), now.all.saturating_sub(self.all));
        *self = now;
        Ok(if all == 0 { 0.0 } else { 100.0 * (1.0 - idle as f64 / all as f64) })
    }
}

/// The load of this PC. The first call takes half a second, to have something to compare with.
pub fn load(cpu: &mut Cpu) -> Result<Load> {
    unsafe extern "system" fn add(sum: *mut c_void, file: *mut ENUM_PAGE_FILE_INFORMATION, _: PCWSTR) -> BOOL {
        let (sum, file) = unsafe { (&mut *sum.cast::<(usize, usize)>(), &*file) };
        *sum = (sum.0 + file.TotalInUse, sum.1 + file.TotalSize);
        true.into()
    }
    let read = |cpu: &mut Cpu| {
        if cpu.all == 0 { cpu.percent()?; thread::sleep(Duration::from_millis(500)); }
        let mut mem = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe { GlobalMemoryStatusEx(&mut mem) }?;
        let mut swap = (0usize, 0usize);
        // Fails when there is no page file, which is a swap use of 0.
        _ = unsafe { EnumPageFilesW(Some(add), (&raw mut swap).cast()) };
        let swap = 100.0 * swap.0 as f64 / swap.1.max(1) as f64;
        Ok::<_, windows::core::Error>(Load { cpu: cpu.percent()?.clamp(0.0, 100.0).round(), ram: f64::from(mem.dwMemoryLoad), swap: swap.clamp(0.0, 100.0).round() })
    };
    read(cpu).map_err(|e| format!("Không đọc được số liệu của PC: {e}"))
}

pub const WIN: u16 = 0x5B;

fn vk(name: &str) -> Option<u16> {
    if let [c @ (b'A'..=b'Z' | b'0'..=b'9')] = name.as_bytes() {
        return Some(u16::from(*c));
    }
    let numbered = |prefix: &str, base: u16, range: std::ops::RangeInclusive<u16>| {
        name.strip_prefix(prefix)?.parse().ok().filter(|n| range.contains(n)).map(|n| base + n)
    };
    if let Some(k) = numbered("F", 0x6F, 1..=24).or_else(|| numbered("Numpad", 0x60, 0..=9)) {
        return Some(k);
    }
    Some(match name {
        "Ctrl" => 0x11, "Alt" => 0x12, "Shift" => 0x10, "Win" => 0x5B,
        "Tab" => 0x09, "Enter" | "NumpadEnter" => 0x0D, "Escape" => 0x1B, "Space" => 0x20,
        "Backspace" => 0x08, "Delete" => 0x2E, "Insert" => 0x2D, "Home" => 0x24, "End" => 0x23,
        "PageUp" => 0x21, "PageDown" => 0x22,
        "ArrowLeft" => 0x25, "ArrowUp" => 0x26, "ArrowRight" => 0x27, "ArrowDown" => 0x28,
        "PrintScreen" => 0x2C, "Pause" => 0x13, "CapsLock" => 0x14, "NumLock" => 0x90, "ScrollLock" => 0x91,
        "NumpadMultiply" => 0x6A, "NumpadAdd" => 0x6B, "NumpadSubtract" => 0x6D, "NumpadDecimal" => 0x6E, "NumpadDivide" => 0x6F,
        "`" | "Backquote" => 0xC0, "Minus" => 0xBD, "Equal" => 0xBB, "BracketLeft" => 0xDB, "BracketRight" => 0xDD,
        "Backslash" => 0xDC, "Semicolon" => 0xBA, "Quote" => 0xDE, "Comma" => 0xBC, "Period" => 0xBE, "Slash" => 0xBF,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys() {
        assert_eq!(hotkey("Alt + Tab"), Some(Cmd::Keys(vec![0x12, 0x09])));
        assert_eq!(hotkey("Ctrl + Shift + M"), Some(Cmd::Keys(vec![0x11, 0x10, 0x4D])));
        assert_eq!(hotkey("F24"), Some(Cmd::Keys(vec![0x87])));
        assert_eq!(hotkey("Ctrl + `"), hotkey("Ctrl + Backquote"));
        assert_eq!(hotkey("Win + L"), Some(Cmd::Lock));
        for bad in ["", "Ctrl", "Ctrl +", "A + B", "F25", "F0", "Numpad10", "ctrl + a", "Ctrl + é"] {
            assert_eq!(hotkey(bad), None, "{bad}");
        }
    }
}
