use macroquad::prelude::*;

const W: f32 = 640.0;
const H: f32 = 360.0;
const TILE: f32 = 16.0;
const DT: f32 = 1.0 / 60.0;

const MAX_SPEED: f32 = 155.0;
const ACCEL: f32 = 1800.0;
const FRICTION: f32 = 2200.0;
const GRAVITY: f32 = 900.0;
const JUMP_FORCE: f32 = -430.0;
const MAX_FALL: f32 = 480.0;
const COYOTE: f32 = 0.12;
const BUFFER: f32 = 0.14;
const STEP: f32 = 4.0;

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

struct Map {
    w: usize,
    h: usize,
    tiles: Vec<u8>,
}

impl Map {
    fn demo() -> Self {
        let (w, h) = (80, 30);
        let mut m = Self {
            w,
            h,
            tiles: vec![0; w * h],
        };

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
}

struct Player {
    pos: Vec2,
    vel: Vec2,
    size: Vec2,
    on_ground: bool,
    coyote: f32,
    buffer: f32,
    facing: f32,
    health: i32,
    invuln: f32,
    attack_active: f32,
    attack_cooldown: f32,
    attack_hit: bool,
}

impl Player {
    fn new() -> Self {
        Self {
            pos: vec2(40.0, 300.0),
            vel: Vec2::ZERO,
            size: vec2(12.0, 24.0),
            on_ground: false,
            coyote: 0.0,
            buffer: 0.0,
            facing: 1.0,
            health: 5,
            invuln: 0.0,
            attack_active: 0.0,
            attack_cooldown: 0.0,
            attack_hit: false,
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

    fn update(
        &mut self,
        map: &Map,
        dir: f32,
        jump_pressed: bool,
        jump_held: bool,
        attack_pressed: bool,
    ) {
        self.invuln = (self.invuln - DT).max(0.0);
        self.attack_active = (self.attack_active - DT).max(0.0);
        self.attack_cooldown = (self.attack_cooldown - DT).max(0.0);

        if attack_pressed && self.attack_cooldown <= 0.0 {
            self.attack_active = 0.18;
            self.attack_cooldown = 0.32;
            self.attack_hit = false;
        }

        if self.on_ground {
            self.coyote = COYOTE;
        } else {
            self.coyote = (self.coyote - DT).max(0.0);
        }

        if jump_pressed {
            self.buffer = BUFFER;
        } else {
            self.buffer = (self.buffer - DT).max(0.0);
        }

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
        }

        if !jump_held && self.vel.y < -200.0 {
            self.vel.y = -200.0;
        }

        self.vel.y = (self.vel.y + GRAVITY * DT).min(MAX_FALL);

        self.on_ground = false;
        self.move_axis(map, self.vel.y * DT, false);
        self.move_axis(map, self.vel.x * DT, true);

        // Ground probe.
        self.pos.y += 1.0;
        if self.collides(map) {
            self.on_ground = true;
        }
        self.pos.y -= 1.0;

        if self.pos.y > map.h as f32 * TILE + 100.0 {
            *self = Player::new();
        }
    }
}

struct Enemy {
    pos: Vec2,
    size: Vec2,
    health: i32,
    facing: f32,
    patrol_dir: f32,
    hurt_timer: f32,
    attack_timer: f32,
    alive: bool,
}

impl Enemy {
    fn new() -> Self {
        Self {
            pos: vec2(310.0, 424.0),
            size: vec2(18.0, 24.0),
            health: 3,
            facing: -1.0,
            patrol_dir: 1.0,
            hurt_timer: 0.0,
            attack_timer: 0.0,
            alive: true,
        }
    }

    fn update(&mut self, player: &Player) {
        if !self.alive {
            return;
        }

        self.hurt_timer = (self.hurt_timer - DT).max(0.0);
        self.attack_timer = (self.attack_timer - DT).max(0.0);

        let dx = player.pos.x - self.pos.x;
        let dy = (player.pos.y - self.pos.y).abs();

        if dx.abs() < 150.0 && dy < 55.0 {
            self.facing = if dx >= 0.0 { 1.0 } else { -1.0 };

            if dx.abs() > 23.0 {
                self.pos.x += self.facing * 52.0 * DT;
            }
        } else {
            self.pos.x += self.patrol_dir * 32.0 * DT;

            if self.pos.x < 270.0 {
                self.pos.x = 270.0;
                self.patrol_dir = 1.0;
            } else if self.pos.x > 390.0 {
                self.pos.x = 390.0;
                self.patrol_dir = -1.0;
            }

            self.facing = self.patrol_dir;
        }

        self.pos.x = self.pos.x.clamp(260.0, 400.0);
    }

