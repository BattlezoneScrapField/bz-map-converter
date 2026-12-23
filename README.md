<div align="center">

<img src="assets/icon.png" width="96" height="96" alt="">

# BZN Map Compatibility Converter

**Newer maps of Battlezone: Combat Commander in the classic 2.0.185.**

[![Build](https://github.com/vacterro/bz-map-converter/actions/workflows/release.yml/badge.svg)](https://github.com/vacterro/bz-map-converter/actions/workflows/release.yml)

### [Download BZN_Map_Compatibility_Converter.exe](https://github.com/vacterro/bz-map-converter/releases/latest/download/BZN_Map_Compatibility_Converter.exe)

Windows 10 and 11, 64-bit. One file, nothing to install.

![The window: a list of maps, a map from above, what is wrong with it and a button that puts it into the game](assets/window-en.png)

</div>

## What it is for

Battlezone: Combat Commander 2.0.185 stumbles over maps that were saved by its newer
versions. They hold values that it does not know, and after the first of them it reads
everything wrongly. This program takes these values out. The map itself stays as it is, and
newer versions of the game open it, too.

## A map in two clicks

1. Start the program. It finds the game and lists the maps of the Workshop and of your
   `addon` folder that need it.
2. Choose a map and press **Put into the game**. **All folders** does it for the whole list.
3. Start the game again.

A map from elsewhere: drop it, or its folder, on the window. With several maps in a folder all
of them are converted, the terrain and the other files come along.

| Button | |
| --- | --- |
| **Put into the game** | a converted copy goes to the `addon` folder, which the game reads first |
| **Take out of the game** | the copy goes to the recycle bin |
| **Convert** | for maps that are already in `addon`: right there, the originals stay beside them as `*.original` |
| **Put the originals back** | the maps as they were |
| **Save a copy…** | a new folder with the converted map, to give it to others |

Windows may warn about an unknown publisher the first time, because the file has no paid
certificate: **More info → Run anyway**.

## Is it safe

The files of the game and of the Workshop are never changed. Nothing is guessed either: a map
that is not built as expected is left alone, and the program says why. If `addon` already has a
file of the same name, it says where and does nothing, because the game does not take a name
twice.

## What it takes out

| Saved by the game with map version | Value | Where |
| --- | --- | --- |
| 1193 and later | `scriptPowerOverride` | powered buildings and gun towers |
| 1195 and later | `ejectRatio` | everything that drives, flies or walks |
| 1197 and later | `isDamped` | every object |
| 1198 and later | `turnOff` | once, near the end |
| 1203 | `senseCount`, `senseHandle` | motion sensors |

The result is a map of version 1192, as 2.0.185 saves it itself. Text and binary maps are read.
Terrain (`.ter`) of version 6, which came with 2.0.206, becomes version 5.

It does not bring what a map needs besides: mods, units and missions made for newer versions of
the game.

## Without the window

```bat
BZN_Map_Compatibility_Converter.exe "D:\Maps\Arena" --to "D:\Maps\Arena for 185"
```

The new folder must not be there yet. The exit code is 0 when everything went well.

## Building it

Needs [Rust](https://rustup.rs) and the C++ build tools of Visual Studio.

```powershell
./build.ps1        # makes BZN_Map_Compatibility_Converter.exe
cargo test
```

`BZN_MAPS=folder cargo test every_map -- --ignored` reads all maps of a folder.

To release: write the new version into `Cargo.toml` and `CHANGELOG.md`, and push to `main`.
The program is built, tested and released by itself.

| Path | |
| --- | --- |
| `src/bzn.rs` | the map: what is where, and what has to go |
| `src/terrain.rs` | the terrain and its picture |
| `src/places.rs` | folders: into the game, back, and the search |
| `src/before.rs` | restores maps that version 0 of this program had converted |
| `src/ui/` | the window |

It contains Rust libraries: [third-party notices](THIRD-PARTY-NOTICES.md).

## Project network

Part of the broader **SAIPEN / vacterro** project ecosystem.

[**Author hub**](https://github.com/vacterro) · [**SAIPEN HQ**](https://github.com/saipenhq) · [**SAIPEN Core**](https://github.com/vacterro/saipen) · [**ZAICODE**](https://github.com/vacterro/zaicode) · [**FastPrompter**](https://github.com/vacterro/FastPrompter) · [**SAIPEN Community**](https://discord.gg/SEYaYkuVgN)

For reproducible bugs and durable feature requests, use [GitHub Issues](https://github.com/vacterro/bz-map-converter/issues).

<!-- VACTERRO_SUPPORT:BEGIN -->
---
<sub>If BZN Map Compatibility Converter is useful to you, optional support: [Buy Me a Coffee](https://buymeacoffee.com/vacuum34) · [Boosty](https://boosty.to/vacuum34/donate) · [PayPal](https://paypal.me/AlexNelin) · [Revolut](https://revolut.me/alexnf7xb) · [other ways](https://github.com/vacterro/vacterro/blob/main/SUPPORT.md)</sub>
<!-- VACTERRO_SUPPORT:END -->
