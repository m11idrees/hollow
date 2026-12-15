use macroquad::prelude::*;

// ---------- constants ----------
const W: f32 = 640.0; // internal resolution
const H: f32 = 360.0;
const TILE: f32 = 16.0;
const DT: f32 = 1.0 / 60.0; // fixed logic step
const MAX_STEPS: u32 = 5; // max logic steps per frame (avoids spiral of death)

const MAX_SPEED: f32 = 155.0;
const ACCEL: f32 = 1800.0;
const FRICTION: f32 = 2200.0;
const GRAVITY: f32 = 900.0;
const JUMP_FORCE: f32 = -430.0;
const MAX_FALL: f32 = 480.0;
const COYOTE: f32 = 0.12;
const BUFFER: f32 = 0.14;
const STEP: f32 = 4.0; // max movement per collision sub-step

const PURPLE: Color = Color::new(0.66, 0.32, 0.95, 1.0);
const ASH: Color = Color::new(0.78, 0.76, 0.82, 1.0);
const DARK: Color = Color::new(0.035, 0.03, 0.045, 1.0);

#[derive(Clone, Copy, PartialEq)]
enum GameState {
    Menu,
    Playing,
    Paused,
    Controls,
}

// ---------- map ----------
struct Map {
    w: usize,
    h: usize,
    tiles: Vec<u8>,
}

impl Map {
    fn demo() -> Self {
        let (w, h) = (80, 30);
        let mut m = Self { w, h, tiles: vec![0; w * h] };

        for x in 0..w {
            m.set(x, h - 1, 1);
            m.set(x, h - 2, 1);
        }
        for y in 0..h {
            m.set(0, y, 1);
            m.set(w - 1, y, 1);
        }
        for x in 10..16 { m.set(x, h - 6, 1); }
        for x in 20..26 { m.set(x, h - 9, 1); }
        for x in 30..38 { m.set(x, h - 12, 1); }
        for x in 44..50 { m.set(x, h - 8, 1); }
        for y in (h - 6)..(h - 2) {
            m.set(58, y, 1);
            m.set(59, y, 1);
        }
        for x in 62..70 { m.set(x, h - 11, 1); }
        m
    }

    fn set(&mut self, x: usize, y: usize, v: u8) {
        self.tiles[y * self.w + x] = v;
    }

    fn solid(&self, x: i32, y: i32) -> bool {
        if x < 0 || x >= self.w as i32 || y < 0 {
            return true;
        }
        if y >= self.h as i32 {
            return false;
        }
        self.tiles[y as usize * self.w + x as usize] == 1
    }

    // true only for a real, empty tile inside the map (used for edge shading)
    fn open(&self, x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && x < self.w as i32
            && y < self.h as i32
            && self.tiles[y as usize * self.w + x as usize] == 0
    }
}

// ---------- player ----------
struct Player {
    pos: Vec2,
    prev: Vec2, // position before the last logic step (for smooth rendering)
    vel: Vec2,
    size: Vec2,
    on_ground: bool,
    coyote: f32,
    buffer: f32,
    facing: f32,
    land: f32,    // landing squash amount (0..1)
    stretch: f32, // jump stretch amount (0..1)
    anim: f32,    // run cycle phase
}

impl Player {
    fn new() -> Self {
        let pos = vec2(40.0, 300.0);
        Self {
            pos,
            prev: pos,
            vel: Vec2::ZERO,
            size: vec2(12.0, 24.0),
            on_ground: false,
            coyote: 0.0,
            buffer: 0.0,
            facing: 1.0,
            land: 0.0,
            stretch: 0.0,
            anim: 0.0,
        }
    }

    fn collides(&self, map: &Map) -> bool {
        let x0 = (self.pos.x / TILE).floor() as i32;
        let x1 = ((self.pos.x + self.size.x - 0.001) / TILE).floor() as i32;
        let y0 = (self.pos.y / TILE).floor() as i32;
        let y1 = ((self.pos.y + self.size.y - 0.001) / TILE).floor() as i32;

        for y in y0..=y1 {
            for x in x0..=x1 {
                if map.solid(x, y) {
                    return true;
                }
            }
        }
        false
    }

