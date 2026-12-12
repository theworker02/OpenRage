# Optional Bullet backend

ORKB: `sys.bullet-backend` (implemented).

The `bullet-backend` Cargo feature builds the pinned `vendor/bullet3` submodule with
CMake and links a deliberately small C ABI bridge. It is disabled by default, so
normal OpenRage builds remain Rust-only and do not require a C++ toolchain.

```powershell
git submodule update --init --recursive
cargo test -p openrage-physics --features bullet-backend
```

## Current bridge

The bridge owns a `btDiscreteDynamicsWorld` using Bullet's default collision
configuration, dispatcher, dynamic AABB-tree broadphase, and sequential impulse
solver. The Rust API can create a world, add dynamic or static spheres and capsules,
link bodies with cone-twist constraints, apply an explicit balance torque, step with
a bounded caller-selected substep count, and query body positions. `BulletRagdoll`
is a tested original three-body pelvis/chest/head fixture with spine and neck
constraints. It validates an articulated-body data path.

The C ABI is intentionally opaque: Bullet C++ objects never cross into Rust. The
only unsafe code is isolated in `bullet_backend.rs`, reviewed at the pointer and
numeric conversion boundary.

## Licensing and boundary

The submodule retains the official Bullet `LICENSE.txt` and its zlib terms. See
`THIRD_PARTY_NOTICES.md`. OpenRage's bridge code is original, and no claim is made
that it recreates private Rockstar source, version selection, allocator strategy,
or configuration.

## Next integration boundary

The existing `CharacterResponseState` decides when a host wants a stagger,
ragdoll, or recovery. A future runtime adapter may instantiate `BulletRagdoll` on
that transition and feed its settled root transform into an authored get-up clip.
That adapter is intentionally not implicit: collision layers, model skeletons,
animation assets, and authoritative transform ownership must be supplied by the
host application.
