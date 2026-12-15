# HOLLOW — PROJECT CONTEXT

Last updated: 2026-12-16

## Project goal
A 2D gothic metroidvania in Rust + Macroquad 0.4, developed entirely from an Android phone through GitHub mobile and GitHub Actions. Developer is a beginner and has no PC.

## Working instructions
- Give beginner-friendly, exact mobile steps.
- For Rust changes, provide complete replacement files, not snippets or diffs.
- Say whether code was compiled/tested; never claim a build passed without evidence.
- Preserve the Android build/signing pipeline unless a change is necessary.
- Avoid heavy engines and unnecessary dependencies.
- Keep performance and asset memory reasonable.

## Visual direction
- Hand-inked gothic fantasy, underground kingdom.
- Primarily black, charcoal, bone-white and muted grey; purple/violet reserved for magic, crystals and important effects.
- Desired environment: richly illustrated cavern, huge violet crystals, layered rock walls, irregular stalactites, ruined arches, roots, ledges and drifting motes.
- Avoid primitive triangle trees, simplistic geometric scenery, flat repeated ground, and weak line-only sword effects.
- Prefer textured painted backgrounds, coherent foreground tiles and actual sprites. Do not describe procedural geometry as professional hand-painted art.

## Stack and architecture
- Rust + Macroquad 0.4 / miniquad; Android ARM64; landscape.
- Fixed 60 Hz game simulation.
- Custom tile AABB collision with sub-stepped movement.
- Render target is 2x the 640x360 logical size, then scaled to the landscape display.
- Multi-touch movement/jump/attack controls; keyboard testing also supported.
- Keep rendering efficient; avoid per-frame heap allocations.

## Repository
- `Cargo.toml`
- `src/main.rs`
- `assets/hero_idle.png`
- `assets/cave_background(1).jpg` (IMPORTANT: exact filename currently in GitHub)
- `.github/workflows/build.yml`
- `sign.sh`
- `make_icon.py`
- `CONTEXT.md`

## Current gameplay in src/main.rs
- Menu, Controls, Playing and Paused states.
- Hero idle texture, facing flip, movement acceleration/friction, coyote time, jump buffer, variable jump height and sub-stepped tile collision.
- One crawling enemy with patrol/chase behaviour, 3 health and knockback.
- Sword attack input by X/K or touch; attack cooldown, one-hit-per-swing hitbox and a purple curved slash ribbon.
- Player health HUD (5 health), enemy contact damage and knockback.
- Touch movement, jump and attack buttons.
- Cave background texture drawn with slight camera parallax; drifting violet motes.
- Procedural tile facets and mineral highlights.
- This remains a prototype: one demo map, a single enemy, static hero sprite, no save system or audio.

## Recent startup-crash diagnosis and fix
- The source attempted to load `cave_background.jpg`, but the actual repository asset is named `cave_background(1).jpg`.
- The old code used `.expect(...)`, so a missing/unreadable background caused a panic during app startup.
- Commit `5b39c09e4711d695f9c49880e3c15734244a1786` updates `src/main.rs` to load the actual filename and use a generated dark fallback texture on load failure.
- This is a targeted fix. It has not yet been confirmed by a new Android build or device test.
- If assets are renamed later, update the filename in `src/main.rs` to exactly match the GitHub assets path. Android paths are case-sensitive.

## Build pipeline — preserve
GitHub Actions on push:
1. Install Pillow and run `make_icon.py`.
2. Download Cinzel font into assets when available.
3. Use `notfl3/cargo-apk` Docker image; update stable Rust; add `aarch64-linux-android`.
4. Run `cargo quad-apk build --release`.
5. Run `sh sign.sh`.
6. Upload `hollow-apk` artifact.

Android metadata currently uses package `com.example.hollow`, landscape orientation, target SDK 34 and minimum SDK 26. `android:exported = true` is required.

Signing uses `KEYSTORE_B64` when configured. If a temporary key is generated, the old app may need uninstalling before installing a new APK.

## Known limitations / next priorities
- Confirm the startup-fix build and verify the game opens on Android.
- Improve the artwork quality with layered illustrated assets rather than triangle/primitive scenery.
- Improve sword animation without degrading the existing curved slash.
- Add animated hero and enemy sprites.
- Add multiple enemies, rooms, checkpoints, save system, audio and bosses later.

## Lessons learned
- Use `rustup update stable` in the Docker build.
- Do not add `android_version` to Cargo.toml.
- Keep target SDK 34 and `android:exported = true`.
- Do not partially edit build.yml from mobile; replace the whole file only when necessary.
- Verify exact asset filenames in GitHub before changing texture loaders.