    fn damage(&mut self, direction: f32) {
        if !self.alive || self.hurt_timer > 0.0 {
            return;
        }

        self.health -= 1;
        self.hurt_timer = 0.24;
        self.pos.x += direction * 13.0;

        if self.health <= 0 {
            self.alive = false;
        }
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w
        && a.x + a.w > b.x
        && a.y < b.y + b.h
        && a.y + a.h > b.y
}

struct Pt {
    pos: Vec2,
    started: bool,
}

fn pointers() -> Vec<Pt> {
    let mut v = Vec::new();

    for t in touches() {
        if t.phase != TouchPhase::Ended && t.phase != TouchPhase::Cancelled {
            v.push(Pt {
                pos: t.position,
                started: t.phase == TouchPhase::Started,
            });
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
    if scale <= 0.0 { return None; }

    let ox = (screen_width() - W * scale) * 0.5;
    let oy = (screen_height() - H * scale) * 0.5;
    let q = (p - vec2(ox, oy)) / scale;

    if q.x >= 0.0 && q.x <= W && q.y >= 0.0 && q.y <= H {
        Some(q)
    } else {
        None
    }
}

fn menu_rect(y: f32) -> Rect {
    Rect::new(235.0, y, 170.0, 34.0)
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

fn hit(r: Rect, p: Vec2) -> bool {
    r.contains(p)
}

fn draw_center(text: &str, y: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, W * 0.5 - d.width * 0.5, y, size, color);
}

fn draw_frame() {
    draw_rectangle_lines(
        12.0, 12.0, W - 24.0, H - 24.0, 1.0,
        Color::new(0.75, 0.72, 0.82, 0.25),
    );
    draw_line(28.0, 42.0, 120.0, 42.0, 1.0,
        Color::new(0.75, 0.72, 0.82, 0.3));
    draw_line(520.0, 42.0, 612.0, 42.0, 1.0,
        Color::new(0.75, 0.72, 0.82, 0.3));
    draw_circle(320.0, 26.0, 2.0, PURPLE);
}

fn draw_menu_button(text: &str, y: f32, selected: bool) {
    let r = menu_rect(y);
    if selected {
        draw_rectangle(r.x, r.y, r.w, r.h,
            Color::new(0.35, 0.15, 0.48, 0.35));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, PURPLE);
        draw_rectangle(r.x + 5.0, r.y + 5.0, 2.0, r.h - 10.0, PURPLE);
    } else {
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0,
            Color::new(0.8, 0.8, 0.85, 0.25));
    }
    draw_center(text, y + 23.0, 18.0, ASH);
}

fn draw_menu() {
    clear_background(DARK);
    draw_frame();
    draw_circle_lines(320.0, 105.0, 72.0, 2.0, ASH);
    draw_circle_lines(320.0, 105.0, 60.0, 1.0,
        Color::new(0.7, 0.65, 0.75, 0.35));
    draw_center("H O L L O W", 105.0, 40.0, WHITE);
    draw_center("A KINGDOM BURIED IN SILENCE", 128.0, 10.0, PURPLE);
    draw_menu_button("NEW GAME", 175.0, true);
    draw_menu_button("CONTINUE", 217.0, false);
    draw_center("NO SAVE DATA", 264.0, 9.0,
        Color::new(0.5, 0.48, 0.55, 0.8));
    draw_menu_button("CONTROLS", 282.0, false);
    draw_center("A DARKNESS WAITS BELOW", 333.0, 10.0,
        Color::new(0.55, 0.52, 0.6, 0.8));
}

fn draw_controls() {
    clear_background(DARK);
    draw_frame();
    draw_center("CONTROLS", 82.0, 30.0, WHITE);
    draw_center("MOVE       A / D OR ARROW KEYS", 145.0, 15.0, ASH);
    draw_center("JUMP       SPACE / Z / UP", 170.0, 15.0, ASH);
    draw_center("ATTACK     X / K", 200.0, 15.0, ASH);
    draw_center("PAUSE      ESC / P", 230.0, 15.0, ASH);
    draw_center("TOUCH      USE ON-SCREEN BUTTONS", 260.0, 12.0, PURPLE);
    draw_menu_button("BACK", 292.0, true);
}

fn draw_pause() {
    draw_rectangle(0.0, 0.0, W, H, Color::new(0.0, 0.0, 0.0, 0.78));
    draw_center("PAUSED", 112.0, 34.0, WHITE);
    draw_center("THE WORLD HOLDS ITS BREATH", 135.0, 10.0, PURPLE);
    draw_menu_button("RESUME", 170.0, true);
    draw_menu_button("MAIN MENU", 220.0, false);
}

fn button_rects() -> (Rect, Rect, Rect, Rect) {
    let sh = screen_height();
    let sw = screen_width();
    let s = (sh * 0.24).max(90.0);
    let m = s * 0.35;
    let y = sh - s - m;

    (
        Rect::new(m, y, s, s),
        Rect::new(m * 2.0 + s, y, s, s),
        Rect::new(sw - s * 1.3 - m, y - s * 0.1, s * 1.3, s * 1.3),
        Rect::new(sw - s * 2.45 - m, y, s, s),
    )
}

fn draw_button(r: Rect, held: bool) {
    let a = if held { 0.40 } else { 0.18 };
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.65, 0.35, 0.85, a));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0,
        Color::new(0.85, 0.75, 0.95, 0.5));
}

