# OpenScript (internal source language)

ORKB: `sys.script-vm` (tested).

OpenScript is a deliberately small, non-stable language used only to author
synthetic OpenRage programs. Its compiler emits the existing JSON-compatible
`ScriptProgram` IR and statically checks `call` instructions against the pinned
native signature registry.

```text
program pace
push ped 1
push float 1.0
call SET_PED_DESIRED_MOVE_BLEND_RATIO
wait 50
halt
```

Supported value types: `int`, `float`, `bool`, `ped`, `entity`, `hash`, and
`string`. The compiler rejects unknown instructions, unknown native names,
underflow, and signature type/arity mismatches.

## Local CLI workflow

Compile a source file without running it:

```text
openrage compile-script tests/fixtures/scripts/pace.ors
```

Add `--run` to execute the resulting synthetic IR through the existing typed host:

```text
openrage compile-script tests/fixtures/scripts/pace.ors --run --seconds 1
```

The CLI never opens, decodes, or accepts `.ysc` files through this command.

## Boundary

OpenScript is not public API, a Rockstar-script validator, a `.ysc` decoder, or a
decompiler. The only retail-adjacent information it checks is the public native
signature snapshot already recorded in `native.ped-anim-task-contracts`.
