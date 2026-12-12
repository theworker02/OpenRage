# Character response and active-balance state

ORKB: `beh.character-response` (tested, low confidence).

## Original model

`CharacterResponseState` is a backend-neutral coordinator, not a physical character
solver. It declares a stable articulated-rig part list and turns application-supplied
hits into health/armor changes, a normalized impulse, a response mode, and a one-shot
`ReactionTask` for an AI or script host to consume.

The response modes are `Upright`, `Staggering`, `Bracing`, `Ragdoll`, `Recovering`,
`Incapacitated`, and `Dead`. `physics_weight` is an animation/physics blend request;
no animation or constraint motor is performed in this crate.

## Damage and hazards

Hits declare an OpenRage `BodyPart`, `DamageKind`, magnitude, and direction. The
profile owns health, armor, body-zone and hazard multipliers, and active-balance /
ragdoll thresholds. Damage kinds include ballistic, blunt, explosion, fire, fall,
water, and electric. These categories do not imply game-specific rules.

## Scheduling and scripts

The state exposes `take_reaction_task()` rather than importing the AI or scripting
crates. A host decides whether `Flinch`, `Stagger`, `Fall`, `Flee`, or `Die` may
interrupt its active task. `set_invulnerable` and `force_ragdoll` are explicit host
overrides. This preserves the core-to-host separation and avoids hidden cross-system
mutation.

## Boundary

There are no ragdoll rigid bodies, angular limits, physics contacts, procedural
foot placement, wall bracing, weapon grips, get-up clips, mesh severance, visual
effects, player camera feedback, or retail native compatibility in this feature.