fn tile_noise(x: i32, y: i32, salt: i32) -> f32 {
    let mut n = x.wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(salt.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

fn draw_tile(x: f32, y: f32, tx: i32, ty: i32, exposed_top: bool) {
    // Collision remains a simple 16x16 tile. Artwork is layered and irregular.
    draw_rectangle(x, y, TILE, TILE, Color::new(0.055, 0.048, 0.073, 1.0));
    draw_rectangle(x + 1.0, y + 4.0, TILE - 2.0, TILE - 5.0,
        Color::new(0.105, 0.087, 0.135, 1.0));

    // Uneven slate facets overlap the tile seams so the ground reads as rock,
    // not as a checkerboard of identical squares.
    let n0 = tile_noise(tx, ty, 1);
    let n1 = tile_noise(tx, ty, 2);
    let n2 = tile_noise(tx, ty, 3);
    draw_ellipse(x + 4.0 + n0 * 3.0, y + 7.0 + n1 * 3.0,
        5.0 + n2 * 2.0, 2.2 + n0, 0.0,
        Color::new(0.17, 0.14, 0.21, 0.72));
    draw_ellipse(x + 12.0 - n1 * 2.0, y + 12.0 - n2,
        4.0 + n1, 2.0, 0.0,
        Color::new(0.035, 0.03, 0.048, 0.8));

    if exposed_top {
        // Broken, rounded ledge lip with pale mineral highlights.
        draw_rectangle(x, y, TILE, 2.0, Color::new(0.23, 0.19, 0.29, 1.0));
        draw_ellipse(x + 4.0, y + 1.0, 5.5, 2.0, 0.0,
            Color::new(0.39, 0.32, 0.46, 1.0));
        draw_ellipse(x + 12.0, y + 1.5, 5.0, 2.2, 0.0,
            Color::new(0.30, 0.25, 0.37, 1.0));
        draw_line(x + 1.0, y, x + 6.0 + n0 * 3.0, y - 0.6, 0.8,
            Color::new(0.72, 0.62, 0.77, 0.7));
        draw_line(x + 8.0, y + 1.0, x + 14.0, y + 0.2, 0.65,
            Color::new(0.58, 0.48, 0.66, 0.55));

        // Tiny mineral grains embedded in the top surface.
        if n1 > 0.38 {
            draw_circle(x + 3.0 + n2 * 8.0, y + 3.0, 0.8,
                Color::new(0.82, 0.65, 0.91, 0.72));
        }
        if n2 > 0.68 {
            draw_circle(x + 11.0, y + 4.0, 0.65,
                Color::new(0.67, 0.55, 0.76, 0.65));
        }
    }

    // Fine fractures vary by world tile, so they do not repeat as a pattern.
    let cx = x + 3.0 + n1 * 7.0;
    draw_line(cx, y + 6.0, cx + 2.0, y + 9.0, 0.65,
        Color::new(0.018, 0.014, 0.027, 0.95));
    draw_line(cx + 2.0, y + 9.0, cx + 1.0, y + 12.0, 0.65,
        Color::new(0.018, 0.014, 0.027, 0.95));
    draw_line(x + 9.0, y + 6.0, x + 13.0, y + 5.0, 0.55,
        Color::new(0.55, 0.46, 0.64, 0.28));
}

fn draw_cave_background(cam: Vec2, time: f32, background: &Texture2D) {
    clear_background(Color::from_rgba(10, 8, 17, 255));

    // Authored 16:9 cave painting. Overscan leaves room for a restrained
    // parallax drift without exposing empty edges on the camera movement.
    let parallax_x = cam.x * 0.035;
    let parallax_y = cam.y * 0.018;
    draw_texture_ex(
        background,
        -80.0 - parallax_x,
        -45.0 - parallax_y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(800.0, 450.0)),
            ..Default::default()
        },
    );

    // Keep a few living motes above the painted scene. Positions are
    // deterministic and require no per-frame allocation.
    for i in 0..18 {
        let seed = i as f32;
        let drift_x = (time * (4.0 + seed % 3.0) + seed * 71.0)
            .rem_euclid(W + 40.0);
        let x = drift_x - 20.0;
        let bob = (time * (0.65 + seed * 0.025) + seed).sin() * 10.0;
        let y = 42.0 + (i * 47 % 270) as f32 + bob;
        let pulse = 0.45 + 0.35 * (time * 1.7 + seed).sin().abs();
        let radius = 0.8 + (i % 3) as f32 * 0.45;

        draw_circle(x, y, radius * 3.0,
            Color::new(0.65, 0.25, 0.91, 0.075 * pulse));
        draw_circle(x, y, radius,
            Color::new(0.88, 0.66, 1.0, 0.72 * pulse));
    }
}

