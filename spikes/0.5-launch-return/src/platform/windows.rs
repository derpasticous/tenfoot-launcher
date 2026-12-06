//! Windows version of the launch-and-return test (plan §4.3, S28).
//!
//! - Apps run in a job object that ends the whole tree when it is closed.
//! - The home window lives in a separate process, as the launcher UI will, so
//!   the cross-process foreground rules are exercised for real.
//! - Return follows the plan's ladder: let home raise itself, raise it directly,
//!   minimize the intruder, close the intruder.
#![allow(unsafe_code)] // Win32 calls on handles this module owns or just received from Windows.

use super::{AppWindow, Desktop, EndOutcome, Ending, RaiseStep};
use phase0_common::win::{WindowSpec, create_window, pump_messages, rgb, run_message_loop, wide};
use std::os::windows::io::AsRawHandle;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DrawTextW, EndPaint, PAINTSTRUCT, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows_sys::Win32::System::Console::GetConsoleWindow;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, DefWindowProcW, DestroyWindow, EnumWindows, FindWindowW, GetClassNameW, GetClientRect,
    GetForegroundWindow, GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindow,
    IsWindowVisible, PostMessageW, PostQuitMessage, RegisterWindowMessageW, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE,
    SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow, WM_CLOSE, WM_DESTROY, WM_PAINT,
    WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

const HOME_CLASS: &str = "Phase0SpikeHome";
const RAISE_MESSAGE: &str = "Phase0SpikeRaiseHome";
/// STATUS_ACCESS_VIOLATION, the exit code of a typical crash.
const CRASH_EXIT_CODE: u32 = 0xC000_0005;
/// Window classes the ladder never minimizes or closes (plan §3.5 rule 2).
const PROTECTED_CLASSES: [&str; 4] =
    ["Shell_TrayWnd", "TaskManagerWindow", "CASCADIA_HOSTING_WINDOW_CLASS", "ConsoleWindowClass"];

static RAISE_ID: AtomicU32 = AtomicU32::new(0);

fn raise_message_id() -> u32 {
    let cached = RAISE_ID.load(Ordering::Relaxed);
    if cached != 0 {
        return cached;
    }
    let name = wide(RAISE_MESSAGE);
    // SAFETY: `name` is a live NUL-terminated buffer.
    let id = unsafe { RegisterWindowMessageW(name.as_ptr()) };
    RAISE_ID.store(id, Ordering::Relaxed);
    id
}

pub struct WindowsDesktop {
    home: Option<Child>,
    home_hwnd: HWND,
    app: Option<Child>,
    job: HANDLE,
    before_launch: Vec<HWND>,
    /// The app's first window, and whether its process is inside the job.
    app_hwnd: HWND,
    app_in_tree: bool,
}

impl WindowsDesktop {
    pub fn new() -> Result<WindowsDesktop, String> {
        Ok(WindowsDesktop {
            home: None,
            home_hwnd: std::ptr::null_mut(),
            app: None,
            job: std::ptr::null_mut(),
            before_launch: Vec::new(),
            app_hwnd: std::ptr::null_mut(),
            app_in_tree: false,
        })
    }

