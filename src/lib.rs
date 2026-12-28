// SPDX-License-Identifier: GPL-3.0-or-later
//! chrt — show or change the real-time scheduling attributes of a
//! process.
//!
//! Faithful port of util-linux `chrt(1)` semantics over the Linux
//! scheduler syscalls:
//!
//! - `sched_getattr`/`sched_setattr` (with `sched_setscheduler`
//!   fallback path for policies without runtime parameters)
//! - policies: other(0), fifo(1), rr(2), batch(3), idle(5), deadline(6)
//! - `-p` takes the pid from the *last* argv element; remaining
//!   operands are `<priority> [ignored...]` for set mode or a single
//!   query operand
//! - `-T`/`-P`/`-D` deadline runtime/deadline/period in nanoseconds
//! - `-R` reset-on-fork, `-a` all threads via `/proc/<pid>/task`
//! - no `-p` → set self then `execvp` the command

#![warn(missing_docs)]

use std::ffi::CString;
use std::io;

/// Linux scheduling policy numbers (`SCHED_*`).
pub mod policy {
    /// `SCHED_OTHER` — normal timesharing.
    pub const OTHER: i32 = 0;
    /// `SCHED_FIFO` — first-in-first-out real-time.
    pub const FIFO: i32 = 1;
    /// `SCHED_RR` — round-robin real-time (default policy for chrt).
    pub const RR: i32 = 2;
    /// `SCHED_BATCH` — batch scheduling.
    pub const BATCH: i32 = 3;
    /// `SCHED_IDLE` — idle scheduling.
    pub const IDLE: i32 = 5;
    /// `SCHED_DEADLINE` — deadline scheduling.
    pub const DEADLINE: i32 = 6;
    /// `SCHED_RESET_ON_FORK` policy flag (sched_setscheduler path).
    pub const RESET_ON_FORK: i32 = 0x4000_0000u32 as i32;
}

/// `sched_attr` flags (`SCHED_FLAG_*`).
pub mod sched_flag {
    /// `SCHED_FLAG_RESET_ON_FORK` (sched_setattr path).
    pub const RESET_ON_FORK: u64 = 0x01;
    /// `SCHED_FLAG_UTIL_CLAMP_MIN` — accepted but unused here.
    pub const UTIL_CLAMP_MIN: u64 = 0x02;
    /// `SCHED_FLAG_UTIL_CLAMP_MAX` — accepted but unused here.
    pub const UTIL_CLAMP_MAX: u64 = 0x04;
    /// `SCHED_FLAG_KEEP_POLICY` — accepted but unused here.
    pub const KEEP_POLICY: u64 = 0x08;
    /// `SCHED_FLAG_KEEP_PARAMS` — accepted but unused here.
    pub const KEEP_PARAMS: u64 = 0x10;
}

/// Kernel `struct sched_attr` (56 bytes on all current kernels).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SchedAttr {
    /// Structure size — must be `size_of::<SchedAttr>()`.
    pub size: u32,
    /// `SCHED_*` policy.
    pub sched_policy: u32,
    /// `SCHED_FLAG_*` bits.
    pub sched_flags: u64,
    /// Nice value (SCHED_NORMAL/SCHED_BATCH).
    pub sched_nice: i32,
    /// Priority (SCHED_FIFO/SCHED_RR).
    pub sched_priority: u32,
    /// Runtime for SCHED_DEADLINE.
    pub sched_runtime: u64,
    /// Deadline for SCHED_DEADLINE.
    pub sched_deadline: u64,
    /// Period for SCHED_DEADLINE.
    pub sched_period: u64,
    /// Schedutil min — unused.
    pub sched_util_min: u32,
    /// Schedutil max — unused.
    pub sched_util_max: u32,
}

impl SchedAttr {
    /// A zeroed attribute block with the correct `size` field.
    pub fn new() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as u32,
            ..Self::default()
        }
    }
}

const SYS_SCHED_SETSCHEDULER: libc::c_long = 144;
const SYS_SCHED_GETSCHEDULER: libc::c_long = 145;
const SYS_SCHED_GETPRIORITY_MAX: libc::c_long = 146;
const SYS_SCHED_GETPRIORITY_MIN: libc::c_long = 147;
const SYS_SCHED_SETATTR: libc::c_long = 314;
const SYS_SCHED_GETATTR: libc::c_long = 315;