fn draw_player(p: &Player, cam: Vec2, hero: &Texture2D) {
    let x = p.pos.x.round() - cam.x;
    let y = p.pos.y.round() - cam.y;

    // The sprite is larger than the collision box for a cloak silhouette.
    draw_texture_ex(
        hero,
        x - 13.0,
        y - 10.0,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(38.0, 38.0)),
            flip_x: p.facing < 0.0,
            ..Default::default()
        },
    );
}

fn draw_enemy(enemy: &Enemy, cam: Vec2) {
    if !enemy.alive {
        return;
    }

    let x = enemy.pos.x - cam.x;
    let y = enemy.pos.y - cam.y;
    let body = if enemy.hurt_timer > 0.0 { PURPLE } else { Color::new(0.22, 0.21, 0.26, 1.0) };

    // Small ink-dark creature with a pale mask and violet eyes.
    draw_ellipse(x + 9.0, y + 22.0, 11.0, 3.0, 0.0,
        Color::new(0.0, 0.0, 0.0, 0.55));
    draw_rectangle(x + 3.0, y + 9.0, 12.0, 13.0, body);
    draw_triangle(vec2(x + 3.0, y + 13.0),
        vec2(x - 2.0, y + 23.0), vec2(x + 8.0, y + 20.0), body);
    draw_triangle(vec2(x + 14.0, y + 13.0),
        vec2(x + 20.0, y + 23.0), vec2(x + 9.0, y + 20.0), body);
    draw_circle(x + 9.0, y + 6.0, 7.0, ASH);
    draw_circle(x + 9.0, y + 6.0, 5.0, Color::new(0.12, 0.10, 0.15, 1.0));
    draw_circle(x + 6.0, y + 6.0, 1.5, PURPLE);
    draw_circle(x + 12.0, y + 6.0, 1.5, PURPLE);

    // Enemy health pips.
    for i in 0..3 {
        let c = if i < enemy.health { PURPLE } else { Color::new(0.22, 0.20, 0.25, 1.0) };
        draw_rectangle(x + i as f32 * 6.0 + 1.0, y - 7.0, 4.0, 2.0, c);
    }
}

