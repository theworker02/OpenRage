# Atmosphere control

ORKB: `beh.atmosphere-control` (tested, low confidence).

`AtmosphereProfile` is an original, bounded control model for a renderer that needs
the same environmental parameters across the main view, reflections, and irradiance
probes. It validates finite values and physically sensible parameter ranges, then
computes a simple Beer-Lambert transmittance approximation plus a sky-tinted
scattering value. Target quality tiers intentionally lower distance and sample-budget
intent for reflections and probes.

This is a control/data model only. A backend must decide how or whether to implement
voxelization, raymarching, clouds, temporal accumulation, and actual probe updates.