/// `sched_getattr(2)` wrapper. Returns the raw errno on failure.
pub fn sched_getattr(pid: i32) -> Result<SchedAttr, i32> {
    let mut attr = SchedAttr::new();
    // SAFETY: `attr` is a valid, correctly-sized sched_attr.
    let rc = unsafe {
        libc::syscall(
            SYS_SCHED_GETATTR,
            pid,
            &mut attr as *mut SchedAttr,
            std::mem::size_of::<SchedAttr>(),
            0u32,
        )
    };
    if rc == 0 {
        Ok(attr)
    } else {
        Err(io::Error::last_os_error().raw_os_error().unwrap_or(0))
    }
}

/// `sched_setattr(2)` wrapper. Returns the raw errno on failure.
pub fn sched_setattr(pid: i32, attr: &SchedAttr) -> Result<(), i32> {
    // SAFETY: `attr` points to a valid sched_attr.
    let rc = unsafe { libc::syscall(SYS_SCHED_SETATTR, pid, attr as *const SchedAttr, 0u32) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error().raw_os_error().unwrap_or(0))
    }
}

/// `sched_getscheduler(2)` fallback: returns the policy or -1.
pub fn sched_getscheduler(pid: i32) -> i32 {
    // SAFETY: plain syscall.
    unsafe { libc::syscall(SYS_SCHED_GETSCHEDULER, pid) as i32 }
}

/// `sched_getparam(2)` fallback: writes the priority.
pub fn sched_getparam(pid: i32) -> Result<i32, i32> {
    let mut sp: libc::sched_param = unsafe { std::mem::zeroed() };
    // SAFETY: `sp` is a valid sched_param.
    let rc = unsafe { libc::syscall(143, pid, &mut sp as *mut libc::sched_param) };
    if rc == 0 {
        Ok(sp.sched_priority)
    } else {
        Err(io::Error::last_os_error().raw_os_error().unwrap_or(0))
    }
}

/// `sched_setscheduler(2)` path used for policies without runtime
/// parameters (mirrors the reference's musl workaround).
pub fn sched_setscheduler(pid: i32, pol: i32, priority: i32) -> Result<(), i32> {
    let mut sp = libc::sched_param {
        sched_priority: priority,
    };
    // SAFETY: `sp` is a valid sched_param.
    let rc = unsafe {
        libc::syscall(
            SYS_SCHED_SETSCHEDULER,
            pid,
            pol,
            &mut sp as *mut libc::sched_param,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error().raw_os_error().unwrap_or(0))
    }
}

/// `sched_get_priority_max(2)`.
pub fn priority_max(pol: i32) -> i32 {
    // SAFETY: plain syscall.
    unsafe { libc::syscall(SYS_SCHED_GETPRIORITY_MAX, pol) as i32 }
}

/// `sched_get_priority_min(2)`.
pub fn priority_min(pol: i32) -> i32 {
    // SAFETY: plain syscall.
    unsafe { libc::syscall(SYS_SCHED_GETPRIORITY_MIN, pol) as i32 }
}

/// Current nice value for `pid` (`getpriority(PRIO_PROCESS)`).
pub fn get_nice(pid: i32) -> i32 {
    // SAFETY: getpriority is a plain libc call; errno must be cleared
    // by the caller semantics — a return of -1 is ambiguous, matching
    // the reference which passes it through unvalidated.
    unsafe { libc::getpriority(libc::PRIO_PROCESS, pid as u32) }
}

/// Policy display name, masking `SCHED_RESET_ON_FORK`.
pub fn policy_name(pol: i32) -> &'static str {
    match pol & !policy::RESET_ON_FORK {
        policy::OTHER => "SCHED_OTHER",
        policy::FIFO => "SCHED_FIFO",
        policy::IDLE => "SCHED_IDLE",
        policy::RR => "SCHED_RR",
        policy::BATCH => "SCHED_BATCH",
        policy::DEADLINE => "SCHED_DEADLINE",
        _ => "unknown",
    }
}

/// Whether the policy supports a custom runtime/slice parameter
/// (`SCHED_OTHER` or `SCHED_BATCH`).
pub fn supports_custom_slice(pol: i32) -> bool {
    pol == policy::BATCH || pol == policy::OTHER
}

