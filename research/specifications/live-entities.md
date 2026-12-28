# OpenRage live entities

ORKB: `sys.live-entities` (tested), `fmt.runtime-manifest` (tested).

## Separation of concerns

`RuntimeArchetype` is immutable after registration. It contains an authored name,
an existing semantic `AssetType`, opaque application-owned behaviour bits, optional
named attachment anchors, and a default health value.

`LiveEntity` is created by `EntityStore::spawn`. It owns a unique ID, transform,
health, accumulated damage, runtime flags, optional physics-body key, and optional
attachment. Mutating an entity does not mutate its archetype or sibling instances.

## Attachments

`EntityStore::attach` requires that the parent archetype declare the named anchor.
It stores parent ID, anchor name, and local offset. It intentionally does not derive
names from a skeleton or propagate transforms: skeleton binding, seat metadata, IK,
and fragment/bone parsing are separate evidence-gated work.

## Removal

`EntityStore::despawn` returns the removed entity once. Surviving direct children
lose their attachment and keep their existing world transforms. IDs are never
recycled within the store. Host-owned physics bodies and external bindings must
be released separately by their owners.

## Boundary

This is an original runtime model inspired only by the broadly public distinction
between map/archetype definitions and placed entities. A bounded XML vehicle
metadata subset (`fmt.vehicle-meta-xml`) and the existing evidence-backed legacy
YFT reader may feed original attachment data into a manifest, but this is not a
general parser for YTYP, YMAP, vehicle metadata, YBN, or YFT. It does not reproduce
`fwEntity`, `CPhysical`, vehicle flags, tasks, scenario points, or native behaviour.