fn draw_slash_ribbon(center: Vec2, radius: f32, start: f32, sweep: f32,
                     thickness: f32, color: Color, facing: f32) {
    // A connected polygon ribbon gives a smooth curved blade trail rather
    // than the old three disconnected straight lines.
    let segments = 16;
    for i in 0..segments {
        let a0 = start + sweep * i as f32 / segments as f32;
        let a1 = start + sweep * (i + 1) as f32 / segments as f32;
        let p0 = vec2(a0.cos() * radius * facing, a0.sin() * radius);
        let p1 = vec2(a1.cos() * radius * facing, a1.sin() * radius);
        let q0 = vec2(a0.cos() * (radius - thickness) * facing,
                      a0.sin() * (radius - thickness));
        let q1 = vec2(a1.cos() * (radius - thickness) * facing,
                      a1.sin() * (radius - thickness));
        let v0 = center + p0;
        let v1 = center + p1;
        let u0 = center + q0;
        let u1 = center + q1;
        draw_triangle(v0, v1, u0, color);
        draw_triangle(v1, u1, u0, color);
    }
}

fn draw_sword_effect(player: &Player, cam: Vec2) {
    if player.attack_active <= 0.0 {
        return;
    }

    let x = player.pos.x - cam.x;
    let y = player.pos.y - cam.y;
    let facing = player.facing;
    let center = vec2(x + 7.0 + facing * 8.0, y + 12.0);

    // 0..1 attack progress: arc grows through the swing and fades at recovery.
    let progress = (1.0 - player.attack_active / 0.18).clamp(0.0, 1.0);
    let sweep = (progress * 3.15).clamp(0.12, 3.15);
    let start_angle = -2.05;
    let fade = (1.0 - progress * 0.72).clamp(0.0, 1.0);

    draw_slash_ribbon(center, 35.0, start_angle, sweep, 9.0,
        Color::new(0.62, 0.20, 0.95, 0.20 * fade), facing);
    draw_slash_ribbon(center, 32.0, start_angle, sweep, 4.5,
        Color::new(0.72, 0.34, 1.0, 0.78 * fade), facing);
    draw_slash_ribbon(center, 29.0, start_angle, sweep, 1.8,
        Color::new(0.94, 0.86, 1.0, 0.95 * fade), facing);

    // Bright blade tip and a restrained impact glint near the active phase.
    let tip_angle = start_angle + sweep;
    let tip = center + vec2(tip_angle.cos() * 33.0 * facing,
                            tip_angle.sin() * 33.0);
    draw_circle(tip.x, tip.y, 2.0 * fade, WHITE);
    if progress > 0.35 && progress < 0.78 {
        draw_circle(tip.x, tip.y, 6.0,
            Color::new(0.75, 0.35, 1.0, 0.18));
    }
}

fn draw_health(player: &Player) {
    for i in 0..5 {
        let c = if i < player.health { ASH } else { Color::new(0.25, 0.22, 0.28, 0.8) };
        draw_circle(18.0 + i as f32 * 15.0, 20.0, 5.0, c);
        draw_circle(18.0 + i as f32 * 15.0, 20.0, 2.0, DARK);
    }
}

fn draw_world(map: &Map, player: &Player, enemy: &Enemy, cam: Vec2,
              hero: &Texture2D, background: &Texture2D, time: f32) {
    draw_cave_background(cam, time, background);

    let tx0 = (cam.x / TILE).floor().max(0.0) as usize;
    let tx1 = (((cam.x + W) / TILE).ceil() as usize + 1).min(map.w);
    let ty0 = (cam.y / TILE).floor().max(0.0) as usize;
    let ty1 = (((cam.y + H) / TILE).ceil() as usize + 1).min(map.h);

    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            if map.tiles[ty * map.w + tx] == 1 {
                let exposed_top = !map.solid(tx as i32, ty as i32 - 1);
                draw_tile(
                    tx as f32 * TILE - cam.x,
                    ty as f32 * TILE - cam.y,
                    tx as i32,
                    ty as i32,
                    exposed_top,
                );
            }
        }
    }


    draw_enemy(enemy, cam);
    draw_player(player, cam, hero);
    draw_sword_effect(player, cam);
    draw_health(player);
}

/// Loads a PNG/JPEG from the assets folder WITHOUT ever panicking.
/// (macroquad's own `load_texture` panics if the image can't be decoded,
/// which on Android shows up as "Something went wrong with Hollow".)
async fn load_texture_safe(path: &str) -> Option<Texture2D> {
    let bytes = match macroquad::file::load_file(path).await {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Hollow: could not read {}: {:?}", path, e);
            return None;
        }
    };
    match image::load_from_memory(&bytes) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (w, h) = (rgba.width(), rgba.height());
            if w == 0 || h == 0 || w > 4096 || h > 4096 {
                eprintln!("Hollow: {} has unusable size {}x{}", path, w, h);
                return None;
            }
            Some(Texture2D::from_rgba8(w as u16, h as u16, &rgba.into_raw()))
        }
        Err(e) => {
            eprintln!("Hollow: could not decode {}: {}", path, e);
            None
        }
    }
}