/// Whether the policy supports runtime/deadline/period parameters.
pub fn supports_runtime_param(pol: i32) -> bool {
    pol == policy::DEADLINE || supports_custom_slice(pol)
}

/// List of tids under `/proc/<pid>/task` (empty on error).
pub fn task_ids(pid: i32) -> Vec<i32> {
    let mut out = Vec::new();
    let dir = format!("/proc/{pid}/task");
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return out,
    };
    for e in entries.flatten() {
        if let Ok(t) = e.file_name().to_string_lossy().parse::<i32>() {
            out.push(t);
        }
    }
    out.sort_unstable();
    out
}

/// Bare strerror without Rust's "(os error N)" suffix.
pub fn errno_str(e: i32) -> String {
    let s = io::Error::from_raw_os_error(e).to_string();
    s.find(" (os error ")
        .map(|p| s[..p].to_string())
        .unwrap_or(s)
}

/// `strtos32_or_err` equivalent: base-10 signed parse. `Err(e)`
/// carries EINVAL for malformed input or ERANGE for out-of-i32-range
/// values, matching the reference's errno suffix behaviour.
pub fn parse_i32(s: &str) -> Result<i32, i32> {
    // strtol base 10: leading whitespace and sign allowed, trailing
    // junk rejected.
    let t = s.trim_start();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(22); // EINVAL
    }
    let v: i128 = match digits.parse::<i128>() {
        Ok(v) => v,
        Err(_) => return Err(34), // ERANGE
    };
    let v = if neg { -v } else { v };
    if v < i32::MIN as i128 || v > i32::MAX as i128 {
        return Err(34);
    }
    Ok(v as i32)
}

/// `strtou64_or_err` equivalent: unsigned decimal parse accepting an
/// optional sign (`-0` is 0, any other negative is ERANGE, `+` ok).
/// Leading whitespace allowed; trailing junk is EINVAL.
pub fn parse_u64(s: &str) -> Result<u64, i32> {
    let t = s.trim_start();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(22); // EINVAL
    }
    let v: i128 = match digits.parse::<i128>() {
        Ok(v) => v,
        Err(_) => return Err(34),
    };
    let v = if neg { -v } else { v };
    if v < 0 || v > u64::MAX as i128 {
        return Err(34);
    }
    Ok(v as u64)
}

/// Scheduling parameters for a set operation.
#[derive(Clone, Copy, Default)]
pub struct SetParams {
    /// `SCHED_*` policy.
    pub pol: i32,
    /// Priority within the policy.
    pub priority: i32,
    /// Runtime for SCHED_DEADLINE / custom slice.
    pub runtime: u64,
    /// Deadline for SCHED_DEADLINE.
    pub deadline: u64,
    /// Period for SCHED_DEADLINE.
    pub period: u64,
    /// Request the reset-on-fork flag.
    pub reset_on_fork: bool,
}

/// Set scheduling for one tid/pid. Mirrors `set_sched_one`: policies
/// without runtime params go through `sched_setscheduler` (with the
/// `SCHED_RESET_ON_FORK` policy bit); the rest use `sched_setattr`.
pub fn set_one(p: &SetParams, pid: i32) -> Result<(), i32> {
    if !supports_runtime_param(p.pol) {
        let pol = if p.reset_on_fork {
            p.pol | policy::RESET_ON_FORK
        } else {
            p.pol
        };
        return sched_setscheduler(pid, pol, p.priority);
    }
    let mut sa = SchedAttr::new();
    sa.sched_nice = get_nice(pid);
    sa.sched_policy = p.pol as u32;
    sa.sched_priority = p.priority as u32;
    sa.sched_runtime = p.runtime;
    sa.sched_deadline = p.deadline;
    sa.sched_period = p.period;
    if p.reset_on_fork {
        sa.sched_flags |= sched_flag::RESET_ON_FORK;
    }
    sched_setattr(pid, &sa)
}

