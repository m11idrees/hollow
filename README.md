Hollow

A small 2D gothic metroidvania prototype written in Rust with
macroquad, built to run smoothly on low-end Android
phones and PCs.

Features

• Responsive platforming: coyote time, jump buffering, variable jump height
• Sword combat against a patrolling, chasing enemy (knockback, health, hit window)
• Animated hero: idle, run, jump/fall, sword attack with a painted slash, landing
• Painted cave backdrop with parallax and drifting motes
• Touch controls (multi-touch) and keyboard support
• Adapts to any screen shape without stretching; menus and text are drawn at
native resolution with the Cinzel font
• Pause menu (touch button or Esc / P)

This is an early prototype: one demo map, one enemy, no save system and no
audio yet.

Controls

Action	Touch	Keyboard
Move	left / right buttons	A / D or arrow keys
Jump	big button	Space / Z / Up
Attack	ATTACK button	X / K
Pause	top-right button	Esc / P

Build

• Desktop: cargo run --release (run it from the project folder so the
assets/ folder is found)
• Android: pushing to GitHub runs the workflow in
.github/workflows/build.yml, which produces an APK as the hollow-apk
artifact. Download it, extract the zip, and install hollow.apk.

If the app was installed from an earlier build signed with a different key,
uninstall it first (add the KEYSTORE_B64 secret to keep one permanent key).

Assets

File	Purpose
assets/hero_sheet.png	Hero animation atlas (8 x 6 cells of 188 x 130 px)
assets/hero_idle.png	Launcher icon source and fallback hero image
assets/cave_background(1).jpg	Cave backdrop (keep this exact filename)
assets/cinzel.ttf	UI font (static SemiBold instance of Cinzel)

Missing or unreadable assets never crash the game: it falls back to simpler
visuals and the built-in font.

Only PNG and JPEG images are supported. Keep each image under 4096 px per side.

Credits

UI font: Cinzel (SIL Open Font License).
Artwork: provided by the project author.