    fn move_axis(&mut self, map: &Map, amount: f32, horizontal: bool) {
        if amount.abs() < 0.0001 {
            return;
        }
        let steps = (amount.abs() / STEP).ceil().max(1.0) as i32;
        let part = amount / steps as f32;

        for _ in 0..steps {
            if horizontal {
                self.pos.x += part;
            } else {
                self.pos.y += part;
            }

            if self.collides(map) {
                if horizontal {
                    self.pos.x -= part;
                    self.vel.x = 0.0;
                } else {
                    self.pos.y -= part;
                    if part > 0.0 {
                        self.on_ground = true;
                    }
                    self.vel.y = 0.0;
                }
                break;
            }
        }
    }

    fn update(&mut self, map: &Map, dir: f32, jump_pressed: bool, jump_held: bool) {
        self.prev = self.pos;
        let was_ground = self.on_ground;

        self.land = (self.land - 4.0 * DT).max(0.0);
        self.stretch = (self.stretch - 5.0 * DT).max(0.0);

        self.coyote = if self.on_ground { COYOTE } else { (self.coyote - DT).max(0.0) };
        self.buffer = if jump_pressed { BUFFER } else { (self.buffer - DT).max(0.0) };

        if dir != 0.0 {
            self.vel.x += dir * ACCEL * DT;
            self.vel.x = self.vel.x.clamp(-MAX_SPEED, MAX_SPEED);
            self.facing = dir;
        } else if self.vel.x > 0.0 {
            self.vel.x = (self.vel.x - FRICTION * DT).max(0.0);
        } else {
            self.vel.x = (self.vel.x + FRICTION * DT).min(0.0);
        }

        if self.buffer > 0.0 && self.coyote > 0.0 {
            self.vel.y = JUMP_FORCE;
            self.buffer = 0.0;
            self.coyote = 0.0;
            self.on_ground = false;
            self.stretch = 1.0;
        }

        // releasing jump early = shorter hop
        if !jump_held && self.vel.y < -200.0 {
            self.vel.y = -200.0;
        }

        self.vel.y = (self.vel.y + GRAVITY * DT).min(MAX_FALL);
        let fall_speed = self.vel.y;

        self.on_ground = false;
        self.move_axis(map, self.vel.y * DT, false);
        self.move_axis(map, self.vel.x * DT, true);

        // ground probe
        self.pos.y += 1.0;
        if self.collides(map) {
            self.on_ground = true;
        }
        self.pos.y -= 1.0;

        if !was_ground && self.on_ground && fall_speed > 120.0 {
            self.land = (fall_speed / MAX_FALL).clamp(0.0, 1.0);
        }
        if self.on_ground {
            self.anim += self.vel.x.abs() * DT * 0.03;
        }

        // fell into a pit: respawn
        if self.pos.y > map.h as f32 * TILE + 100.0 {
            *self = Player::new();
        }
    }
}

// ---------- input helpers ----------
struct Pt {
    pos: Vec2,
    started: bool,
}

fn pointers() -> Vec<Pt> {
    let mut v = Vec::new();
    for t in touches() {
        if t.phase != TouchPhase::Ended && t.phase != TouchPhase::Cancelled {
            v.push(Pt { pos: t.position, started: t.phase == TouchPhase::Started });
        }
    }
    if is_mouse_button_down(MouseButton::Left) {
        let (x, y) = mouse_position();
        v.push(Pt {
            pos: vec2(x, y),
            started: is_mouse_button_pressed(MouseButton::Left),
        });
    }
    v
}

fn screen_to_game(p: Vec2) -> Option<Vec2> {
    let scale = (screen_width() / W).min(screen_height() / H);
    if scale <= 0.0 {
        return None;
    }
    let ox = (screen_width() - W * scale) * 0.5;
    let oy = (screen_height() - H * scale) * 0.5;
    let q = (p - vec2(ox, oy)) / scale;
    if q.x >= 0.0 && q.x <= W && q.y >= 0.0 && q.y <= H {
        Some(q)
    } else {
        None
    }
}

fn pointer_pressed() -> Option<Vec2> {
    if is_mouse_button_pressed(MouseButton::Left) {
        let (x, y) = mouse_position();
        return screen_to_game(vec2(x, y));
    }
    for t in touches() {
        if t.phase == TouchPhase::Started {
            return screen_to_game(t.position);
        }
    }
    None
}