/// Apply the set to `pid`, or to every tid when `all_tasks`.
/// On the first failure prints the reference diagnostic and returns
/// the errno (caller exits 1). Returns 0 on success.
pub fn set_sched(p: &SetParams, all_tasks: bool, pid: i32) -> i32 {
    if all_tasks {
        let tids = task_ids(pid);
        if tids.is_empty() {
            // The reference errors when /proc can't be read; an empty
            // but readable task dir still iterates zero times.
            if std::path::Path::new(&format!("/proc/{pid}/task")).is_dir() {
                return 0;
            }
            eprintln!("chrt: cannot obtain the list of tasks");
            return 1;
        }
        for tid in tids {
            if let Err(e) = set_one(p, tid) {
                eprintln!("chrt: failed to set tid {tid}'s policy: {}", errno_str(e));
                return 1;
            }
        }
        0
    } else {
        match set_one(p, pid) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("chrt: failed to set pid {pid}'s policy: {}", errno_str(e));
                1
            }
        }
    }
}

/// Print the three/four-line policy report for one pid, like
/// `show_sched_pid_info`. `pid == 0` displays as `getpid()`.
/// `altered` selects "new" vs "current" wording.
pub fn show_pid_info(pid: i32, altered: bool) -> i32 {
    let shown = if pid == 0 { self_pid() } else { pid };
    match sched_getattr(shown) {
        Ok(attr) => {
            print_info(shown, &attr, altered);
            0
        }
        Err(38) => show_pid_info_fallback(shown, altered), // ENOSYS
        Err(e) => {
            eprintln!("chrt: failed to get pid {shown}'s policy: {}", errno_str(e));
            1
        }
    }
}

fn show_pid_info_fallback(pid: i32, altered: bool) -> i32 {
    let pol = sched_getscheduler(pid);
    if pol < 0 {
        let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
        eprintln!("chrt: failed to get pid {pid}'s policy: {}", errno_str(e));
        return 1;
    }
    let prio = match sched_getparam(pid) {
        Ok(p) => p,
        Err(e) => {
            eprintln!(
                "chrt: failed to get pid {pid}'s attributes: {}",
                errno_str(e)
            );
            return 1;
        }
    };
    let mut attr = SchedAttr::new();
    attr.sched_policy = pol as u32;
    attr.sched_priority = prio as u32;
    if pol & policy::RESET_ON_FORK != 0 {
        attr.sched_flags |= sched_flag::RESET_ON_FORK;
    }
    print_info(pid, &attr, altered);
    0
}

fn print_info(pid: i32, attr: &SchedAttr, altered: bool) {
    let word = if altered { "new" } else { "current" };
    let pol = attr.sched_policy as i32;
    let reset_on_fork = attr.sched_flags & sched_flag::RESET_ON_FORK != 0;
    print!("pid {pid}'s {word} scheduling policy: {}", policy_name(pol));
    if reset_on_fork {
        print!("|SCHED_RESET_ON_FORK");
    }
    println!();
    println!(
        "pid {pid}'s {word} scheduling priority: {}",
        attr.sched_priority
    );
    if attr.sched_runtime != 0 && supports_custom_slice(pol & !policy::RESET_ON_FORK) {
        println!(
            "pid {pid}'s {word} runtime parameter: {}",
            attr.sched_runtime
        );
    }
    if pol & !policy::RESET_ON_FORK == policy::DEADLINE {
        println!(
            "pid {pid}'s {word} runtime/deadline/period parameters: {}/{}/{}",
            attr.sched_runtime, attr.sched_deadline, attr.sched_period
        );
    }
}

/// Print the `-m` min/max table.
pub fn show_min_max() {
    for pol in [
        policy::OTHER,
        policy::FIFO,
        policy::RR,
        policy::BATCH,
        policy::IDLE,
        policy::DEADLINE,
    ] {
        let max = priority_max(pol);
        let min = priority_min(pol);
        if max >= 0 && min >= 0 {
            println!("{} min/max priority\t: {min}/{max}", policy_name(pol));
        } else {
            println!("{} not supported?", policy_name(pol));
        }
    }
}

/// `getpid()` wrapper.
pub fn self_pid() -> i32 {
    unsafe { libc::getpid() }
}

