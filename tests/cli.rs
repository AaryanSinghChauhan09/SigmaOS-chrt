// SPDX-License-Identifier: GPL-3.0-or-later
//! CLI integration tests for sigmaos-chrt.

use std::process::Command;

fn chrt(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-chrt"))
        .args(args)
        .output()
        .unwrap()
}

fn self_pid() -> String {
    std::process::id().to_string()
}

#[test]
fn query_self_pid() {
    let pid = self_pid();
    let o = chrt(&["-p", &pid]);
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains(&format!("pid {pid}'s current scheduling policy:")));
    assert!(out.contains("current scheduling priority:"));
}

#[test]
fn query_last_argv_is_pid() {
    // `-p 1 <pid>` treats the last argv element as the pid and the
    // first remaining operand as a set-mode priority — unprivileged
    // RR set fails with EPERM.
    let pid = self_pid();
    let o = chrt(&["-p", "1", &pid]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("failed to set pid"), "got: {err}");
}

#[test]
fn max_table() {
    let o = chrt(&["-m"]);
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("SCHED_OTHER min/max priority"));
    assert!(out.contains("SCHED_FIFO min/max priority"));
    assert!(out.contains("SCHED_DEADLINE min/max priority"));
}

#[test]
fn bad_usage_and_try_help() {
    let o = chrt(&[]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("bad usage"));
    assert!(err.contains("Try 'chrt --help'"));
}

#[test]
fn invalid_pid_argument() {
    let o = chrt(&["-p", "notapid"]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid PID argument: 'notapid'"));
    assert!(!err.contains("Try 'chrt"));
}

#[test]
fn pid_flag_with_no_args_quirk() {
    // The reference reads argv[argc-1], which is "-p" itself.
    let o = chrt(&["-p"]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid PID argument: '-p'"));
}

#[test]
fn invalid_priority_for_policy() {
    let o = chrt(&["-f", "0", "-p", &self_pid()]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("unsupported priority value for the policy: 0"));
}

#[test]
fn runtime_option_requires_supported_policy() {
    let o = chrt(&["-T", "100", "-f", "1", "-p", &self_pid()]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("--sched-runtime option is supported for"));
}

#[test]
fn deadline_period_require_deadline() {
    let o = chrt(&["-P", "5", "-o", "0", "-p", &self_pid()]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("supported for SCHED_DEADLINE only"));
}

#[test]
fn invalid_runtime_argument() {
    let o = chrt(&["-T", "xx", "-p", &self_pid()]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid runtime argument: 'xx'"));
    assert!(!err.contains("Try 'chrt"));
}

#[test]
fn runtime_range_error_suffix() {
    let o = chrt(&["-T", "-1", "-p", &self_pid()]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("Numerical result out of range"));
}

#[test]
fn exec_other_succeeds() {
    let o = chrt(&["-o", "0", "true"]);
    assert!(o.status.success());
}

#[test]
fn exec_missing_command_127() {
    let o = chrt(&["-o", "0", "definitely-not-a-real-cmd-xyz"]);
    assert_eq!(o.status.code(), Some(127));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("failed to execute"));
}

#[test]
fn exec_verbose_success_loses_report() {
    // The reference's "new" report is lost on successful exec because
    // stdout is fully buffered and execvp never flushes.
    let o = chrt(&["-v", "-o", "0", "true"]);
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).is_empty());
}

#[test]
fn exec_verbose_failure_keeps_report() {
    let o = chrt(&["-v", "-o", "0", "definitely-not-a-real-cmd-xyz"]);
    assert_eq!(o.status.code(), Some(127));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("new scheduling policy"), "got: {out}");
}

#[test]
fn version_string() {
    let o = chrt(&["-V"]);
    assert!(o.status.success());
    assert_eq!(
        String::from_utf8_lossy(&o.stdout).trim(),
        "chrt from util-linux 2.41.3"
    );
}
