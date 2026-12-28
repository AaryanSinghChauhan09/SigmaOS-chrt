// SPDX-License-Identifier: GPL-3.0-or-later
//! chrt — show or change the real-time scheduling attributes of a
//! process. Port of util-linux `chrt(1)`.

#![forbid(unsafe_code)]

use sigmaos_chrt::{
    errno_str, exec_command, parse_i32, parse_u64, policy, set_sched, show_min_max, show_pid_info,
    SetParams,
};
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str = "\
Show or change the real-time scheduling attributes of a process.

Set policy:
 chrt [options] <priority> <command> [<arg>...]
 chrt [options] --pid <priority> <pid>

Get policy:
 chrt [options] -p <pid>

Policy options:
 -b, --batch          set policy to SCHED_BATCH
 -d, --deadline       set policy to SCHED_DEADLINE
 -f, --fifo           set policy to SCHED_FIFO
 -i, --idle           set policy to SCHED_IDLE
 -o, --other          set policy to SCHED_OTHER
 -r, --rr             set policy to SCHED_RR (default)

Scheduling options:
 -R, --reset-on-fork       set reset-on-fork flag
 -T, --sched-runtime <ns>  runtime parameter for DEADLINE
 -P, --sched-period <ns>   period parameter for DEADLINE
 -D, --sched-deadline <ns> deadline parameter for DEADLINE

Other options:
 -a, --all-tasks      operate on all the tasks (threads) for a given pid
 -m, --max            show min and max valid priorities
 -p, --pid            operate on existing given pid
 -v, --verbose        display status information

 -h, --help           display this help
 -V, --version        display version

For more details see chrt(1).
";

/// `errx`-style fatal error: `chrt: msg`, exit 1.
fn errx(msg: String) -> ExitCode {
    eprintln!("chrt: {msg}");
    ExitCode::from(1)
}

#[derive(Default)]
struct Ctl {
    pid: i32,
    pol: i32,
    priority: i32,
    runtime: u64,
    deadline: u64,
    period: u64,
    all_tasks: bool,
    reset_on_fork: bool,
    verbose: bool,
}