fn solid_texture(w: u16, h: u16, c: Color) -> Texture2D {
    Texture2D::from_image(&Image::gen_image_color(w, h, c))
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

#[macroquad::main(window_conf)]
async fn main() {
    // Android reads from the packaged assets root; this also fixes desktop paths.
    macroquad::file::set_pc_assets_folder("assets");
    let hero = load_texture_safe("hero_idle.png")
        .await
        .unwrap_or_else(|| solid_texture(16, 16, Color::from_rgba(200, 196, 210, 255)));
    hero.set_filter(FilterMode::Linear);

    // GitHub stores this image as cave_background(1).jpg (keep the name exact).
    // If it ever fails to load, a dark generated texture is used instead of crashing.
    let cave_background = load_texture_safe("cave_background(1).jpg")
        .await
        .unwrap_or_else(|| solid_texture(2, 2, Color::from_rgba(16, 12, 24, 255)));
    cave_background.set_filter(FilterMode::Linear);

    let map = Map::demo();
    let mut player = Player::new();
    let mut enemy = Enemy::new();
    // Render at 2x internal resolution for cleaner ink lines and text.
    let rt = render_target((W * 2.0) as u32, (H * 2.0) as u32);
    rt.texture.set_filter(FilterMode::Linear);

    let mut state = GameState::Menu;
    let mut cam_pos = Vec2::ZERO;
    let mut acc = 0.0;
    let mut jump_pressed = false;
    let mut attack_queued = false;
    let mut world_time = 0.0_f32;

    loop {
        let dt = get_frame_time().min(0.1);
        if state == GameState::Playing {
            world_time += dt;
        }
        let pressed = pointer_pressed();

        if state == GameState::Menu {
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                player = Player::new();
                enemy = Enemy::new();
                cam_pos = Vec2::ZERO;
                state = GameState::Playing;
            }

            if let Some(p) = pressed {
                if hit(menu_rect(175.0), p) {
                    player = Player::new();
                    cam_pos = Vec2::ZERO;
                    state = GameState::Playing;
                } else if hit(menu_rect(282.0), p) {
                    state = GameState::Controls;
                }
            }
        } else if state == GameState::Controls {
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Backspace) {
                state = GameState::Menu;
            }
            if let Some(p) = pressed {
                if hit(menu_rect(292.0), p) {
                    state = GameState::Menu;
                }
            }
        } else if state == GameState::Playing {
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) {
                state = GameState::Paused;
            }
        } else if state == GameState::Paused {
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) {
                state = GameState::Playing;
            }
            if let Some(p) = pressed {
                if hit(menu_rect(170.0), p) {
                    state = GameState::Playing;
                } else if hit(menu_rect(220.0), p) {
                    state = GameState::Menu;
                }
            }
        }

        if state == GameState::Playing {
            let (lb, rb, jb, ab) = button_rects();
            let pts = pointers();

            let left_t = pts.iter().any(|p| lb.contains(p.pos));
            let right_t = pts.iter().any(|p| rb.contains(p.pos));
            let jump_t = pts.iter().any(|p| jb.contains(p.pos));
            let jump_t_start = pts.iter().any(|p| p.started && jb.contains(p.pos));
            let attack_t_start = pts.iter().any(|p| p.started && ab.contains(p.pos));
            if is_key_pressed(KeyCode::X)
                || is_key_pressed(KeyCode::K)
                || attack_t_start
            {
                attack_queued = true;
            }

            if is_key_pressed(KeyCode::Space)
                || is_key_pressed(KeyCode::Z)
                || is_key_pressed(KeyCode::Up)
                || jump_t_start
            {
                jump_pressed = true;
            }

            let jump_held =
                is_key_down(KeyCode::Space)
                || is_key_down(KeyCode::Z)
                || is_key_down(KeyCode::Up)
                || jump_t;

            let mut dir = 0.0;
            if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) || left_t {
                dir -= 1.0;
            }
            if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) || right_t {
                dir += 1.0;
            }

            acc += dt;
            while acc >= DT {
                player.update(&map, dir, jump_pressed, jump_held, attack_queued);
                enemy.update(&player);

                // One hit per sword swing.
                if player.attack_active > 0.0 && !player.attack_hit && enemy.alive {
                    let hit_x = if player.facing > 0.0 {
                        player.pos.x + player.size.x
                    } else {
                        player.pos.x - 30.0
                    };
                    let sword_box = Rect::new(hit_x, player.pos.y + 3.0, 30.0, 20.0);
                    let enemy_box = Rect::new(enemy.pos.x, enemy.pos.y, enemy.size.x, enemy.size.y);

                    if overlaps(sword_box, enemy_box) {
                        enemy.damage(player.facing);
                        player.attack_hit = true;
                    }
                }

                // Enemy contact damage and player knockback.
                if enemy.alive && player.invuln <= 0.0 {
                    let player_box = Rect::new(player.pos.x, player.pos.y, player.size.x, player.size.y);
                    let enemy_box = Rect::new(enemy.pos.x, enemy.pos.y, enemy.size.x, enemy.size.y);

                    if overlaps(player_box, enemy_box) {
                        player.health -= 1;
                        player.invuln = 0.85;
                        player.vel.x = if player.pos.x < enemy.pos.x { -190.0 } else { 190.0 };
                        player.vel.y = -190.0;

                        if player.health <= 0 {
                            player = Player::new();
                        }
                    }
                }

                jump_pressed = false;
                attack_queued = false;
                acc -= DT;
            }

            let target = player.pos + player.size / 2.0 - vec2(W / 2.0, H / 2.0);
            cam_pos += (target - cam_pos) * 0.12;

            cam_pos.x = cam_pos.x.clamp(0.0, (map.w as f32 * TILE - W).max(0.0));
            cam_pos.y = cam_pos.y.clamp(0.0, (map.h as f32 * TILE - H).max(0.0));
        } else {
            acc = 0.0;
            jump_pressed = false;
            attack_queued = false;
        }

        let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, W, H));
        camera.render_target = Some(rt.clone());
        set_camera(&camera);

        match state {
            GameState::Menu => draw_menu(),
            GameState::Controls => draw_controls(),
            GameState::Playing | GameState::Paused => {
                let cam = vec2(cam_pos.x.round(), cam_pos.y.round());
                draw_world(&map, &player, &enemy, cam, &hero, &cave_background, world_time);
                if state == GameState::Paused {
                    draw_pause();
                }
            }
        }

        set_default_camera();
        clear_background(BLACK);

        // Fill the available landscape display. The 2x render target
        // keeps the menu, environment and character much sharper.
        draw_texture_ex(
            &rt.texture,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(screen_width(), screen_height())),
                flip_y: true,
                ..Default::default()
            },
        );

        if state == GameState::Playing {
            let (lb, rb, jb, ab) = button_rects();
            let pts = pointers();

            let left = pts.iter().any(|p| lb.contains(p.pos));
            let right = pts.iter().any(|p| rb.contains(p.pos));
            let jump = pts.iter().any(|p| jb.contains(p.pos));
            let attack = pts.iter().any(|p| ab.contains(p.pos));

            draw_button(lb, left);
            draw_button(rb, right);
            draw_button(jb, jump);
            draw_button(ab, attack);

            let c = Color::new(1.0, 1.0, 1.0, 0.8);
            let lc = lb.center();
            let rc = rb.center();
            let q = lb.w * 0.22;

            draw_triangle(
                vec2(lc.x - q, lc.y),
                vec2(lc.x + q, lc.y - q),
                vec2(lc.x + q, lc.y + q),
                c,
            );

            draw_triangle(
                vec2(rc.x + q, rc.y),
                vec2(rc.x - q, rc.y - q),
                vec2(rc.x - q, rc.y + q),
                c,
            );

            let jc = jb.center();
            draw_text("JUMP", jc.x - jb.w * 0.25, jc.y + 8.0, jb.w * 0.25, c);

            let ac = ab.center();
            draw_text("ATK", ac.x - ab.w * 0.18, ac.y + 6.0, ab.w * 0.30, PURPLE);
            draw_text("X: ATTACK", 12.0, 40.0, 12.0, ASH);
            draw_text("ESC: PAUSE", 12.0, 22.0, 12.0, ASH);
        }

        next_frame().await;
    }
}
