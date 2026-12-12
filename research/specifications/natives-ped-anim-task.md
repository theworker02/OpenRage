# Ped / animation / task native signatures

ORKB: `native.ped-anim-task-contracts`. Code: `crates/openrage-natives/src/lib.rs`.
Data: `research/natives/gta5-ped-anim-task.json`.

## Source and extraction

- `src.alloc8or-gta5-natives` at commit `424fb51b089049a9fbcebcc641500b1d44d255b4`, file `natives.json`.
- The upstream repository declares no licence, and its description reads "Strictly for educational purposes!".
  For that reason only identifiers and signatures are kept. The `comment` field is dropped and its text is
  neither copied nor acted on.
- Fields kept per native: `name`, `namespace`, `hash` (64-bit), `jhash` (legacy 32-bit), `params[{type,name}]`,
  `return_type`, `build`.
- Spot check: `TASK_PLAY_ANIM` agrees with `citizenfx/natives` `TASK/TaskPlayAnim.md` on the hash
  (`0xEA47FE3719165B94`), the jhash (`0x5AB552C6`), the parameter order and the types. Citizenfx spells
  strings as `char*`. The two sources draw on the same community research, so they are not treated as
  independent.

## Subset

| Namespace | Natives |
|-----------|---------|
| STREAMING | `REQUEST_ANIM_DICT`, `HAS_ANIM_DICT_LOADED`, `REMOVE_ANIM_DICT`, `DOES_ANIM_DICT_EXIST` |
| TASK | `TASK_PLAY_ANIM`, `STOP_ANIM_TASK`, `CLEAR_PED_TASKS`, `CLEAR_PED_TASKS_IMMEDIATELY`, `GET_SCRIPT_TASK_STATUS`, `TASK_GO_STRAIGHT_TO_COORD`, `TASK_STAND_STILL`, `TASK_PAUSE`, `OPEN_SEQUENCE_TASK`, `CLOSE_SEQUENCE_TASK`, `TASK_PERFORM_SEQUENCE`, `CLEAR_SEQUENCE_TASK`, `GET_SEQUENCE_PROGRESS`, `SET_PED_DESIRED_MOVE_BLEND_RATIO`, `GET_PED_DESIRED_MOVE_BLEND_RATIO`, `IS_MOVE_BLEND_RATIO_STILL`, `IS_MOVE_BLEND_RATIO_WALKING`, `IS_MOVE_BLEND_RATIO_RUNNING`, `IS_MOVE_BLEND_RATIO_SPRINTING` |
| ENTITY | `IS_ENTITY_PLAYING_ANIM`, `GET_ENTITY_ANIM_CURRENT_TIME`, `SET_ENTITY_ANIM_CURRENT_TIME`, `GET_ANIM_DURATION`, `GET_ENTITY_BONE_INDEX_BY_NAME` |
| PED | `GET_PED_BONE_INDEX`, `GET_PED_BONE_COORDS`, `SET_PED_COMPONENT_VARIATION`, `GET_PED_DRAWABLE_VARIATION`, `GET_NUMBER_OF_PED_DRAWABLE_VARIATIONS`, `SET_PED_MOVE_RATE_OVERRIDE`, `GET_PED_CURRENT_MOVE_BLEND_RATIO`, `SET_PED_MIN_MOVE_BLEND_RATIO`, `SET_PED_MAX_MOVE_BLEND_RATIO` |

There are 37 natives in total, and all list first build `323`. `GET_PED_CURRENT_MOVE_BLEND_RATIO` has an empty
`jhash` upstream, and the loader treats that as no legacy hash rather than inventing one.

## Type mapping

| DB spelling | `NativeType` |
|-------------|--------------|
| `void` | `Void` |
| `int` | `Int` |
| `float` | `Float` |
| `BOOL` | `Bool` |
| `Hash` | `Hash` |
| `Entity` | `Entity` |
| `Ped` | `Ped` |
| `Vector3` | `Vector3` |
| `const char*` | `String` |
| `int*` | `IntPtr` |
| `float*` | `FloatPtr` |

Any other spelling is a load error rather than a catch-all. `Entity` parameters accept `Ped` arguments, and
`Ped` parameters do not accept `Entity` arguments. That rule is OpenRAGE's typing choice, following the
handle names the DB uses. It is not an engine fact.

## What this is not

- No native behaviour is implemented. `NativeSignature::check_call` checks only arity and argument types.
- Scripted anim flag bits (citizenfx documents an `eScriptedAnimFlags` enum), `GET_SCRIPT_TASK_STATUS` return
  codes, ped component ids and bone ids are community documentation and were not imported.
- Per-build hash translation (a feature of other native tables) is not modelled.