fn button_rects() -> (Rect, Rect, Rect) {
    let sh = screen_height();
    let sw = screen_width();
    let s = (sh * 0.24).max(90.0);
    let m = s * 0.35;
    let y = sh - s - m;
    (
        Rect::new(m, y, s, s),
        Rect::new(m * 2.0 + s, y, s, s),
        Rect::new(sw - s * 1.3 - m, y - s * 0.1, s * 1.3, s * 1.3),
    )
}

fn pause_rect() -> Rect {
    let s = (screen_height() * 0.11).max(44.0);
    let m = s * 0.45;
    Rect::new(screen_width() - s - m, m, s, s)
}

fn menu_rect(y: f32) -> Rect {
    Rect::new(235.0, y, 170.0, 34.0)
}

// ---------- drawing ----------
fn draw_center(text: &str, y: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, W * 0.5 - d.width * 0.5, y, size, color);
}

fn draw_frame() {
    let line = Color::new(0.75, 0.72, 0.82, 0.3);
    draw_rectangle_lines(12.0, 12.0, W - 24.0, H - 24.0, 1.0, Color::new(0.75, 0.72, 0.82, 0.25));
    draw_line(28.0, 42.0, 120.0, 42.0, 1.0, line);
    draw_line(520.0, 42.0, 612.0, 42.0, 1.0, line);
    draw_circle(320.0, 26.0, 2.0, PURPLE);
}

fn draw_menu_button(text: &str, y: f32, selected: bool, enabled: bool) {
    let r = menu_rect(y);
    if selected {
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.35, 0.15, 0.48, 0.35));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, PURPLE);
        draw_rectangle(r.x + 5.0, r.y + 5.0, 2.0, r.h - 10.0, PURPLE);
    } else {
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, Color::new(0.8, 0.8, 0.85, 0.25));
    }
    let c = if enabled { ASH } else { Color::new(0.78, 0.76, 0.82, 0.35) };
    draw_center(text, y + 23.0, 18.0, c);
}

fn draw_menu() {
    clear_background(DARK);
    draw_frame();
    draw_circle_lines(320.0, 105.0, 72.0, 2.0, ASH);
    draw_circle_lines(320.0, 105.0, 60.0, 1.0, Color::new(0.7, 0.65, 0.75, 0.35));
    draw_center("H O L L O W", 105.0, 40.0, WHITE);
    draw_center("A KINGDOM BURIED IN SILENCE", 128.0, 10.0, PURPLE);
    draw_menu_button("NEW GAME", 175.0, true, true);
    draw_menu_button("CONTINUE", 217.0, false, false);
    draw_center("NO SAVE DATA", 264.0, 9.0, Color::new(0.5, 0.48, 0.55, 0.8));
    draw_menu_button("CONTROLS", 282.0, false, true);
    draw_center("A DARKNESS WAITS BELOW", 333.0, 10.0, Color::new(0.55, 0.52, 0.6, 0.8));
}

fn draw_controls() {
    clear_background(DARK);
    draw_frame();
    draw_center("CONTROLS", 78.0, 30.0, WHITE);
    draw_center("TOUCH", 112.0, 11.0, PURPLE);
    draw_center("LEFT / RIGHT BUTTONS    MOVE", 136.0, 14.0, ASH);
    draw_center("BIG RIGHT BUTTON    JUMP  (HOLD = HIGHER)", 158.0, 14.0, ASH);
    draw_center("TOP-RIGHT BUTTON    PAUSE", 180.0, 14.0, ASH);
    draw_center("KEYBOARD", 210.0, 11.0, PURPLE);
    draw_center("MOVE  A / D     JUMP  SPACE / Z / UP     PAUSE  ESC / P", 232.0, 12.0, ASH);
    draw_menu_button("BACK", 292.0, true, true);
}

fn draw_pause() {
    draw_rectangle(0.0, 0.0, W, H, Color::new(0.0, 0.0, 0.0, 0.78));
    draw_center("PAUSED", 112.0, 34.0, WHITE);
    draw_center("THE WORLD HOLDS ITS BREATH", 135.0, 10.0, PURPLE);
    draw_menu_button("RESUME", 170.0, true, true);
    draw_menu_button("MAIN MENU", 220.0, false, true);
}

