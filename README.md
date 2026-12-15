# Hollow

A small 2D metroidvania prototype written in Rust with macroquad, built to run
smoothly on low-end Android phones and PCs.

Features

• Responsive platforming (coyote time, jump buffering, variable jump height)
• Sword combat with hit-stop, screen shake and particle effects
• Patrolling enemies, a health system and a death/restart flow
• Touch controls and keyboard support
• Adapts to any screen shape; sharp UI text at native resolution

Controls

Action	Touch	Keyboard
Move	left / right buttons	A / D or arrow keys
Jump	big button	Space / Z / Up
Attack	sword button	X / J
Pause	top-right button	Esc / P

Build

• Desktop: cargo run --release
• Android: pushing to GitHub runs the workflow in .github/workflows/build.yml, which produces an APK
as the hollow-apk artifact.

Credits

UI font: Cinzel (SIL Open Font License).