/// execvp wrapper for command mode. Returns 127-style exit code on
/// failure after printing the reference diagnostic.
pub fn exec_command(args: &[String]) -> i32 {
    let prog = match CString::new(args[0].as_str()) {
        Ok(c) => c,
        Err(_) => {
            eprintln!("chrt: failed to execute {}: Invalid argument", args[0]);
            return 127;
        }
    };
    let mut cargs: Vec<CString> = Vec::with_capacity(args.len());
    for a in args {
        match CString::new(a.as_str()) {
            Ok(c) => cargs.push(c),
            Err(_) => {
                eprintln!("chrt: failed to execute {}: Invalid argument", args[0]);
                return 127;
            }
        }
    }
    let mut argv: Vec<*const libc::c_char> = cargs.iter().map(|c| c.as_ptr()).collect();
    argv.push(std::ptr::null());
    unsafe {
        libc::execvp(prog.as_ptr(), argv.as_ptr());
    }
    let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
    eprintln!("chrt: failed to execute {}: {}", args[0], errno_str(e));
    127
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sched_attr_size_is_56() {
        assert_eq!(std::mem::size_of::<SchedAttr>(), 56);
        assert_eq!(SchedAttr::new().size, 56);
    }

    #[test]
    fn policy_names() {
        assert_eq!(policy_name(policy::OTHER), "SCHED_OTHER");
        assert_eq!(policy_name(policy::FIFO), "SCHED_FIFO");
        assert_eq!(policy_name(policy::RR), "SCHED_RR");
        assert_eq!(policy_name(policy::BATCH), "SCHED_BATCH");
        assert_eq!(policy_name(policy::IDLE), "SCHED_IDLE");
        assert_eq!(policy_name(policy::DEADLINE), "SCHED_DEADLINE");
        assert_eq!(
            policy_name(policy::OTHER | policy::RESET_ON_FORK),
            "SCHED_OTHER"
        );
        assert_eq!(policy_name(42), "unknown");
    }

    #[test]
    fn runtime_param_support() {
        assert!(supports_runtime_param(policy::OTHER));
        assert!(supports_runtime_param(policy::BATCH));
        assert!(supports_runtime_param(policy::DEADLINE));
        assert!(!supports_runtime_param(policy::FIFO));
        assert!(!supports_runtime_param(policy::RR));
        assert!(!supports_runtime_param(policy::IDLE));
        assert!(supports_custom_slice(policy::OTHER));
        assert!(!supports_custom_slice(policy::DEADLINE));
    }

    #[test]
    fn parse_i32_decimal() {
        assert_eq!(parse_i32("0"), Ok(0));
        assert_eq!(parse_i32("010"), Ok(10));
        assert_eq!(parse_i32("08"), Ok(8));
        assert_eq!(parse_i32("+5"), Ok(5));
        assert_eq!(parse_i32("-3"), Ok(-3));
        assert_eq!(parse_i32("2147483647"), Ok(i32::MAX));
        assert_eq!(parse_i32("2147483648"), Err(34));
        assert_eq!(parse_i32("-2147483649"), Err(34));
        assert_eq!(parse_i32("12a"), Err(22));
        assert_eq!(parse_i32(""), Err(22));
        assert_eq!(parse_i32(" 5"), Ok(5));
        assert_eq!(parse_i32("5 "), Err(22));
    }

    #[test]
    fn parse_u64_rules() {
        assert_eq!(parse_u64("0"), Ok(0));
        assert_eq!(parse_u64("010"), Ok(10));
        assert_eq!(parse_u64("18446744073709551615"), Ok(u64::MAX));
        assert_eq!(parse_u64("18446744073709551616"), Err(34));
        assert_eq!(parse_u64("-1"), Err(34));
        assert_eq!(parse_u64("-0"), Ok(0));
        assert_eq!(parse_u64("+1"), Ok(1));
        assert_eq!(parse_u64("0x10"), Err(22));
        assert_eq!(parse_u64("xx"), Err(22));
        assert_eq!(parse_u64(""), Err(22));
        assert_eq!(parse_u64(" 5"), Ok(5));
        assert_eq!(parse_u64("5 "), Err(22));
    }

    #[test]
    fn self_query_works() {
        // Live kernel round-trip: sched_getattr on self must succeed
        // and report a sane policy/priority.
        let a = sched_getattr(self_pid()).expect("sched_getattr self");
        assert!(matches!(
            a.sched_policy as i32,
            policy::OTHER | policy::FIFO | policy::RR | policy::BATCH | policy::IDLE
        ));
    }
}
