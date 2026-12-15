# PROJECT CONTEXT: "Hollow" (Hollow Knight-style 2D metroidvania for Android)

## Goal
A 2D metroidvania in Rust that runs fast on very weak phones/PCs (2-4 GB RAM).
Developed and built entirely from an Android phone (Samsung Galaxy M35, 8 GB, ARM64).
The developer has NO PC, uses only the phone browser + GitHub website, and is a complete beginner.

## How to help me (instructions for the AI reading this)
- Assume I am a beginner. Give exact steps and FULL replacement files, never diffs.
- I edit files in the GitHub web editor on my phone (pencil icon > select all > paste > commit).
- I cannot run commands locally. Builds happen in GitHub Actions.
- No heavy engines (Bevy, Unity, Godot). Keep RAM/CPU low.
- Keep answers short (mobile screen). Say clearly whether code was compiled or only read.

## Tech stack
- Rust + macroquad 0.4 (OpenGL, miniquad, Android supported)
- 640x360 internal render target, nearest filter, letterboxed to the screen
- Fixed 60 Hz logic step, rendering interpolated between steps (smooth on 90/120 Hz phones)
- Custom tile AABB collision (sub-stepped, no physics engine)
- Planned: hecs (ECS), Tiled/LDtk maps, quad-snd audio, texture atlases

## Repo structure
- Cargo.toml
- src/main.rs      (whole game, one file for now)
- assets/hero_idle.png (128x128 RGBA hero sprite, drawn at 38x38) and .gitkeep
- sign.sh          (re-signs the APK in CI)
- .github/workflows/build.yml
- CONTEXT.md, README.md

## Current features (src/main.rs)
- Game states: Menu, Controls, Playing, Paused
- Title screen (New Game, disabled Continue, Controls), controls screen (touch + keyboard), pause screen
- Touch UI: left, right, big jump button, top-right pause button; multi-touch; mouse + keyboard for desktop
- Movement: acceleration/friction, coyote time, jump buffer, variable jump height, sub-stepped collision
- Polish: render interpolation, frame-rate independent camera, camera snap at start,
  squash/stretch on jump and landing, run bob, lean, idle breathing, tile edge shading,
  floating motes, parallax pillars, 0.2 s input lock after menu taps
- Sprite fallback: if hero_idle.png fails to load, a white box is drawn instead of crashing
- Map: 80x30 tiles generated in code, only visible tiles drawn

## Build pipeline (works, do not change lightly)
- GitHub Actions runs on every push, inside Docker image notfl3/cargo-apk
- Command: rustup update stable && rustup default stable && rustup target add aarch64-linux-android
  && cargo quad-apk build --release && sh sign.sh
- sign.sh finds apksigner/zipalign, makes a fresh keystore, aligns + signs as hollow.apk
- Artifact "hollow-apk" (zip) -> extract -> install. Takes about 3 minutes.

## Cargo.toml Android section (final working version)
[package.metadata.android]
package_name = "com.example.hollow"
label = "Hollow"
assets = "assets/"
build_targets = ["aarch64-linux-android"]
target_sdk_version = 34
min_sdk_version = 26

[package.metadata.android.activity_attributes]
"android:screenOrientation" = "landscape"
"android:exported" = "true"

## Problems already solved (do not repeat)
1. A file named "main. rs" (with a space) made Cargo find no targets.
2. Old Rust in the Docker image broke the fontdue crate -> fixed by rustup update stable.
3. "android_version = 29" caused a TOML type error -> removed.
4. Play Protect blocked an old target SDK -> target_sdk_version = 34 + v2 signing in sign.sh.
5. "App not installed" -> added android:exported = true.
6. The signing key is regenerated every build, so the OLD app must be uninstalled before installing a new build.
7. Pasting into build.yml once left garbled lines and builds stopped starting. Always replace the whole file.

## Known limitations / TODO
- No audio yet (check Android support of the audio crate; quad-snd is macroquad-native)
- No save system (Continue is disabled), no enemies, combat or abilities
- Android back gesture is not handled
- App does not auto-pause when sent to the background
- Signing key changes each build (idea: commit one permanent keystore so updates install over the old app)

## Roadmap
1. Permanent signing key, then sword attack with hitbox, enemy AI, health, knockback
2. Room transitions and map loading (Tiled/LDtk)
3. Abilities that gate areas (dash, double jump)
4. Sprites with texture atlases (walk/jump frames), audio, save system, bosses
