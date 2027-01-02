# SigmaOS-chrt

Show or change real-time scheduling attributes: SCHED_OTHER/FIFO/RR/BATCH/IDLE/DEADLINE policies, deadline runtime/period params, -p/-a/-R/-v, exec mode (util-linux chrt port)

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `chrt`, `sigmaos-chrt`, `sched-policy`
- **Depends on:** none declared
- **Test evidence:** `22 tests green; differential vs util-linux 2.41.3 chrt byte-identical stdout/stderr/rc across 46 invocations`
- **Next milestone:** none — flag-complete port

## Overview

`chrt` shows or changes the real-time scheduling attributes of a
process — a faithful port of util-linux `chrt(1)` (2.41 semantics).

## Usage

```sh
sigmaos-chrt -p $$              # query own scheduling policy
sigmaos-chrt -m                 # show min/max priorities per policy
sigmaos-chrt -o 0 make -j8      # run a command under SCHED_OTHER
sigmaos-chrt -f 10 -p 1234      # set SCHED_FIFO prio 10 on pid 1234
sigmaos-chrt -d -T 1000 -P 2000 -D 3000 -p 1234   # deadline params
```

## Options

| Option | Meaning |
|---|---|
| `-b`/`--batch`, `-d`/`--deadline`, `-f`/`--fifo`, `-i`/`--idle`, `-o`/`--other`, `-r`/`--rr` | policy (default `rr`) |
| `-R`, `--reset-on-fork` | reset-on-fork flag |
| `-T`/`--sched-runtime`, `-P`/`--sched-period`, `-D`/`--sched-deadline` | deadline params (ns) |
| `-a`, `--all-tasks` | operate on every thread of the pid |
| `-m`, `--max` | print min/max priority table |
| `-p`, `--pid` | operate on an existing pid |
| `-v`, `--verbose` | display status information |
| `-h`, `--help`, `-V`, `--version` | help / version |

## Behaviour notes

- `-p` reads the pid from the **last** argv element; with one
  remaining operand it queries, with more it sets (middle operands
  are ignored, exactly like the reference).
- Query prints policy (with `|SCHED_RESET_ON_FORK` when set),
  priority, and — for `SCHED_OTHER`/`SCHED_BATCH`/`SCHED_DEADLINE` —
  the runtime parameter via `sched_getattr(2)`.
- Sets use `sched_setscheduler` for FIFO/RR/IDLE and `sched_setattr`
  for OTHER/BATCH/DEADLINE, matching the reference's syscall split.
- `-T`/`-P`/`-D` are decimal-only (`0x` rejected); `-0` is accepted,
  negatives and overflow report `Numerical result out of range`.
- Priority is validated against `sched_get_priority_min/max` before
  any syscall.
- Exec mode quirk preserved: the verbose "new" report is written to
  a fully-buffered stdout that `execvp` never flushes — it only
  appears when the exec fails.

## Development

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

Differential-tested against util-linux 2.41.3 `chrt`: stdout, stderr
and exit codes match across query/set modes, all policies, deadline
params, error paths, `-a`/`-R`/`-v` and exec paths.

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-chrt)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
