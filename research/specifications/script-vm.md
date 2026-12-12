# OpenRage script IR VM (`sys.script-vm`)

**Status:** independent OpenRage design. Not a retail `.ysc` opcode decoder.

## Scope

- Synthetic JSON programs under `tests/fixtures/scripts/`.
- Stack IR: `push`, `dup`, `pop`, `add`, `jump`, `jump_if_false`, `native`, `wait`, `halt`.
- Native calls are **name-based** against `NativeRegistry` (`native.ped-anim-task-contracts`):
  arity and argument types are checked before host dispatch.
- Host subset (behaviour is OpenRage, signatures are from the pinned snapshot):
  - `REQUEST_ANIM_DICT` / `HAS_ANIM_DICT_LOADED` / `REMOVE_ANIM_DICT` / `DOES_ANIM_DICT_EXIST`
  - `TASK_PAUSE` / `TASK_STAND_STILL` / `CLEAR_PED_TASKS` (+ immediately)
  - `GET_SCRIPT_TASK_STATUS` → `beh.task-scheduler`

## Calling convention

Arguments are pushed in **parameter order** (first signature parameter pushed first).
`native` pops `params.len()` values so the top of stack is the last parameter.
Void natives push nothing; non-void push one return `Value`.

## Cooperative wait

`wait` yields the thread for N milliseconds of host time. The task scheduler continues
to tick while the script thread is waiting.

## Explicit non-goals (this slice)

- No `.ysc` / Scrx bytecode load or opcode tables.
- No SCR thread pool / mission script lifecycle parity.
- No full native behaviour surface — unimplemented natives fault after a successful signature check.
- No claim of GTA V / RDR2 script compatibility beyond the cited signature contracts.

## CLI

```text
openrage run-script tests/fixtures/scripts/pause_demo.json
```
