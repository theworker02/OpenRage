# Animation runtime — ORKB `beh.animation-sampling`

Independent OpenRage playback (not YCD decode):

- Playback clock + rate + loop flag
- Linear vec3 lerp / quaternion slerp between authored keys
- Apply sampled local poses onto `beh.skeleton-evaluation`

When YCD sequence decode exists, bind tracks by bone tag; until then, only
OpenRage-authored curves are playable. Label all RAGE-flag behavior as unknown.