fn draw_touch_button(r: Rect, held: bool) {
    let a = if held { 0.40 } else { 0.18 };
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.65, 0.35, 0.85, a));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, Color::new(0.85, 0.75, 0.95, 0.5));
}

fn draw_touch_ui(lb: Rect, rb: Rect, jb: Rect, pb: Rect, left: bool, right: bool, jump: bool) {
    draw_touch_button(lb, left);
    draw_touch_button(rb, right);
    draw_touch_button(jb, jump);
    draw_touch_button(pb, false);

    let c = Color::new(1.0, 1.0, 1.0, 0.8);
    let (lc, rc) = (lb.center(), rb.center());
    let q = lb.w * 0.22;
    draw_triangle(vec2(lc.x - q, lc.y), vec2(lc.x + q, lc.y - q), vec2(lc.x + q, lc.y + q), c);
    draw_triangle(vec2(rc.x + q, rc.y), vec2(rc.x - q, rc.y - q), vec2(rc.x - q, rc.y + q), c);

    let jc = jb.center();
    let d = measure_text("JUMP", None, (jb.w * 0.25) as u16, 1.0);
    draw_text("JUMP", jc.x - d.width * 0.5, jc.y + jb.w * 0.08, jb.w * 0.25, c);

    // pause icon: two bars
    let bw = pb.w * 0.13;
    let bh = pb.h * 0.46;
    let cy = pb.y + pb.h * 0.5 - bh * 0.5;
    draw_rectangle(pb.x + pb.w * 0.5 - bw * 1.6, cy, bw, bh, c);
    draw_rectangle(pb.x + pb.w * 0.5 + bw * 0.6, cy, bw, bh, c);
}

fn draw_tile(map: &Map, tx: usize, ty: usize, cam: Vec2) {
    let x = tx as f32 * TILE - cam.x;
    let y = ty as f32 * TILE - cam.y;
    let (ix, iy) = (tx as i32, ty as i32);

    // cheap per-tile variation
    let hsh = ((tx as u32).wrapping_mul(73856093) ^ (ty as u32).wrapping_mul(19349663)) % 100;
    let shade = 0.095 + (hsh as f32 / 100.0) * 0.035;
    draw_rectangle(x, y, TILE, TILE, Color::new(shade, shade * 0.95, shade * 1.2, 1.0));

    // light only on exposed edges (interior tiles stay one clean block)
    if map.open(ix, iy - 1) {
        draw_rectangle(x, y, TILE, 2.0, Color::new(0.42, 0.38, 0.50, 1.0));
        draw_rectangle(x, y + 2.0, TILE, 1.0, Color::new(0.65, 0.32, 0.95, 0.35));
    }
    if map.open(ix - 1, iy) {
        draw_rectangle(x, y, 1.0, TILE, Color::new(0.30, 0.28, 0.36, 1.0));
    }
    if map.open(ix + 1, iy) {
        draw_rectangle(x + TILE - 1.0, y, 1.0, TILE, Color::new(0.06, 0.055, 0.08, 1.0));
    }
    if map.open(ix, iy + 1) {
        draw_rectangle(x, y + TILE - 2.0, TILE, 2.0, Color::new(0.05, 0.045, 0.07, 1.0));
    }
    if hsh % 5 == 0 {
        draw_line(x + 4.0, y + 6.0, x + 9.0, y + 9.0, 1.0, Color::new(0.04, 0.035, 0.055, 0.8));
        draw_line(x + 9.0, y + 9.0, x + 8.0, y + 13.0, 1.0, Color::new(0.04, 0.035, 0.055, 0.8));
    }
}

fn draw_player(p: &Player, pos: Vec2, cam: Vec2, hero: &Option<Texture2D>) {
    let x = pos.x.round() - cam.x;
    let y = pos.y.round() - cam.y;

    let running = p.on_ground && p.vel.x.abs() > 20.0;
    let bob = if running { (p.anim * std::f32::consts::TAU).sin().abs() * 1.5 } else { 0.0 };
    let breathe = if p.on_ground && !running { (get_time() as f32 * 2.2).sin() * 0.012 } else { 0.0 };

    let sx = 1.0 + 0.20 * p.land - 0.10 * p.stretch;
    let sy = 1.0 - 0.20 * p.land + 0.14 * p.stretch + breathe;
    let (w, h) = (38.0 * sx, 38.0 * sy);

    // anchor: centre of the hitbox, a little below the feet (sprite padding)
    let cx = x + p.size.x * 0.5;
    let bottom = y + 28.0 - bob;
    let lean = (p.vel.x / MAX_SPEED) * 0.07;

    match hero {
        Some(tex) => draw_texture_ex(
            tex,
            cx - w * 0.5,
            bottom - h,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(w, h)),
                flip_x: p.facing < 0.0,
                rotation: lean,
                ..Default::default()
            },
        ),
        None => draw_rectangle(x, y, p.size.x, p.size.y, WHITE), // fallback if the image is missing
    }
}

