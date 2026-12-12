# Task system (script-visible contracts + OpenRAGE scheduler)

ORKB: `beh.task-scheduler` (tested), `unk.task-tree-internals` (open).
Code: `crates/openrage-ai/src/task.rs`.
Signatures: `native.ped-anim-task-contracts`.

## What is publicly known

These are community documentation from `src.citizenfx-natives` (`TASK/GetScriptTaskStatus.md`,
`TASK/OpenSequenceTask.md`, unpinned master, retrieved 2026-11-25). Nothing has been checked against the
engine.

1. `GET_SCRIPT_TASK_STATUS(Ped, Hash) -> int` returns one of the codes below.

   | Code | Meaning |
   |------|---------|
   | 0 | waiting to start |
   | 1 | performing |
   | 2 | dormant |
   | 3 | vacant |
   | 7 | finished or not found |

   The doc says values 0–7 are possible, but codes 4–6 are not described there.
   - Querying `SCRIPT_TASK_ANY` returns 1 while any task is active and 3 otherwise.
   - Querying `SCRIPT_TASK_INVALID` returns 7 while any task is active and 3 otherwise.
2. The doc's Lua example passes the task as a `SCRIPT_TASK_*` name string. OpenRAGE treats the hash as
   joaat (Jenkins one-at-a-time hash, lowercase) of that name. This is an inference from how the example
   passes strings for `Hash` parameters.
3. Sequences:
   - `OPEN_SEQUENCE_TASK` returns an id, and 0 means it could not get one.
   - Task natives called with a null ped while the sequence is open are added to it.
   - `CLOSE_SEQUENCE_TASK` closes it. `TASK_PERFORM_SEQUENCE` "will not work if the sequence is still
     open".
   - `CLEAR_SEQUENCE_TASK` frees the slot for reuse. The doc warns that skipping close or clear can leave
     the sequence system stuck, which implies a finite pool.
4. `GET_SEQUENCE_PROGRESS(Ped) -> int` returns the ped's progress through its sequence.

## What is not known

The internal task tree is not public. That covers:

- task priorities or slots;
- how event responses pre-empt script tasks;
- primary and secondary task trees;
- the meaning of `DORMANT_TASK` and of codes 4–6;
- the sequence pool size;
- what `GET_SEQUENCE_PROGRESS` returns when no sequence is running;
- the difference between `CLEAR_PED_TASKS` and `CLEAR_PED_TASKS_IMMEDIATELY` beyond the name.

These gaps are tracked in `unk.task-tree-internals`.

## OpenRAGE scheduler (independent design)

`TaskScheduler` reproduces items 1, 3 and 4 above. The choices below are OpenRAGE's own and are not
engine claims.

| Choice | Value |
|--------|-------|
| Script task slots | One per ped. `assign` replaces the current task. |
| Sequence pool | Fixed, default 64 slots. Ids are `slot + 1`, so 0 is never issued. |
| Open sequences | At most one at a time. This follows from null-ped tasks going to "the" open sequence. |
| Task lists | A ped performing a sequence holds its own copy of the step list, so clearing the sequence does not stop it. |
| Task start | A task starts and updates on the first tick after assignment. Until then its status is 0. |
| Sequence status | The sequence reports status 0 until its first step starts, then 1. |
| Next step | After a step finishes, the next starts on the following tick. |
| Progress | `sequence_progress` is `None` when the ped is not performing a sequence. |
| Clearing | `clear` empties the slot. Blend-out differences belong to animation. |
| Dormant | Never reported. |
| Tick order | Peds advance in ascending id order, so ticks are deterministic. |

Built-in tasks: `TimedTask` covers `TASK_PAUSE` and `TASK_STAND_STILL`, which take a duration in ms;
`None` means it runs until cleared. Movement tasks such as `TASK_GO_STRAIGHT_TO_COORD` are not
implemented; see `locomotion.md`.
