# XML vehicle metadata subset

ORKB: `fmt.vehicle-meta-xml` (tested, low confidence).

## Purpose

`VehicleMetaDocument` imports a deliberately small, named-field XML subset into
OpenRage's own data model. It is intended as an inspectable bridge between public
metadata conventions and original runtime manifests; it is not a full format
implementation.

## Imported fields

| XML tag | OpenRage field | Treatment |
| --- | --- | --- |
| `modelName` | `model_name` | Required identifier text |
| `handlingId`, `handlingName` | `handling_name` | Optional opaque text |
| `vehicleLayout`, `layout` | `layout_name` | Optional opaque text |
| `vehicleClass` | `vehicle_class` | Optional opaque text |
| `audioNameHash`, `audioName` | `audio_name` | Optional opaque text |
| `flags` | `flags` | Optional text; no flag bits are interpreted |

Unknown elements and attributes are ignored. Nested `Item` structures outside the
simple vehicle-list shape are not a compatibility promise.

## Safety limits

The parser rejects inputs over 1 MiB, nesting deeper than 64 elements, more than
10,000 items, and individual text fields over 4 KiB. It does not resolve files,
execute scripts, or load assets referenced by metadata.

## Binary adapter boundary

`import_yft_fragment` is separate from XML import. It calls the existing,
evidence-backed legacy YFT parser and converts decoded physics-child bone tags and
translations into an original `FragmentBinding`. Its `bone_tag_<number>` anchors
are deterministic OpenRage names, not recovered skeleton names.