fn draw_world(map: &Map, player: &Player, pos: Vec2, cam: Vec2, hero: &Option<Texture2D>) {
    clear_background(Color::from_rgba(8, 7, 12, 255));
    let t = get_time() as f32;

    // far parallax pillars
    for i in 0..8 {
        let x = i as f32 * 100.0 - cam.x * 0.25;
        let base = 310.0 - cam.y * 0.15;
        let c = Color::new(0.045, 0.04, 0.055, 1.0);
        draw_rectangle(x, base - 85.0, 25.0, 85.0, c);
        draw_triangle(vec2(x - 5.0, base - 85.0), vec2(x + 12.0, base - 120.0), vec2(x + 30.0, base - 85.0), c);
    }

    // only the visible tiles
    let tx0 = (cam.x / TILE).floor().max(0.0) as usize;
    let tx1 = (((cam.x + W) / TILE).ceil() as usize + 1).min(map.w);
    let ty0 = (cam.y / TILE).floor().max(0.0) as usize;
    let ty1 = (((cam.y + H) / TILE).ceil() as usize + 1).min(map.h);
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            if map.tiles[ty * map.w + tx] == 1 {
                draw_tile(map, tx, ty, cam);
            }
        }
    }

    // drifting purple motes
    for i in 0..7 {
        let fi = i as f32;
        let x = 90.0 + fi * 130.0 - cam.x;
        let y = 255.0 - (fi % 3.0) * 55.0 - cam.y + (t * 0.8 + fi).sin() * 4.0;
        let a = 0.5 + 0.25 * (t * 1.3 + fi * 2.0).sin();
        draw_triangle(vec2(x, y - 5.0), vec2(x - 3.0, y + 3.0), vec2(x + 3.0, y + 3.0), Color::new(0.65, 0.3, 0.9, a));
    }

    draw_player(player, pos, cam, hero);
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Hollow".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: false,
        ..Default::default()
    }
}

fn cam_target(pos: Vec2, size: Vec2, map: &Map) -> Vec2 {
    let t = pos + size / 2.0 - vec2(W / 2.0, H / 2.0);
    vec2(
        t.x.clamp(0.0, (map.w as f32 * TILE - W).max(0.0)),
        t.y.clamp(0.0, (map.h as f32 * TILE - H).max(0.0)),
    )
}