    fn job_process_count(&self) -> u32 {
        if self.job.is_null() {
            return 0;
        }
        // SAFETY: plain-data struct, filled by Windows for a job handle we own.
        unsafe {
            let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            let ok = QueryInformationJobObject(
                self.job,
                JobObjectBasicAccountingInformation,
                (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                std::ptr::null_mut(),
            );
            if ok == 0 { 0 } else { info.ActiveProcesses }
        }
    }

    fn window_in_job(&self, hwnd: HWND) -> bool {
        if self.job.is_null() {
            return false;
        }
        let pid = window_pid(hwnd);
        // SAFETY: the process handle is opened and closed here.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return false;
            }
            let mut result = 0;
            IsProcessInJob(process, self.job, &mut result);
            CloseHandle(process);
            result != 0
        }
    }

    /// The app's visible windows: those of its process tree, plus its first
    /// window when that one belongs to a process outside the tree (Store apps,
    /// shortcuts that hand over to a running program).
    fn app_windows(&self) -> Vec<HWND> {
        let mut list: Vec<HWND> = top_level_windows().into_iter().filter(|&h| self.window_in_job(h)).collect();
        if self.outside_window_alive() && !list.contains(&self.app_hwnd) {
            list.push(self.app_hwnd);
        }
        list
    }

    fn outside_window_alive(&self) -> bool {
        !self.app_in_tree && !self.app_hwnd.is_null() && window_alive(self.app_hwnd)
    }

    fn terminate_outside_window_process(&self) {
        if !self.outside_window_alive() {
            return;
        }
        let pid = window_pid(self.app_hwnd);
        // SAFETY: the handle is opened and closed here.
        unsafe {
            let process = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !process.is_null() {
                TerminateProcess(process, 1);
                CloseHandle(process);
            }
        }
    }

    fn remember_window(&mut self, hwnd: HWND, in_tree: bool) -> AppWindow {
        self.app_hwnd = hwnd;
        self.app_in_tree = in_tree;
        AppWindow { in_tree, title: window_title(hwnd) }
    }

    fn foreground_is_app(&self) -> bool {
        // SAFETY: no arguments.
        let fg = unsafe { GetForegroundWindow() };
        !fg.is_null() && self.app_windows().contains(&fg)
    }

    fn close_job(&mut self) {
        if !self.job.is_null() {
            // SAFETY: job handle owned by self; closing it ends anything left (KILL_ON_JOB_CLOSE).
            unsafe { CloseHandle(self.job) };
            self.job = std::ptr::null_mut();
        }
        if let Some(mut child) = self.app.take() {
            let _ = child.try_wait();
        }
        self.app_hwnd = std::ptr::null_mut();
        self.app_in_tree = false;
    }

    fn wait_until_gone(&mut self, grace: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < grace {
            if self.job_process_count() == 0 && !self.outside_window_alive() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.job_process_count() == 0 && !self.outside_window_alive()
    }

    fn foreground_is_home(&self) -> bool {
        // SAFETY: no arguments.
        let fg = unsafe { GetForegroundWindow() };
        !fg.is_null() && fg == self.home_hwnd
    }

    fn wait_for_home_in_front(&self, until: Instant, step_budget: Duration) -> bool {
        let step_end = (Instant::now() + step_budget).min(until);
        while Instant::now() < step_end {
            pump_messages();
            if self.foreground_is_home() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.foreground_is_home()
    }

    fn ask_home_to_raise(&self) {
        let pid = window_pid(self.home_hwnd);
        // SAFETY: the home handle came from FindWindowW; posting to a dead window fails harmlessly.
        unsafe {
            ShowWindow(self.home_hwnd, SW_SHOWNORMAL);
            AllowSetForegroundWindow(pid);
            PostMessageW(self.home_hwnd, raise_message_id(), 0, 0);
        }
    }
}

impl Desktop for WindowsDesktop {
    fn start_home(&mut self) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let child =
            Command::new(exe).arg("--home").spawn().map_err(|e| format!("could not start the home window: {e}"))?;
        self.home = Some(child);
        let class = wide(HOME_CLASS);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            // SAFETY: `class` is a live NUL-terminated buffer.
            let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
            if !hwnd.is_null() {
                self.home_hwnd = hwnd;
                self.ask_home_to_raise();
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("the home window did not appear within 10 seconds".into())
    }

    fn launch(&mut self, command: &[String]) -> Result<(), String> {
        let (program, args) = command.split_first().ok_or("empty command")?;
        self.before_launch = top_level_windows();
        // SAFETY: creates and configures a job object owned by self.
        let job = unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err("CreateJobObjectW failed".into());
            }
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            job
        };
        self.job = job;
        let child = Command::new(program).args(args).spawn().map_err(|e| format!("could not start {program}: {e}"))?;
        // SAFETY: the child's process handle stays valid while `child` lives.
        // There is a short window between spawn and assignment; the results
        // file records windows that appear outside the job, which shows it.
        unsafe { AssignProcessToJobObject(self.job, child.as_raw_handle() as HANDLE) };
        self.app = Some(child);
        Ok(())
    }

    fn wait_for_app_window(&mut self, timeout: Duration) -> Option<AppWindow> {
        let start = Instant::now();
        let mut outside: Option<HWND> = None;
        while start.elapsed() < timeout {
            for hwnd in top_level_windows() {
                if hwnd == self.home_hwnd || self.before_launch.contains(&hwnd) || is_protected(hwnd) {
                    continue;
                }
                if self.window_in_job(hwnd) {
                    return Some(self.remember_window(hwnd, true));
                }
                outside.get_or_insert(hwnd);
            }
            // A new window outside the tree counts at once if everything we
            // started has already exited (a hand-over), otherwise only if
            // nothing in the tree shows up within five seconds.
            if let Some(hwnd) = outside
                && (self.job_process_count() == 0 || start.elapsed() > Duration::from_secs(5))
            {
                return Some(self.remember_window(hwnd, false));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        outside.map(|hwnd| self.remember_window(hwnd, false))
    }

    fn background_app(&mut self) {
        for hwnd in self.app_windows() {
            // SAFETY: minimizing the app's own windows.
            unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
        }
    }

    fn resume_app(&mut self, deadline: Duration) -> bool {
        let until = Instant::now() + deadline;
        let Some(&target) = self.app_windows().first() else { return false };
        // SAFETY: restoring and raising the app's own window.
        unsafe {
            ShowWindow(target, SW_RESTORE);
            AllowSetForegroundWindow(window_pid(target));
            SetForegroundWindow(target);
        }
        while Instant::now() < until {
            pump_messages();
            if self.foreground_is_app() {
                self.hide_home();
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        // Fallback: take the home window out of the way, then try once more.
        self.hide_home();
        // SAFETY: as above.
        unsafe { SetForegroundWindow(target) };
        std::thread::sleep(Duration::from_millis(200));
        self.foreground_is_app()
    }

    fn hide_home(&mut self) {
        // SAFETY: hiding a window handle we found; harmless if it is gone.
        unsafe { ShowWindow(self.home_hwnd, SW_HIDE) };
    }

    fn end_app(&mut self, how: Ending, grace: Duration) -> EndOutcome {
        let mut forced = false;
        match how {
            Ending::Close | Ending::Background => {
                for hwnd in self.app_windows() {
                    // SAFETY: posting WM_CLOSE to a window of the app's own tree.
                    unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
                }
            }
            Ending::Crash => {
                if let Some(child) = &self.app {
                    // SAFETY: the child's handle is valid while `child` lives.
                    unsafe { TerminateProcess(child.as_raw_handle() as HANDLE, CRASH_EXIT_CODE) };
                }
            }
            Ending::Kill => {
                // SAFETY: job handle owned by self.
                unsafe { TerminateJobObject(self.job, 1) };
                self.terminate_outside_window_process();
                forced = true;
            }
        }
        if !self.wait_until_gone(grace) {
            // SAFETY: as above.
            unsafe { TerminateJobObject(self.job, 1) };
            self.terminate_outside_window_process();
            forced = true;
            self.wait_until_gone(Duration::from_secs(2));
        }
        let leftover = top_level_windows()
            .into_iter()
            .any(|h| h != self.home_hwnd && !self.before_launch.contains(&h) && !is_protected(h));
        self.close_job();
        EndOutcome { forced, leftover }
    }

    fn return_home(&mut self, deadline: Duration) -> RaiseStep {
        let until = Instant::now() + deadline;
        self.ask_home_to_raise();
        if self.wait_for_home_in_front(until, Duration::from_millis(600)) {
            return RaiseStep::HomeRaisedItself;
        }
        // SAFETY: raising a window handle we found.
        unsafe { SetForegroundWindow(self.home_hwnd) };
        if self.wait_for_home_in_front(until, Duration::from_millis(400)) {
            return RaiseStep::DaemonRaised;
        }
        // SAFETY: no arguments.
        let intruder = unsafe { GetForegroundWindow() };
        if intruder.is_null() || intruder == self.home_hwnd || is_protected(intruder) {
            return if self.wait_for_home_in_front(until, deadline) {
                RaiseStep::DaemonRaised
            } else {
                RaiseStep::Failed
            };
        }
        // SAFETY: minimizing the window in front, which is not protected.
        unsafe { ShowWindow(intruder, SW_MINIMIZE) };
        self.ask_home_to_raise();
        if self.wait_for_home_in_front(until, Duration::from_millis(500)) {
            return RaiseStep::MinimizedIntruder;
        }
        // SAFETY: asking the same unprotected window to close.
        unsafe { PostMessageW(intruder, WM_CLOSE, 0, 0) };
        self.ask_home_to_raise();
        if self.wait_for_home_in_front(until, deadline) {
            return RaiseStep::ClosedIntruder;
        }
        RaiseStep::Failed
    }

    fn stop_home(&mut self) {
        if let Some(mut child) = self.home.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for WindowsDesktop {
    fn drop(&mut self) {
        self.close_job();
        self.stop_home();
    }
}

fn window_alive(hwnd: HWND) -> bool {
    // SAFETY: IsWindow accepts any value and only reports whether it is a window.
    unsafe { IsWindow(hwnd) != 0 }
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: writes the process id into `pid`.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

fn window_title(hwnd: HWND) -> String {
    // SAFETY: the buffer is sized from GetWindowTextLengthW plus the terminator.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..got.max(0) as usize])
    }
}

fn window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: fixed buffer with its length passed.
    let got = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..got.max(0) as usize])
}

fn is_protected(hwnd: HWND) -> bool {
    // SAFETY: no arguments.
    let console = unsafe { GetConsoleWindow() };
    hwnd == console || PROTECTED_CLASSES.contains(&window_class(hwnd).as_str())
}

/// Visible top-level windows that have a title.
fn top_level_windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: lparam is the &mut Vec passed below, alive for the whole EnumWindows call.
        unsafe {
            let list = &mut *(lparam as *mut Vec<HWND>);
            if IsWindowVisible(hwnd) != 0 && GetWindowTextLengthW(hwnd) > 0 {
                list.push(hwnd);
            }
        }
        1
    }
    let mut list: Vec<HWND> = Vec::new();
    // SAFETY: the callback only touches `list`, which outlives the call.
    unsafe { EnumWindows(Some(collect), &mut list as *mut Vec<HWND> as LPARAM) };
    list
}

