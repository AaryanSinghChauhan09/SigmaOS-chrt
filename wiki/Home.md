# SigmaOS-chrt

Show or change real-time scheduling attributes: SCHED_OTHER/FIFO/RR/BATCH/IDLE/DEADLINE policies, deadline runtime/period params, -p/-a/-R/-v, exec mode (util-linux chrt port)

## Overview

`SigmaOS-chrt` — Show or change real-time scheduling attributes: SCHED_OTHER/FIFO/RR/BATCH/IDLE/DEADLINE policies, deadline runtime/period params, -p/-a/-R/-v, exec mode (util-linux chrt port). It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
