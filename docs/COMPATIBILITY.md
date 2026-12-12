# Compatibility matrix

Profiles are **separate**. Do not merge RAGE generations into one “universal” layout.

| Profile id | Game / edition | Role |
|------------|----------------|------|
| `gta4` | GTA IV | Research target |
| `gta5-legacy` | GTA V Legacy PC | **Primary implementation** |
| `gta5-enhanced` | GTA V Enhanced / Gen9 PC | Research + limited probes |
| `rdr2` | Red Dead Redemption 2 | Research target |

## Area status (2026-11-25)

| Area | Profiles | Public knowledge | OpenRage | Class |
|------|----------|------------------|----------|-------|
| RPF7 OPEN/NONE | gta5-legacy | High | Tested | Reference-tested |
| RSC7 | gta5-legacy | High | Tested | Reference-tested |
| YDR drawable + shaders | gta5-legacy | High | Fixture-tested | Independently implemented |
| YTD + mip split | gta5-legacy | High | Fixture-tested | Reference-tested |
| Gen9 texture probe | gta5-enhanced | Medium | Fixture-tested | Independently implemented |
| YDD | gta5-legacy | High | Fixture-tested | Independently implemented |
| YFT bones/phys LOD1 | gta5-legacy | High | Fixture-tested | Independently implemented |
| Skeleton @ Drawable+0x18 | gta5-legacy | High (CW) | Fixture-tested | Independently implemented |
| YCD ClipDictionary header/maps | gta5-legacy | High (CW) | Header+maps | Draft / Independently implemented |
| YCD sequence/quantize decode | gta5-legacy | Medium | **Unsupported** | Publicly documented |
| Skinning / cloth | gta5-legacy | Medium | Unknown | Unknown |
| YMAP/YTYP/YBN binary | gta5-legacy | Medium | Stubs | Speculative |
| Natives / script VM | gta5-legacy, rdr2 | Extensive | IR VM + 37-sig registry + tiny host | Signatures public; no YSC / full native parity |
| Locomotion / tasks | gta5-legacy, rdr2 | Talks + FiveM | Research only | Publicly documented |
| Retail differential | all | N/A | Pending Observer | — |

Unauthorized game assets are never required for CI. **Compatibility verified** requires authorized Observer runs — none recorded yet.