/// getopt_long "+abdD:fiphmoP:T:rRvV" — POSIX mode: stop at the
/// first non-option operand.
fn parse(args: &[String]) -> Result<Ctl, (String, bool)> {
    let mut c = Ctl {
        pid: -1,
        pol: policy::RR,
        ..Default::default()
    };
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if !a.starts_with('-') || a == "-" {
            break;
        }
        if a == "--" {
            break;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, attached) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            let takes_arg = matches!(name, "sched-runtime" | "sched-period" | "sched-deadline");
            if attached.is_some() && !takes_arg {
                return Err((format!("option '--{name}' doesn't allow an argument"), true));
            }
            if !matches!(
                name,
                "all-tasks"
                    | "batch"
                    | "deadline"
                    | "fifo"
                    | "idle"
                    | "pid"
                    | "help"
                    | "max"
                    | "other"
                    | "rr"
                    | "sched-runtime"
                    | "sched-period"
                    | "sched-deadline"
                    | "reset-on-fork"
                    | "verbose"
                    | "version"
            ) {
                return Err((format!("unrecognized option '--{name}'"), true));
            }
            if takes_arg && attached.is_none() {
                i += 1;
                if i >= args.len() {
                    return Err((format!("option '--{name}' requires an argument"), true));
                }
            }
            let optarg: Option<String> = if takes_arg {
                attached.or_else(|| args.get(i).cloned())
            } else {
                None
            };
            match name {
                "all-tasks" => c.all_tasks = true,
                "batch" => c.pol = policy::BATCH,
                "deadline" => c.pol = policy::DEADLINE,
                "fifo" => c.pol = policy::FIFO,
                "idle" => c.pol = policy::IDLE,
                "other" => c.pol = policy::OTHER,
                "rr" => c.pol = policy::RR,
                "reset-on-fork" => c.reset_on_fork = true,
                "verbose" => c.verbose = true,
                "pid" => {
                    // util-linux reads argv[argc-1] — handled by caller.
                    c.pid = -2; // marker: -p seen
                }
                "max" => {
                    show_min_max();
                    std::process::exit(0);
                }
                "help" => {
                    print!("{USAGE}");
                    let _ = std::io::stdout().flush();
                    std::process::exit(0);
                }
                "version" => {
                    println!("chrt from util-linux 2.41.3");
                    std::process::exit(0);
                }
                "sched-runtime" | "sched-period" | "sched-deadline" => {
                    let val = optarg.clone().unwrap();
                    let what = match name {
                        "sched-runtime" => "runtime",
                        "sched-period" => "period",
                        _ => "deadline",
                    };
                    match parse_u64(&val) {
                        Ok(v) => match name {
                            "sched-runtime" => c.runtime = v,
                            "sched-period" => c.period = v,
                            _ => c.deadline = v,
                        },
                        Err(e) => {
                            return Err((
                                if e == 34 {
                                    format!("invalid {what} argument: '{val}': {}", errno_str(e))
                                } else {
                                    format!("invalid {what} argument: '{val}'")
                                },
                                false,
                            ));
                        }
                    }
                }
                _ => unreachable!(),
            }
        } else {
            // Short cluster.
            let chars: Vec<char> = a[1..].chars().collect();
            let mut j = 0;
            while j < chars.len() {
                let ch = chars[j];
                match ch {
                    'a' => c.all_tasks = true,
                    'b' => c.pol = policy::BATCH,
                    'd' => c.pol = policy::DEADLINE,
                    'f' => c.pol = policy::FIFO,
                    'i' => c.pol = policy::IDLE,
                    'o' => c.pol = policy::OTHER,
                    'r' => c.pol = policy::RR,
                    'R' => c.reset_on_fork = true,
                    'v' => c.verbose = true,
                    'm' => {
                        show_min_max();
                        std::process::exit(0);
                    }
                    'h' => {
                        print!("{USAGE}");
                        let _ = std::io::stdout().flush();
                        std::process::exit(0);
                    }
                    'V' => {
                        println!("chrt from util-linux 2.41.3");
                        std::process::exit(0);
                    }
                    'p' => c.pid = -2, // marker; pid resolved post-parse
                    'T' | 'P' | 'D' => {
                        // Attached text or the next argv element.
                        let rest: String = chars[j + 1..].iter().collect();
                        let has_rest = !rest.is_empty();
                        let val = if has_rest {
                            rest
                        } else {
                            i += 1;
                            if i >= args.len() {
                                return Err((
                                    format!("option requires an argument -- '{ch}'"),
                                    true,
                                ));
                            }
                            args[i].clone()
                        };
                        let what = match ch {
                            'T' => "runtime",
                            'P' => "period",
                            _ => "deadline",
                        };
                        let parsed = parse_u64(&val).map_err(|e| {
                            (
                                if e == 34 {
                                    format!("invalid {what} argument: '{val}': {}", errno_str(e))
                                } else {
                                    format!("invalid {what} argument: '{val}'")
                                },
                                false,
                            )
                        })?;
                        match ch {
                            'T' => c.runtime = parsed,
                            'P' => c.period = parsed,
                            _ => c.deadline = parsed,
                        }
                        if has_rest {
                            j = chars.len();
                        }
                    }
                    _ => return Err((format!("invalid option -- '{ch}'"), true)),
                }
                j += 1;
            }
        }
        i += 1;
    }
    Ok(c)
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut ctl = match parse(&argv) {
        Ok(c) => c,
        Err((e, th)) => {
            eprintln!("chrt: {e}");
            if th {
                eprintln!("Try 'chrt --help' for more information.");
            }
            return ExitCode::from(1);
        }
    };

    // `-p` resolves the pid from the LAST argv element, exactly like
    // the reference (operands or the option token itself).
    if ctl.pid == -2 {
        let last = argv.last().cloned().unwrap_or_default();
        match parse_i32(&last) {
            Ok(v) => ctl.pid = v,
            Err(e) => {
                if e == 34 {
                    eprintln!("chrt: invalid PID argument: '{last}': {}", errno_str(e));
                } else {
                    eprintln!("chrt: invalid PID argument: '{last}'");
                }
                return ExitCode::from(1);
            }
        }
    }

    // Remaining operands start at the first non-option arg. We must
    // recompute optind: options stop at the first non-'-' arg (or
    // after a lone "--").
    let mut optind = 0;
    while optind < argv.len() {
        let a = &argv[optind];
        if a == "--" {
            optind += 1;
            break;
        }
        if !a.starts_with('-') || a == "-" {
            break;
        }
        // Skip option arguments the same way parse did.
        if let Some(stripped) = a.strip_prefix("--") {
            let name = stripped.split('=').next().unwrap_or("");
            if matches!(name, "sched-runtime" | "sched-period" | "sched-deadline")
                && !a.contains('=')
            {
                optind += 2;
            } else {
                optind += 1;
            }
        } else {
            let chars: Vec<char> = a[1..].chars().collect();
            let mut j = 0;
            let mut consumed_next = false;
            while j < chars.len() {
                match chars[j] {
                    'T' | 'P' | 'D' => {
                        if j + 1 == chars.len() {
                            consumed_next = true;
                            j = chars.len();
                        } else {
                            j = chars.len();
                        }
                    }
                    _ => j += 1,
                }
            }
            optind += if consumed_next { 2 } else { 1 };
        }
    }
    let rest = &argv[optind.min(argv.len())..];

    // bad usage check (argc - optind counts).
    let remaining = rest.len();
    if (ctl.pid > -1 && remaining < 1) || (ctl.pid == -1 && remaining < 2) {
        eprintln!("chrt: bad usage");
        eprintln!("Try 'chrt --help' for more information.");
        return ExitCode::from(1);
    }

    if ctl.pid > -1 && (ctl.verbose || remaining == 1) {
        if show_pid_info(ctl.pid, false) != 0 {
            return ExitCode::from(1);
        }
        if remaining == 1 {
            return ExitCode::from(0);
        }
    }

    // priority = first remaining operand.
    ctl.priority = match parse_i32(&rest[0]) {
        Ok(v) => v,
        Err(e) => {
            if e == 34 {
                eprintln!(
                    "chrt: invalid priority argument: '{}': {}",
                    rest[0],
                    errno_str(e)
                );
            } else {
                eprintln!("chrt: invalid priority argument: '{}'", rest[0]);
            }
            return ExitCode::from(1);
        }
    };

    if ctl.runtime != 0 && !sigmaos_chrt::supports_runtime_param(ctl.pol) {
        return errx(
            "--sched-runtime option is supported for SCHED_OTHER, SCHED_BATCH and SCHED_DEADLINE"
                .to_string(),
        );
    }
    if (ctl.deadline != 0 || ctl.period != 0) && ctl.pol != policy::DEADLINE {
        return errx(
            "--sched-{deadline,period} options are supported for SCHED_DEADLINE only".to_string(),
        );
    }
    if ctl.pol == policy::DEADLINE {
        if ctl.deadline == 0 {
            ctl.deadline = ctl.period;
        }
        if ctl.runtime == 0 {
            ctl.runtime = ctl.deadline;
        }
    }

    if ctl.pid == -1 {
        ctl.pid = 0;
    }
    let min = sigmaos_chrt::priority_min(ctl.pol);
    let max = sigmaos_chrt::priority_max(ctl.pol);
    if ctl.priority < min || max < ctl.priority {
        return errx(format!(
            "unsupported priority value for the policy: {}: see --max for valid range",
            ctl.priority
        ));
    }

    let params = SetParams {
        pol: ctl.pol,
        priority: ctl.priority,
        runtime: ctl.runtime,
        deadline: ctl.deadline,
        period: ctl.period,
        reset_on_fork: ctl.reset_on_fork,
    };
    if set_sched(&params, ctl.all_tasks, ctl.pid) != 0 {
        return ExitCode::from(1);
    }

    // `-p` set mode prints the "new" report here; exec mode defers
    // it until after a failed exec (see below).
    if ctl.verbose && ctl.pid != 0 {
        let _ = show_pid_info(ctl.pid, true);
    }

    if ctl.pid == 0 {
        // exec mode: command = operands after the priority.
        let mut cmd: Vec<String> = rest[1..].to_vec();
        if cmd.first().is_some_and(|s| s == "--") {
            cmd.remove(0);
        }
        if cmd.is_empty() {
            return ExitCode::from(0);
        }
        // The reference printf()s the "new" report into a fully-buffered
        // stdout that execvp never flushes — the lines only survive
        // when the exec fails and the process exits normally.
        let rc = exec_command(&cmd);
        if rc != 0 && ctl.verbose {
            let _ = show_pid_info(ctl.pid, true);
        }
        return ExitCode::from(rc as u8);
    }

    ExitCode::from(0)
}