// ---------------------------------------------------------------------------
// The stand-in home window (`--home`) and the dummy app (`--dummy-app`).

unsafe extern "system" fn home_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: standard window procedure; only uses the handle Windows passed in.
    unsafe {
        if msg == raise_message_id() {
            ShowWindow(hwnd, SW_SHOWNORMAL);
            SetForegroundWindow(hwnd);
            return 0;
        }
        match msg {
            WM_PAINT => {
                paint_text(
                    hwnd,
                    "Phase 0 home window (spike 0.5)\nThis stands in for the launcher.",
                    rgb(0xf2, 0xf5, 0xf0),
                );
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe extern "system" fn dummy_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: standard window procedure; only uses the handle Windows passed in.
    unsafe {
        match msg {
            WM_PAINT => {
                paint_text(hwnd, "Dummy app (spike 0.5)", rgb(0x20, 0x20, 0x20));
                0
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// Draws one line of centred text (the first line of `text`).
unsafe fn paint_text(hwnd: HWND, text: &str, colour: u32) {
    // SAFETY: called from WM_PAINT with the window's own handle.
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rect);
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, colour);
        let first = text.lines().next().unwrap_or("");
        let mut w: Vec<u16> = first.encode_utf16().collect();
        DrawTextW(hdc, w.as_mut_ptr(), w.len() as i32, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        EndPaint(hwnd, &ps);
    }
}

/// Runs the stand-in home window until it is closed or killed.
pub fn home_main() {
    raise_message_id();
    // SAFETY: no arguments.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let hwnd = create_window(&WindowSpec {
        class: HOME_CLASS,
        title: "Phase 0 home",
        style: WS_POPUP | WS_VISIBLE,
        ex_style: WS_EX_APPWINDOW,
        x: 0,
        y: 0,
        width: w,
        height: h,
        background: rgb(0x14, 0x4d, 0x3a),
        parent: std::ptr::null_mut(),
        proc: Some(home_proc),
    });
    if hwnd.is_null() {
        eprintln!("could not create the home window");
        return;
    }
    // SAFETY: our own new window.
    unsafe { SetForegroundWindow(hwnd) };
    run_message_loop();
}

/// Runs a plain window that behaves like a well-mannered app.
pub fn dummy_app_main() {
    let hwnd = create_window(&WindowSpec {
        class: "Phase0SpikeDummyApp",
        title: "Phase 0 dummy app",
        style: WS_OVERLAPPEDWINDOW | WS_VISIBLE,
        ex_style: 0,
        x: 100,
        y: 100,
        width: 900,
        height: 600,
        background: rgb(0xe8, 0xe4, 0xd8),
        parent: std::ptr::null_mut(),
        proc: Some(dummy_proc),
    });
    if hwnd.is_null() {
        eprintln!("could not create the dummy app window");
        return;
    }
    // SAFETY: our own new window.
    unsafe { SetForegroundWindow(hwnd) };
    run_message_loop();
}
