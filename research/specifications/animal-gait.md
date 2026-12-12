# Animal gait

ORKB: `beh.animal-gait` (tested, low confidence).

`AnimalGaitProfile` converts application-supplied speed, requested speed, turn rate,
agitation, and optional obstacle distance into a semantic gait plus authored-clip
playback/control intent. It provides `Stand`, `Walk`, `Trot`, `Canter`, and `Gallop`;
an approaching obstacle requests a stop-match transition rather than moving the
animal or selecting an actual asset.

This module is separate from human move-blend ratios and intentionally contains no
navmesh following, terrain annotations, animal AI, motion matching, or retail clips.
