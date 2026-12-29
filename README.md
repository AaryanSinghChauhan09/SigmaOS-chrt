# SigmaOS-SigmaOS-chrt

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
