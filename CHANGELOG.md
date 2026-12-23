# Changelog

## 1.0.0

Written anew as one small program: 0.6 MB instead of a 12 MB archive, and it starts at once.

- **It finds the maps itself.** The maps of the Workshop and of the `addon` folder that need
  it are listed with a picture from above and what is wrong with them.
- **One click puts a map into the game**, another one takes it out. Maps that are already in
  `addon` are converted in place, and their originals can come back.
- Whole folders at once, by dropping them or with **All folders**.
- `--to` converts without a window.
- Two languages: English and Russian.

Repaired since 0.0.2:

- **Maps with powered buildings, gun towers or motion sensors came out broken**, and nothing
  was said about it. Only two of the five new values were taken out. Convert such maps
  again: with the `.bzn.compat.json` file beside them the program finds their original.
- A converted map still said that it was of a newer version, so 2.0.185 opened it and newer
  games did not. Now every version opens it.
- One older map in a folder made the whole folder fail. Maps of versions 1193 and 1194 were
  refused as well.
- A single map was converted without its terrain.
- The third conversion in a row failed.

The targets other than 2.0.185 are gone: a converted map opens in all versions.

## v0.0.2 — 2026-12-05

- BZN version 1203 (written by 2.0.206+ editors) is now accepted as a
  conversion source, next to 1196/1197/1200. Strict record shapes are
  unchanged: a 1203 binary that uses newer, unreviewed records is still
  refused, never silently mis-converted. Restore returns the exact 1203
  bytes via the sidecar (source version recorded).
- Regression pair recorded: the new 1203 fixtures failed against the
  previous engine and pass with the one-line gate change; 1195/1204 stay
  refused.
- Verified on the real map: Lilypad.bzn (1203, 36,053 B) converts and
  restores byte-exactly through the production engine.
- Packaged `--self-test` now exercises a 1203 map end to end.

## v0.0.1 — 2026-12-04

Initial release.

- Portable all-in-one Windows GUI (`BZN_Map_Compatibility_Converter.exe`):
  drag a `.bzn` file or a whole map folder, press CONVERT, open the output.
- Converts supported newer BZN layouts (1196/1197/1200, `saveType 0`, binary
  and text) for the public 2.0.185 build by removing the newer `ejectRatio`
  and reviewed `isDamped` craft fields; originals are never modified.
- Map folders: terrain version 6 is downgraded to version 5 for 185
  (v6-only per-cluster layer overrides are not representable in v5; reviewed
  maps did not use them).
- RESTORE ORIGINAL rebuilds the exact original bytes, hash-verified against
  the `.bzn.compat.json` sidecar.
- Byte parity with the reviewed developer CLI engine: 31 automated tests
  and a 10/10 real-map corpus check.
- Known limits: EXE is unsigned (SmartScreen may warn); BZN 1203 is refused
  pending an engine review decision; in-game acceptance on a 2.0.185 client
  is pending manual verification.