#[macroquad::main(window_conf)]
async fn main() {
    // Android reads from the packaged assets root; this also fixes desktop paths.
    macroquad::file::set_pc_assets_folder("assets");
    // If the image is missing the game still runs (white box) instead of crashing.
    let hero: Option<Texture2D> = load_texture("hero_idle.png").await.ok();
    if let Some(h) = &hero {
        h.set_filter(FilterMode::Linear);
    }

    let map = Map::demo();
    let mut player = Player::new();
    let mut render_pos = player.pos;
    let mut cam_pos = cam_target(player.pos, player.size, &map);
    let rt = render_target(W as u32, H as u32);
    rt.texture.set_filter(FilterMode::Nearest);

    let mut state = GameState::Menu;
    let mut acc = 0.0_f32;
    let mut jump_pressed = false;
    let mut input_lock = 0.0_f32; // ignore touches briefly after a menu tap

    loop {
        let dt = get_frame_time().min(0.1);
        let pressed = pointer_pressed();
        let pts = pointers();
        let (lb, rb, jb) = button_rects();
        let pb = pause_rect();
        let (mut left_t, mut right_t, mut jump_t) = (false, false, false);

        match state {
            GameState::Menu => {
                let start = is_key_pressed(KeyCode::Enter)
                    || is_key_pressed(KeyCode::Space)
                    || pressed.map_or(false, |p| menu_rect(175.0).contains(p));
                if start {
                    player = Player::new();
                    render_pos = player.pos;
                    cam_pos = cam_target(player.pos, player.size, &map);
                    acc = 0.0;
                    jump_pressed = false;
                    input_lock = 0.2;
                    state = GameState::Playing;
                } else if pressed.map_or(false, |p| menu_rect(282.0).contains(p)) {
                    state = GameState::Controls;
                }
            }
            GameState::Controls => {
                if is_key_pressed(KeyCode::Escape)
                    || is_key_pressed(KeyCode::Backspace)
                    || pressed.map_or(false, |p| menu_rect(292.0).contains(p))
                {
                    state = GameState::Menu;
                }
            }
            GameState::Paused => {
                if is_key_pressed(KeyCode::Escape)
                    || is_key_pressed(KeyCode::P)
                    || pressed.map_or(false, |p| menu_rect(170.0).contains(p))
                {
                    acc = 0.0;
                    input_lock = 0.2;
                    state = GameState::Playing;
                } else if pressed.map_or(false, |p| menu_rect(220.0).contains(p)) {
                    state = GameState::Menu;
                }
            }
            GameState::Playing => {
                input_lock = (input_lock - dt).max(0.0);
                let active = input_lock <= 0.0;
                let pause_tap = active && pts.iter().any(|p| p.started && pb.contains(p.pos));

                if pause_tap || is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) {
                    state = GameState::Paused;
                    jump_pressed = false;
                } else {
                    if active {
                        left_t = pts.iter().any(|p| lb.contains(p.pos));
                        right_t = pts.iter().any(|p| rb.contains(p.pos));
                        jump_t = pts.iter().any(|p| jb.contains(p.pos));
                        if pts.iter().any(|p| p.started && jb.contains(p.pos)) {
                            jump_pressed = true;
                        }
                    }
                    if is_key_pressed(KeyCode::Space)
                        || is_key_pressed(KeyCode::Z)
                        || is_key_pressed(KeyCode::Up)
                    {
                        jump_pressed = true;
                    }
                    let jump_held = jump_t
                        || is_key_down(KeyCode::Space)
                        || is_key_down(KeyCode::Z)
                        || is_key_down(KeyCode::Up);

                    let mut dir = 0.0;
                    if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) || left_t {
                        dir -= 1.0;
                    }
                    if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) || right_t {
                        dir += 1.0;
                    }

                    acc += dt;
                    let mut steps = 0;
                    while acc >= DT && steps < MAX_STEPS {
                        player.update(&map, dir, jump_pressed, jump_held);
                        jump_pressed = false;
                        acc -= DT;
                        steps += 1;
                    }
                    if steps == MAX_STEPS {
                        acc = 0.0;
                    }

                    // smooth rendering between logic steps (looks right on 90/120 Hz screens)
                    let alpha = (acc / DT).clamp(0.0, 1.0);
                    render_pos = player.prev + (player.pos - player.prev) * alpha;

                    // frame-rate independent camera smoothing
                    let target = cam_target(render_pos, player.size, &map);
                    cam_pos += (target - cam_pos) * (1.0 - (-9.0 * dt).exp());
                }
            }
        }

        // ----- draw into the low-res render target -----
        let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, W, H));
        camera.render_target = Some(rt.clone());
        set_camera(&camera);

        match state {
            GameState::Menu => draw_menu(),
            GameState::Controls => draw_controls(),
            GameState::Playing | GameState::Paused => {
                let cam = vec2(cam_pos.x.round(), cam_pos.y.round());
                draw_world(&map, &player, render_pos, cam, &hero);
                if state == GameState::Paused {
                    draw_pause();
                }
            }
        }

        // ----- scale to the screen (letterboxed) -----
        set_default_camera();
        clear_background(BLACK);
        let scale = (screen_width() / W).min(screen_height() / H);
        let (dw, dh) = (W * scale, H * scale);
        draw_texture_ex(
            &rt.texture,
            (screen_width() - dw) / 2.0,
            (screen_height() - dh) / 2.0,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(dw, dh)), flip_y: true, ..Default::default() },
        );

        if state == GameState::Playing {
            draw_touch_ui(lb, rb, jb, pb, left_t, right_t, jump_t);
        }

        next_frame().await;
    }
}
