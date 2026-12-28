# The blender is for meshes. Please inform the catering department.
"""
Import an OpenRage-exported .glb into Blender via the built-in glTF importer.

Usage:
  blender --python tools/blender/import_openrage_glb.py -- path/to/asset.glb

Or inside Blender's Scripting workspace, set GLB_PATH below and Run Script.

This is a thin connector, not a Sollumz replacement. OpenRage ↔ Blender for
animation editing goes: export-gltf → this import → edit → Blender glTF export
→ Unreal/Unity.
"""

from __future__ import annotations

import sys
from pathlib import Path

import bpy

# Optional hard-coded path when running from Blender's UI.
GLB_PATH = ""


def glb_from_argv() -> Path | None:
    if "--" not in sys.argv:
        return None
    args = sys.argv[sys.argv.index("--") + 1 :]
    if not args:
        return None
    return Path(args[0])


def main() -> None:
    path = glb_from_argv()
    if path is None and GLB_PATH:
        path = Path(GLB_PATH)
    if path is None:
        raise SystemExit(
            "Pass a .glb after --  (blender --python import_openrage_glb.py -- file.glb)"
        )
    if not path.is_file():
        raise SystemExit(f"missing file: {path}")

    # Clear the default cube so the import is easy to see in a fresh file.
    if bpy.context.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)

    bpy.ops.import_scene.gltf(filepath=str(path.resolve()))
    print(f"OpenRage: imported {path} ({len(bpy.data.objects)} objects)")


if __name__ == "__main__":
    main()
