//! The Windows calls of the launcher window. Each unsafe block has a SAFETY
//! comment (CLAUDE.md rule 9).

#![allow(unsafe_code)]

use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

/// In a GUI-subsystem build, prints go to the console that started us, if any.
pub fn attach_parent_console() -> bool {
    // SAFETY: a plain call with a constant; it fails harmlessly when there is
    // no parent console (started by launcherd).
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 }
}

/// Asks Windows to trim this process's working set while the window is hidden
/// behind an app (the lightness budget). Pages come back as they are touched.
pub fn trim_working_set() {
    // SAFETY: GetCurrentProcess returns a pseudo-handle that needs no closing;
    // (usize::MAX, usize::MAX) is the documented "trim as far as possible"
    // request and changes no limits.
    let ok = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
    if ok == 0 {
        eprintln!("The memory of the hidden window was not trimmed.");
    }
}

/// This process's working set and committed memory (private bytes).
pub fn memory() -> Option<(usize, usize)> {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    let mut counters =
        PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
    // SAFETY: the pseudo-handle needs no closing; `counters` is a live, writable
    // struct whose size is passed in `cb`, as the call requires.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    (ok != 0).then_some((counters.WorkingSetSize, counters.PagefileUsage))
}

/// Caps the memory this process may commit (a Job object that holds only this
/// process; Windows closes it when the process ends). Changes nothing else on
/// the system. False if Windows refused.
#[cfg(feature = "shell-packs")]
pub fn cap_memory(bytes: usize) -> bool {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    // SAFETY: no security attributes and no name (both may be null): a new,
    // unnamed job. The handle is kept open on purpose until the process ends.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return false;
    }
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
    limits.ProcessMemoryLimit = bytes;
    let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
    // SAFETY: `job` is the valid handle created above; `limits` is a live
    // struct of the type the information class names, with its size.
    let set =
        unsafe { SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size) };
    // SAFETY: both handles are valid (ours, and the current-process pseudo-handle).
    set != 0 && unsafe { AssignProcessToJobObject(job, GetCurrentProcess()) } != 0
}
