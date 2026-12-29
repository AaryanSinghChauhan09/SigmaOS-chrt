# STATUS — SigmaOS-SigmaOS-chrt

## Maturity

Beta — implemented, tested, oracle-verified.

## What works

- `sched_getattr`/`sched_setattr`/`sched_setscheduler`/
  `sched_getscheduler`/`sched_getparam`/`sched_get_priority_min|max`
  via raw syscalls; `sched_getattr` ENOSYS falls back to the old API.
- All six policies, priority range validation, `-R` reset-on-fork on
  both syscall paths, deadline `-T`/`-P`/`-D` with the reference's
  `runtime <= deadline <= period` defaulting rules.
- `-p` pid-from-last-argv semantics, single-operand query, multi-
  operand set, `-a` per-tid iteration over `/proc/<pid>/task`.
- Exec mode with the buffered-stdout verbose quirk replicated.
- util-linux-faithful diagnostics: getopt errors get
  `Try 'chrt --help'`; value errors (`invalid runtime argument`,
  `invalid PID argument`, `bad usage`, `unsupported priority value`)
  do not.

## Verification

- 6 lib + 16 CLI tests green; clippy `-D warnings` + fmt clean.
- Differential vs `/usr/bin/chrt` (util-linux 2.41.3): identical
  stdout/stderr/rc on 46 invocations including live query/set paths,
  deadline params, parse edge cases (`-0`, `+5`, `0x`, overflow),
  usage errors and exec success/failure.

## Known limits

- `SCHED_DEADLINE` sets need `CAP_SYS_NICE`; unprivileged attempts
  fail with the kernel's errno, same as the reference.
- The `-m` table reflects the running kernel's supported policies.
