use macroquad::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};

// ---------- constants ----------
const H: f32 = 360.0; // internal height (width adapts to the screen shape)
const TILE: f32 = 16.0;
const DT: f32 = 1.0 / 60.0; // fixed logic step
const MAX_STEPS: u32 = 5;

const MAX_SPEED: f32 = 155.0;
const ACCEL: f32 = 1800.0;
const FRICTION: f32 = 2200.0;
const GRAVITY: f32 = 900.0;
const JUMP_FORCE: f32 = -430.0;
const MAX_FALL: f32 = 480.0;
const COYOTE: f32 = 0.12;
const BUFFER: f32 = 0.14;
const STEP: f32 = 4.0;

// combat
const MAX_HP: i32 = 5;
const ATK_TOTAL: f32 = 0.30; // full swing incl. recovery
const ATK_START: f32 = 0.04; // hitbox becomes active
const ATK_END: f32 = 0.15; // hitbox stops
const ATK_BUFFER: f32 = 0.12;
const INVULN: f32 = 1.2;
const ENEMY_SPEED: f32 = 38.0;

const PURPLE: Color = Color::new(0.66, 0.32, 0.95, 1.0);
const ASH: Color = Color::new(0.78, 0.76, 0.82, 1.0);
const DARK: Color = Color::new(0.035, 0.03, 0.045, 1.0);

// Internal width follows the phone's aspect ratio (640 = 16:9, wider on tall phones).
static VW_BITS: AtomicU32 = AtomicU32::new(0x4420_0000); // 640.0
fn vw() -> f32 {
    f32::from_bits(VW_BITS.load(Ordering::Relaxed))
}
fn set_vw(v: f32) {
    VW_BITS.store(v.to_bits(), Ordering::Relaxed);
}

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

    fn open(&self, x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && x < self.w as i32
            && y < self.h as i32
            && self.tiles[y as usize * self.w + x as usize] == 0
    }
}

// ---------- collision helpers (shared by the player and enemies) ----------
fn box_hits(map: &Map, pos: Vec2, size: Vec2) -> bool {
    let x0 = (pos.x / TILE).floor() as i32;
    let x1 = ((pos.x + size.x - 0.001) / TILE).floor() as i32;
    let y0 = (pos.y / TILE).floor() as i32;
    let y1 = ((pos.y + size.y - 0.001) / TILE).floor() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            if map.solid(x, y) {
                return true;
            }
        }
    }
    false
}

// Moves a box along one axis in small steps. Returns true if it was blocked.
fn move_box_axis(map: &Map, pos: &mut Vec2, size: Vec2, amount: f32, horizontal: bool) -> bool {
    if amount.abs() < 0.0001 {
        return false;
    }
    let steps = (amount.abs() / STEP).ceil().max(1.0) as i32;
    let part = amount / steps as f32;
    for _ in 0..steps {
        if horizontal {
            pos.x += part;
        } else {
            pos.y += part;
        }
        if box_hits(map, *pos, size) {
            if horizontal {
                pos.x -= part;
            } else {
                pos.y -= part;
            }
            return true;
        }
    }
    false
}

struct Input {
    dir: f32,
    jump_pressed: bool,
    jump_held: bool,
    attack_pressed: bool,
}

// ---------- player ----------
struct Player {
    pos: Vec2,
    prev: Vec2,
    vel: Vec2,
    size: Vec2,
    on_ground: bool,
    coyote: f32,
    buffer: f32,
    facing: f32,
    land: f32,
    stretch: f32,
    anim: f32,
    // combat
    hp: i32,
    invuln: f32,
    stun: f32,
    dead: bool,
    atk_t: f32, // seconds since the swing started (large = not swinging)
    atk_dir: f32,
    atk_buf: f32,
    swing_id: u32,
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
            hp: MAX_HP,
            invuln: 0.0,
            stun: 0.0,
            dead: false,
            atk_t: 99.0,
            atk_dir: 1.0,
            atk_buf: 0.0,
            swing_id: 0,
        }
    }

    fn center(&self) -> Vec2 {
        self.pos + self.size * 0.5
    }

    fn swinging(&self) -> bool {
        self.atk_t < ATK_TOTAL
    }

    fn attack_active(&self) -> bool {
        self.atk_t >= ATK_START && self.atk_t <= ATK_END
    }

    fn sword_rect(&self) -> Rect {
        let len = 30.0;
        let x = if self.atk_dir > 0.0 { self.pos.x + self.size.x } else { self.pos.x - len };
        Rect::new(x, self.pos.y - 2.0, len, self.size.y + 4.0)
    }

    fn hurt(&mut self, from_dir: f32) {
        self.hp -= 1;
        self.invuln = INVULN;
        self.stun = 0.28;
        self.atk_t = 99.0; // a hit cancels the swing
        self.vel = vec2(from_dir * 170.0, -200.0);
        self.on_ground = false;
        if self.hp <= 0 {
            self.dead = true;
        }
    }

    fn move_axis(&mut self, map: &Map, amount: f32, horizontal: bool) {
        let size = self.size;
        if move_box_axis(map, &mut self.pos, size, amount, horizontal) {
            if horizontal {
                self.vel.x = 0.0;
            } else {
                if amount > 0.0 {
                    self.on_ground = true;
                }
                self.vel.y = 0.0;
            }
        }
    }

    fn update(&mut self, map: &Map, inp: &Input) {
        self.prev = self.pos;
        let was_ground = self.on_ground;

        self.land = (self.land - 4.0 * DT).max(0.0);
        self.stretch = (self.stretch - 5.0 * DT).max(0.0);
        self.invuln = (self.invuln - DT).max(0.0);
        self.stun = (self.stun - DT).max(0.0);
        self.atk_t += DT;
        self.atk_buf = if inp.attack_pressed { ATK_BUFFER } else { (self.atk_buf - DT).max(0.0) };

        let can_act = !self.dead && self.stun <= 0.0;
        let dir = if can_act { inp.dir } else { 0.0 };
        let jump_pressed = inp.jump_pressed && can_act;
        let jump_held = inp.jump_held && can_act;

        self.coyote = if self.on_ground { COYOTE } else { (self.coyote - DT).max(0.0) };
        self.buffer = if jump_pressed { BUFFER } else { (self.buffer - DT).max(0.0) };

        if !can_act {
            // knocked back or dead: keep the push, with a little drag
            let drag = 300.0 * DT;
            if self.vel.x > 0.0 {
                self.vel.x = (self.vel.x - drag).max(0.0);
            } else {
                self.vel.x = (self.vel.x + drag).min(0.0);
            }
        } else if dir != 0.0 {
            self.vel.x += dir * ACCEL * DT;
            self.vel.x = self.vel.x.clamp(-MAX_SPEED, MAX_SPEED);
            self.facing = dir;
        } else if self.vel.x > 0.0 {
            self.vel.x = (self.vel.x - FRICTION * DT).max(0.0);
        } else {
            self.vel.x = (self.vel.x + FRICTION * DT).min(0.0);
        }

        // sword
        if can_act && self.atk_buf > 0.0 && self.atk_t >= ATK_TOTAL {
            self.atk_t = 0.0;
            self.atk_dir = self.facing;
            self.atk_buf = 0.0;
            self.swing_id = self.swing_id.wrapping_add(1);
        }

        if self.buffer > 0.0 && self.coyote > 0.0 {
            self.vel.y = JUMP_FORCE;
            self.buffer = 0.0;
            self.coyote = 0.0;
            self.on_ground = false;
            self.stretch = 1.0;
        }

        if !jump_held && self.vel.y < -200.0 {
            self.vel.y = -200.0;
        }

        self.vel.y = (self.vel.y + GRAVITY * DT).min(MAX_FALL);
        let fall_speed = self.vel.y;

        self.on_ground = false;
        self.move_axis(map, self.vel.y * DT, false);
        self.move_axis(map, self.vel.x * DT, true);

        self.pos.y += 1.0;
        if box_hits(map, self.pos, self.size) {
            self.on_ground = true;
        }
        self.pos.y -= 1.0;

        if !was_ground && self.on_ground && fall_speed > 120.0 {
            self.land = (fall_speed / MAX_FALL).clamp(0.0, 1.0);
        }
        if self.on_ground {
            self.anim += self.vel.x.abs() * DT * 0.03;
        }

        // fell into a pit: lose a mask and return to the start
        if self.pos.y > map.h as f32 * TILE + 100.0 {
            self.hp -= 1;
            if self.hp <= 0 {
                self.dead = true;
                self.vel = Vec2::ZERO;
                self.pos.y = map.h as f32 * TILE + 100.0;
            } else {
                let keep = self.hp;
                *self = Player::new();
                self.hp = keep;
                self.invuln = INVULN;
            }
        }
    }
}

// ---------- enemy ----------
struct Enemy {
    pos: Vec2,
    vel: Vec2,
    size: Vec2,
    hp: i32,
    dir: f32,
    stun: f32,
    flash: f32,
    hit_by: u32,
    alive: bool,
    anim: f32,
}

impl Enemy {
    fn new(tile_x: f32, ground_y: f32) -> Self {
        let size = vec2(18.0, 12.0);
        Self {
            pos: vec2(tile_x * TILE, ground_y - size.y),
            vel: Vec2::ZERO,
            size,
            hp: 3,
            dir: -1.0,
            stun: 0.0,
            flash: 0.0,
            hit_by: 0,
            alive: true,
            anim: tile_x, // desynchronise the leg animation
        }
    }

    fn rect(&self) -> Rect {
        Rect::new(self.pos.x, self.pos.y, self.size.x, self.size.y)
    }

    fn center(&self) -> Vec2 {
        self.pos + self.size * 0.5
    }

    fn update(&mut self, map: &Map) {
        self.anim += DT;
        self.flash = (self.flash - DT).max(0.0);
        self.stun = (self.stun - DT).max(0.0);
        self.vel.y = (self.vel.y + GRAVITY * DT).min(MAX_FALL);

        let mut on_ground = false;
        if self.stun > 0.0 {
            let drag = 450.0 * DT;
            if self.vel.x > 0.0 {
                self.vel.x = (self.vel.x - drag).max(0.0);
            } else {
                self.vel.x = (self.vel.x + drag).min(0.0);
            }
        } else {
            self.vel.x = self.dir * ENEMY_SPEED;
        }

        let size = self.size;
        let vy = self.vel.y;
        if move_box_axis(map, &mut self.pos, size, vy * DT, false) {
            if vy > 0.0 {
                on_ground = true;
            }
            self.vel.y = 0.0;
        }
        if move_box_axis(map, &mut self.pos, size, self.vel.x * DT, true) {
            self.vel.x = 0.0;
            if self.stun <= 0.0 {
                self.dir = -self.dir; // bumped into a wall
            }
        }

        // turn around at ledges
        if on_ground && self.stun <= 0.0 {
            let ahead = if self.dir > 0.0 { self.pos.x + self.size.x + 1.0 } else { self.pos.x - 1.0 };
            let tx = (ahead / TILE).floor() as i32;
            let ty = ((self.pos.y + self.size.y + 2.0) / TILE).floor() as i32;
            if !map.solid(tx, ty) {
                self.dir = -self.dir;
            }
        }
    }
}

fn spawn_enemies() -> Vec<Enemy> {
    // (tile x, ground height in pixels): ground is y = 448, platforms are at their top edge
    [(12.0, 448.0), (26.0, 448.0), (33.0, 288.0), (47.0, 352.0), (53.0, 448.0), (65.0, 304.0)]
        .iter()
        .map(|&(x, y)| Enemy::new(x, y))
        .collect()
}

// ---------- effects ----------
struct Particle {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    max: f32,
    size: f32,
    color: Color,
    grav: f32,
}

struct Fx {
    particles: Vec<Particle>,
    hitstop: f32,
    shake: f32,
}

impl Fx {
    fn new() -> Self {
        Self { particles: Vec::new(), hitstop: 0.0, shake: 0.0 }
    }

    fn spawn(&mut self, pos: Vec2, vel: Vec2, life: f32, size: f32, color: Color, grav: f32) {
        if self.particles.len() < 250 {
            self.particles.push(Particle { pos, vel, life, max: life, size, color, grav });
        }
    }

    fn sparks(&mut self, pos: Vec2, dir: f32) {
        for _ in 0..9 {
            let a = rand::gen_range(-0.9f32, 0.9);
            let sp = rand::gen_range(70.0f32, 190.0);
            let v = vec2(dir * a.cos() * sp, a.sin() * sp - 25.0);
            self.spawn(pos, v, rand::gen_range(0.18f32, 0.35), 2.0, Color::new(0.95, 0.92, 1.0, 1.0), 300.0);
        }
    }

    fn burst(&mut self, pos: Vec2, color: Color) {
        for _ in 0..20 {
            let a = rand::gen_range(0.0f32, std::f32::consts::TAU);
            let sp = rand::gen_range(40.0f32, 170.0);
            let v = vec2(a.cos() * sp, a.sin() * sp - 40.0);
            self.spawn(pos, v, rand::gen_range(0.3f32, 0.7), rand::gen_range(1.5f32, 3.2), color, 380.0);
        }
    }

    fn update(&mut self) {
        for p in self.particles.iter_mut() {
            p.pos += p.vel * DT;
            p.vel.y += p.grav * DT;
            p.life -= DT;
        }
        self.particles.retain(|p| p.life > 0.0);
    }
}

// One fixed 60 Hz logic step. Returns false if the step was skipped (hit-stop freeze).
fn step(map: &Map, player: &mut Player, enemies: &mut Vec<Enemy>, fx: &mut Fx, inp: &Input) -> bool {
    if fx.hitstop > 0.0 {
        fx.hitstop -= DT;
        player.prev = player.pos;
        fx.update();
        return false;
    }

    player.update(map, inp);
    for e in enemies.iter_mut() {
        e.update(map);
    }

    // sword hits
    if player.attack_active() && !player.dead {
        let sr = player.sword_rect();
        let dirx = player.atk_dir;
        let swing = player.swing_id;
        for e in enemies.iter_mut() {
            if e.alive && e.hit_by != swing && sr.overlaps(&e.rect()) {
                e.hit_by = swing;
                e.hp -= 1;
                e.vel = vec2(dirx * 150.0, -100.0);
                e.stun = 0.28;
                e.flash = 0.12;
                let at = e.center();
                fx.sparks(at, dirx);
                player.vel.x -= dirx * 60.0; // small recoil
                if e.hp <= 0 {
                    e.alive = false;
                    fx.burst(at, Color::new(0.55, 0.32, 0.75, 1.0));
                    fx.hitstop = 0.10;
                    fx.shake = 4.0;
                } else {
                    fx.hitstop = 0.06;
                    fx.shake = 2.0;
                }
            }
        }
    }

    // enemy touches the player
    if !player.dead && player.invuln <= 0.0 {
        let pr = Rect::new(player.pos.x + 1.0, player.pos.y + 2.0, player.size.x - 2.0, player.size.y - 3.0);
        let hit = enemies.iter().find(|e| e.alive && pr.overlaps(&e.rect())).map(|e| e.center());
        if let Some(from) = hit {
            let dirx = if player.center().x >= from.x { 1.0 } else { -1.0 };
            player.hurt(dirx);
            let at = player.center();
            fx.burst(at, Color::new(0.9, 0.88, 0.95, 1.0));
            fx.hitstop = 0.12;
            fx.shake = 5.0;
        }
    }

    enemies.retain(|e| e.alive);
    fx.update();
    true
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

// screen pixels -> internal game coordinates (None if outside the game area)
fn screen_to_game(p: Vec2) -> Option<Vec2> {
    let ui = Ui::new();
    if ui.s <= 0.0 {
        return None;
    }
    let q = vec2((p.x - ui.ox) / ui.s, (p.y - ui.oy) / ui.s);
    if q.x >= 0.0 && q.x <= vw() && q.y >= 0.0 && q.y <= H {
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

fn button_rects() -> (Rect, Rect, Rect, Rect) {
    let sh = screen_height();
    let sw = screen_width();
    let s = (sh * 0.24).max(90.0);
    let m = s * 0.35;
    let y = sh - s - m;
    let left = Rect::new(m, y, s, s);
    let right = Rect::new(m * 2.0 + s, y, s, s);
    let jump = Rect::new(sw - s * 1.3 - m, y - s * 0.1, s * 1.3, s * 1.3);
    let a = s * 1.05;
    let attack = Rect::new(jump.x - a - m * 0.45, jump.y + jump.h - a, a, a);
    (left, right, jump, attack)
}

fn pause_rect() -> Rect {
    let s = (screen_height() * 0.11).max(44.0);
    let m = s * 0.45;
    Rect::new(screen_width() - s - m, m, s, s)
}

fn menu_rect(y: f32) -> Rect {
    Rect::new(vw() * 0.5 - 95.0, y, 190.0, 32.0)
}

// ---------- crisp UI drawing (drawn at real screen resolution, not upscaled) ----------
struct Ui {
    s: f32,
    ox: f32,
    oy: f32,
}

impl Ui {
    fn new() -> Self {
        let s = (screen_width() / vw()).min(screen_height() / H);
        Ui {
            s,
            ox: (screen_width() - vw() * s) * 0.5,
            oy: (screen_height() - H * s) * 0.5,
        }
    }
    fn x(&self, v: f32) -> f32 { self.ox + v * self.s }
    fn y(&self, v: f32) -> f32 { self.oy + v * self.s }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(self.x(x), self.y(y), w * self.s, h * self.s, c);
    }
    fn rect_lines(&self, x: f32, y: f32, w: f32, h: f32, t: f32, c: Color) {
        draw_rectangle_lines(self.x(x), self.y(y), w * self.s, h * self.s, (t * self.s).max(1.0), c);
    }
    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: Color) {
        draw_line(self.x(x1), self.y(y1), self.x(x2), self.y(y2), (t * self.s).max(1.0), c);
    }
    fn ring(&self, cx: f32, cy: f32, r: f32, t: f32, c: Color) {
        draw_poly_lines(self.x(cx), self.y(cy), 120, r * self.s, 0.0, (t * self.s).max(1.0), c);
    }
    fn disc(&self, cx: f32, cy: f32, r: f32, c: Color) {
        draw_circle(self.x(cx), self.y(cy), r * self.s, c);
    }
    fn tri(&self, a: Vec2, b: Vec2, c: Vec2, col: Color) {
        draw_triangle(
            vec2(self.x(a.x), self.y(a.y)),
            vec2(self.x(b.x), self.y(b.y)),
            vec2(self.x(c.x), self.y(c.y)),
            col,
        );
    }
    fn text_center(&self, font: &Option<Font>, text: &str, cx: f32, y: f32, size: f32, c: Color) {
        let px = (size * self.s).round().max(6.0) as u16;
        let d = measure_text(text, font.as_ref(), px, 1.0);
        draw_text_ex(
            text,
            self.x(cx) - d.width * 0.5,
            self.y(y),
            TextParams { font: font.as_ref(), font_size: px, color: c, ..Default::default() },
        );
    }
}

fn draw_frame(ui: &Ui) {
    let w = vw();
    let line = Color::new(0.75, 0.72, 0.82, 0.3);
    ui.rect_lines(10.0, 10.0, w - 20.0, H - 20.0, 1.0, Color::new(0.75, 0.72, 0.82, 0.25));
    ui.line(26.0, 40.0, 118.0, 40.0, 1.0, line);
    ui.line(w - 118.0, 40.0, w - 26.0, 40.0, 1.0, line);
    ui.disc(w * 0.5, 10.0, 2.2, PURPLE);
}

fn draw_motes(ui: &Ui) {
    let w = vw();
    let t = get_time() as f32;
    for i in 0..12 {
        let fi = i as f32;
        let x = (fi * 97.0 + 30.0) % w;
        let rise = (t * (5.0 + (i % 3) as f32 * 3.0) + fi * 47.0) % 320.0;
        let y = 345.0 - rise;
        let a = (1.0 - rise / 320.0) * 0.5;
        ui.tri(
            vec2(x, y - 4.0),
            vec2(x - 2.5, y + 2.5),
            vec2(x + 2.5, y + 2.5),
            Color::new(0.65, 0.3, 0.9, a),
        );
    }
}

fn draw_menu_button(ui: &Ui, font: &Option<Font>, text: &str, y: f32, selected: bool, enabled: bool) {
    let r = menu_rect(y);
    if selected {
        ui.rect(r.x, r.y, r.w, r.h, Color::new(0.35, 0.15, 0.48, 0.35));
        ui.rect_lines(r.x, r.y, r.w, r.h, 1.0, PURPLE);
        ui.rect(r.x + 5.0, r.y + 5.0, 2.0, r.h - 10.0, PURPLE);
    } else {
        ui.rect_lines(r.x, r.y, r.w, r.h, 1.0, Color::new(0.8, 0.8, 0.85, 0.25));
    }
    let c = if enabled { ASH } else { Color::new(0.78, 0.76, 0.82, 0.35) };
    ui.text_center(font, text, r.x + r.w * 0.5, r.y + 22.0, 16.0, c);
}

fn draw_menu(ui: &Ui, font: &Option<Font>, hero: &Option<Texture2D>) {
    clear_background(DARK);
    let cx = vw() * 0.5;

    // soft glow behind the emblem
    for i in 0..9 {
        ui.disc(cx, 84.0, 34.0 + i as f32 * 9.0, Color::new(0.45, 0.2, 0.7, 0.022));
    }
    draw_motes(ui);
    draw_frame(ui);

    // emblem: double ring with the hero mask inside
    ui.ring(cx, 84.0, 42.0, 1.6, ASH);
    ui.ring(cx, 84.0, 35.0, 0.8, Color::new(0.7, 0.65, 0.75, 0.35));
    ui.disc(cx, 42.0, 2.2, PURPLE);
    if let Some(tex) = hero {
        let (dw, dh) = (54.0, 49.0);
        draw_texture_ex(
            tex,
            ui.x(cx - dw * 0.5),
            ui.y(84.0 - dh * 0.5 + 1.0),
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(dw * ui.s, dh * ui.s)),
                source: Some(Rect::new(28.0, 34.0, 72.0, 66.0)),
                ..Default::default()
            },
        );
    }

    ui.text_center(font, "H O L L O W", cx, 168.0, 38.0, WHITE);
    ui.text_center(font, "A KINGDOM BURIED IN SILENCE", cx, 188.0, 10.0, PURPLE);

    draw_menu_button(ui, font, "NEW GAME", 206.0, true, true);
    draw_menu_button(ui, font, "CONTINUE", 246.0, false, false);
    draw_menu_button(ui, font, "CONTROLS", 286.0, false, true);
    ui.text_center(font, "A DARKNESS WAITS BELOW", cx, 342.0, 9.0, Color::new(0.55, 0.52, 0.6, 0.85));
}

fn draw_controls(ui: &Ui, font: &Option<Font>) {
    clear_background(DARK);
    let cx = vw() * 0.5;
    draw_motes(ui);
    draw_frame(ui);
    ui.text_center(font, "CONTROLS", cx, 78.0, 30.0, WHITE);

    ui.text_center(font, "TOUCH", cx, 112.0, 11.0, PURPLE);
    ui.text_center(font, "LEFT / RIGHT BUTTONS  -  MOVE", cx, 134.0, 14.0, ASH);
    ui.text_center(font, "BIG BUTTON  -  JUMP  (HOLD FOR HIGHER)", cx, 156.0, 14.0, ASH);
    ui.text_center(font, "SWORD BUTTON  -  ATTACK", cx, 178.0, 14.0, ASH);
    ui.text_center(font, "TOP-RIGHT BUTTON  -  PAUSE", cx, 200.0, 14.0, ASH);

    ui.text_center(font, "KEYBOARD", cx, 232.0, 11.0, PURPLE);
    ui.text_center(font, "A / D  MOVE    SPACE / Z  JUMP    X / J  ATTACK    ESC / P  PAUSE", cx, 252.0, 12.0, ASH);

    draw_menu_button(ui, font, "BACK", 296.0, true, true);
}

fn draw_pause(ui: &Ui, font: &Option<Font>) {
    let cx = vw() * 0.5;
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.78));
    ui.text_center(font, "PAUSED", cx, 120.0, 34.0, WHITE);
    ui.text_center(font, "THE WORLD HOLDS ITS BREATH", cx, 142.0, 10.0, PURPLE);
    draw_menu_button(ui, font, "RESUME", 170.0, true, true);
    draw_menu_button(ui, font, "MAIN MENU", 220.0, false, true);
}

fn draw_touch_button(r: Rect, held: bool) {
    let a = if held { 0.40 } else { 0.18 };
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.65, 0.35, 0.85, a));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, Color::new(0.85, 0.75, 0.95, 0.5));
}

fn draw_touch_ui(
    font: &Option<Font>,
    btn: &(Rect, Rect, Rect, Rect),
    pb: Rect,
    held: (bool, bool, bool, bool),
) {
    let (lb, rb, jb, ab) = *btn;
    draw_touch_button(lb, held.0);
    draw_touch_button(rb, held.1);
    draw_touch_button(jb, held.2);
    draw_touch_button(ab, held.3);
    draw_touch_button(pb, false);

    let c = Color::new(1.0, 1.0, 1.0, 0.8);
    let (lc, rc) = (lb.center(), rb.center());
    let q = lb.w * 0.22;
    draw_triangle(vec2(lc.x - q, lc.y), vec2(lc.x + q, lc.y - q), vec2(lc.x + q, lc.y + q), c);
    draw_triangle(vec2(rc.x + q, rc.y), vec2(rc.x - q, rc.y - q), vec2(rc.x - q, rc.y + q), c);

    let jc = jb.center();
    let px = (jb.w * 0.22) as u16;
    let d = measure_text("JUMP", font.as_ref(), px, 1.0);
    draw_text_ex(
        "JUMP",
        jc.x - d.width * 0.5,
        jc.y + d.offset_y * 0.5,
        TextParams { font: font.as_ref(), font_size: px, color: c, ..Default::default() },
    );

    // sword icon
    let ac = ab.center();
    let k = ab.w * 0.24;
    let th = (ab.w * 0.07).max(3.0);
    draw_line(ac.x - k, ac.y + k, ac.x + k, ac.y - k, th, c); // blade
    draw_line(ac.x - k * 0.55 - k * 0.38, ac.y + k * 0.55 - k * 0.38,
              ac.x - k * 0.55 + k * 0.38, ac.y + k * 0.55 + k * 0.38, th, c); // guard
    draw_line(ac.x - k, ac.y + k, ac.x - k * 1.35, ac.y + k * 1.35, th * 1.3, c); // handle

    let bw = pb.w * 0.13;
    let bh = pb.h * 0.46;
    let cy = pb.y + pb.h * 0.5 - bh * 0.5;
    draw_rectangle(pb.x + pb.w * 0.5 - bw * 1.6, cy, bw, bh, c);
    draw_rectangle(pb.x + pb.w * 0.5 + bw * 0.6, cy, bw, bh, c);
}

fn draw_hud(ui: &Ui, hero: &Option<Texture2D>, hp: i32) {
    for i in 0..MAX_HP {
        let col = if i < hp { WHITE } else { Color::new(1.0, 1.0, 1.0, 0.13) };
        let x = 26.0 + i as f32 * 22.0;
        let y = 16.0;
        match hero {
            Some(tex) => draw_texture_ex(
                tex,
                ui.x(x),
                ui.y(y),
                col,
                DrawTextureParams {
                    dest_size: Some(vec2(18.0 * ui.s, 16.5 * ui.s)),
                    source: Some(Rect::new(28.0, 34.0, 72.0, 66.0)),
                    ..Default::default()
                },
            ),
            None => ui.disc(x + 9.0, y + 8.0, 7.0, col),
        }
    }
}

fn draw_death(ui: &Ui, font: &Option<Font>, t: f32) {
    let a = ((t - 0.4) / 0.7).clamp(0.0, 1.0);
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.62 * a));
    ui.text_center(font, "YOU DIED", vw() * 0.5, H * 0.5 + 12.0, 44.0, Color::new(0.95, 0.93, 1.0, a));
}

// ---------- world drawing (low-res render target) ----------
fn draw_tile(map: &Map, tx: usize, ty: usize, cam: Vec2) {
    let x = tx as f32 * TILE - cam.x;
    let y = ty as f32 * TILE - cam.y;
    let (ix, iy) = (tx as i32, ty as i32);

    let hsh = ((tx as u32).wrapping_mul(73856093) ^ (ty as u32).wrapping_mul(19349663)) % 100;
    let shade = 0.095 + (hsh as f32 / 100.0) * 0.035;
    draw_rectangle(x, y, TILE, TILE, Color::new(shade, shade * 0.95, shade * 1.2, 1.0));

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

    // lunge forward during a swing
    let swing_k = if p.swinging() { 1.0 - p.atk_t / ATK_TOTAL } else { 0.0 };
    let cx = x + p.size.x * 0.5 + p.atk_dir * 3.0 * swing_k;
    let bottom = y + 28.0 - bob;
    let lean = (p.vel.x / MAX_SPEED) * 0.07 + p.atk_dir * 0.16 * swing_k;

    // blink while invulnerable, fade out when dead
    let mut alpha = 1.0;
    if p.invuln > 0.0 && ((get_time() * 16.0) as i32) % 2 == 0 {
        alpha = 0.35;
    }
    if p.dead {
        alpha = 0.55;
    }
    let tint = Color::new(1.0, 1.0, 1.0, alpha);

    match hero {
        Some(tex) => draw_texture_ex(
            tex,
            cx - w * 0.5,
            bottom - h,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(w, h)),
                flip_x: p.facing < 0.0,
                rotation: lean,
                ..Default::default()
            },
        ),
        None => draw_rectangle(x, y, p.size.x, p.size.y, tint),
    }
}

fn draw_slash(p: &Player, pos: Vec2, cam: Vec2) {
    let end = ATK_END + 0.06;
    if p.atk_t < ATK_START - 0.02 || p.atk_t > end {
        return;
    }
    let prog = ((p.atk_t - ATK_START) / (end - ATK_START)).clamp(0.0, 1.0);
    let alpha = (1.0 - prog).powf(0.55);
    let c = vec2(
        pos.x.round() - cam.x + p.size.x * 0.5 + p.atk_dir * 5.0,
        pos.y.round() - cam.y + p.size.y * 0.5,
    );
    let reach = 27.0 + prog * 5.0;
    let a_min = -1.05f32;
    let a_max = a_min + 2.1 * (prog * 2.4).min(1.0);
    let n = 12;
    let pt = |a: f32, r: f32| vec2(c.x + p.atk_dir * a.cos() * r, c.y + a.sin() * r);
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = (i + 1) as f32 / n as f32;
        let (a0, a1) = (a_min + (a_max - a_min) * t0, a_min + (a_max - a_min) * t1);
        let (th0, th1) = ((std::f32::consts::PI * t0).sin().max(0.12) * 9.0, (std::f32::consts::PI * t1).sin().max(0.12) * 9.0);
        let col = Color::new(1.0, 1.0, 1.0, alpha * (0.45 + 0.55 * t1));
        let (o0, i0, o1, i1) = (pt(a0, reach), pt(a0, reach - th0), pt(a1, reach), pt(a1, reach - th1));
        draw_triangle(o0, i0, o1, col);
        draw_triangle(i0, i1, o1, col);
    }
}

fn draw_enemy(e: &Enemy, cam: Vec2) {
    let x = e.pos.x.round() - cam.x;
    let y = e.pos.y.round() - cam.y;
    let (w, h) = (e.size.x, e.size.y);
    let flash = e.flash > 0.0;
    let body = if flash { WHITE } else { Color::new(0.17, 0.14, 0.24, 1.0) };
    let rim = if flash { WHITE } else { Color::new(0.52, 0.34, 0.70, 1.0) };
    let moving = e.stun <= 0.0;

    // legs
    for i in 0..4 {
        let lx = x + 3.5 + i as f32 * 3.8;
        let ph = if moving { (e.anim * 13.0 + i as f32 * 1.7).sin() } else { 0.0 };
        draw_line(lx, y + h - 3.0, lx + ph * 1.6, y + h, 1.0, rim);
    }
    // shell
    let r = (h - 3.0) * 0.5;
    draw_rectangle(x + 3.0, y + 1.0, w - 6.0, h - 3.0, body);
    draw_circle(x + 4.0, y + 1.0 + r, r, body);
    draw_circle(x + w - 4.0, y + 1.0 + r, r, body);
    draw_line(x + 3.0, y + 1.0, x + w - 3.0, y + 1.0, 1.0, rim);
    // eyes at the front
    let front = if e.dir > 0.0 { x + w - 5.0 } else { x + 5.0 };
    let eye = if flash { Color::new(0.2, 0.1, 0.3, 1.0) } else { Color::new(0.97, 0.92, 0.75, 1.0) };
    draw_rectangle(front - 1.0, y + 3.0, 2.0, 2.0, eye);
    draw_rectangle(front - e.dir * 4.0 - 1.0, y + 3.0, 2.0, 2.0, eye);
}

fn draw_world(map: &Map, player: &Player, pos: Vec2, cam: Vec2, hero: &Option<Texture2D>, enemies: &[Enemy], fx: &Fx) {
    clear_background(Color::from_rgba(8, 7, 12, 255));
    let t = get_time() as f32;
    let w = vw();

    // far parallax pillars (repeat forever, so they always cover the whole width)
    let par = cam.x * 0.25;
    let first = (par / 100.0).floor() as i32;
    let count = (w / 100.0).ceil() as i32 + 3;
    let base = 310.0 - cam.y * 0.15;
    let pc = Color::new(0.045, 0.04, 0.055, 1.0);
    for k in 0..count {
        let idx = first + k;
        let x = idx as f32 * 100.0 - par;
        let hh = 70.0 + ((idx as u32) % 7) as f32 * 7.0;
        draw_rectangle(x, base - hh, 25.0, hh, pc);
        draw_triangle(vec2(x - 5.0, base - hh), vec2(x + 12.0, base - hh - 35.0), vec2(x + 30.0, base - hh), pc);
    }

    let tx0 = (cam.x / TILE).floor().max(0.0) as usize;
    let tx1 = (((cam.x + w) / TILE).ceil() as usize + 1).min(map.w);
    let ty0 = (cam.y / TILE).floor().max(0.0) as usize;
    let ty1 = (((cam.y + H) / TILE).ceil() as usize + 1).min(map.h);
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            if map.tiles[ty * map.w + tx] == 1 {
                draw_tile(map, tx, ty, cam);
            }
        }
    }

    for i in 0..10 {
        let fi = i as f32;
        let x = 90.0 + fi * 130.0 - cam.x;
        let y = 255.0 - (fi % 3.0) * 55.0 - cam.y + (t * 0.8 + fi).sin() * 4.0;
        let a = 0.5 + 0.25 * (t * 1.3 + fi * 2.0).sin();
        draw_triangle(vec2(x, y - 5.0), vec2(x - 3.0, y + 3.0), vec2(x + 3.0, y + 3.0), Color::new(0.65, 0.3, 0.9, a));
    }

    for e in enemies {
        draw_enemy(e, cam);
    }
    draw_player(player, pos, cam, hero);
    draw_slash(player, pos, cam);

    for p in &fx.particles {
        let a = (p.life / p.max).clamp(0.0, 1.0);
        let c = Color::new(p.color.r, p.color.g, p.color.b, a);
        draw_rectangle((p.pos.x - cam.x).round(), (p.pos.y - cam.y).round(), p.size, p.size, c);
    }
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
    let t = pos + size / 2.0 - vec2(vw() / 2.0, H / 2.0);
    vec2(
        t.x.clamp(0.0, (map.w as f32 * TILE - vw()).max(0.0)),
        t.y.clamp(0.0, (map.h as f32 * TILE - H).max(0.0)),
    )
}

#[macroquad::main(window_conf)]
async fn main() {
    macroquad::file::set_pc_assets_folder("assets");
    rand::srand((get_time() * 1000.0) as u64 + 7);
    // Missing files never crash the game: it falls back to a white box / the built-in font.
    let hero: Option<Texture2D> = load_texture("hero_idle.png").await.ok();
    if let Some(h) = &hero {
        h.set_filter(FilterMode::Linear);
    }
    let font: Option<Font> = load_ttf_font("font.ttf").await.ok();

    let map = Map::demo();
    let mut player = Player::new();
    let mut enemies = spawn_enemies();
    let mut fx = Fx::new();
    let mut render_pos = player.pos;
    let mut cam_pos = cam_target(player.pos, player.size, &map);

    let mut rt_w: u32 = 640;
    let mut rt = render_target(rt_w, H as u32);
    rt.texture.set_filter(FilterMode::Nearest);

    let mut state = GameState::Menu;
    let mut acc = 0.0_f32;
    let mut jump_pressed = false;
    let mut attack_pressed = false;
    let mut input_lock = 0.0_f32;
    let mut death_t = 0.0_f32;

    loop {
        if screen_height() < 1.0 || screen_width() < 1.0 {
            next_frame().await;
            continue;
        }

        // match the internal width to the screen shape so there are no black bars
        let want_w = (H * screen_width() / screen_height()).clamp(640.0, 960.0).round() as u32;
        if want_w != rt_w {
            rt_w = want_w;
            rt = render_target(rt_w, H as u32);
            rt.texture.set_filter(FilterMode::Nearest);
        }
        set_vw(rt_w as f32);

        let dt = get_frame_time().min(0.1);
        let pressed = pointer_pressed();
        let pts = pointers();
        let btn = button_rects();
        let (lb, rb, jb, ab) = btn;
        let pb = pause_rect();
        let mut held = (false, false, false, false);

        match state {
            GameState::Menu => {
                let start = is_key_pressed(KeyCode::Enter)
                    || is_key_pressed(KeyCode::Space)
                    || pressed.map_or(false, |p| menu_rect(206.0).contains(p));
                if start {
                    player = Player::new();
                    enemies = spawn_enemies();
                    fx = Fx::new();
                    render_pos = player.pos;
                    cam_pos = cam_target(player.pos, player.size, &map);
                    acc = 0.0;
                    jump_pressed = false;
                    attack_pressed = false;
                    death_t = 0.0;
                    input_lock = 0.2;
                    state = GameState::Playing;
                } else if pressed.map_or(false, |p| menu_rect(286.0).contains(p)) {
                    state = GameState::Controls;
                }
            }
            GameState::Controls => {
                if is_key_pressed(KeyCode::Escape)
                    || is_key_pressed(KeyCode::Backspace)
                    || pressed.map_or(false, |p| menu_rect(296.0).contains(p))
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
                    attack_pressed = false;
                } else {
                    if active {
                        held.0 = pts.iter().any(|p| lb.contains(p.pos));
                        held.1 = pts.iter().any(|p| rb.contains(p.pos));
                        held.2 = pts.iter().any(|p| jb.contains(p.pos));
                        held.3 = pts.iter().any(|p| ab.contains(p.pos));
                        if pts.iter().any(|p| p.started && jb.contains(p.pos)) {
                            jump_pressed = true;
                        }
                        if pts.iter().any(|p| p.started && ab.contains(p.pos)) {
                            attack_pressed = true;
                        }
                    }
                    if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Z) || is_key_pressed(KeyCode::Up) {
                        jump_pressed = true;
                    }
                    if is_key_pressed(KeyCode::X) || is_key_pressed(KeyCode::J) || is_key_pressed(KeyCode::K) {
                        attack_pressed = true;
                    }
                    let jump_held = held.2
                        || is_key_down(KeyCode::Space)
                        || is_key_down(KeyCode::Z)
                        || is_key_down(KeyCode::Up);

                    let mut dir = 0.0;
                    if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) || held.0 {
                        dir -= 1.0;
                    }
                    if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) || held.1 {
                        dir += 1.0;
                    }

                    acc += dt;
                    let mut steps = 0;
                    while acc >= DT && steps < MAX_STEPS {
                        let inp = Input { dir, jump_pressed, jump_held, attack_pressed };
                        if step(&map, &mut player, &mut enemies, &mut fx, &inp) {
                            jump_pressed = false;
                            attack_pressed = false;
                        }
                        acc -= DT;
                        steps += 1;
                    }
                    if steps == MAX_STEPS {
                        acc = 0.0;
                    }

                    let alpha = (acc / DT).clamp(0.0, 1.0);
                    render_pos = player.prev + (player.pos - player.prev) * alpha;

                    let target = cam_target(render_pos, player.size, &map);
                    cam_pos += (target - cam_pos) * (1.0 - (-9.0 * dt).exp());
                    fx.shake = (fx.shake - 25.0 * dt).max(0.0);

                    // death: wait a moment, then restart the run
                    if player.dead {
                        death_t += dt;
                        if death_t > 2.0 {
                            player = Player::new();
                            enemies = spawn_enemies();
                            fx = Fx::new();
                            render_pos = player.pos;
                            cam_pos = cam_target(player.pos, player.size, &map);
                            acc = 0.0;
                            jump_pressed = false;
                            attack_pressed = false;
                            death_t = 0.0;
                            input_lock = 0.3;
                        }
                    }
                }
            }
        }

        // ----- world into the low-res render target (pixel-art look) -----
        let in_world = state == GameState::Playing || state == GameState::Paused;
        if in_world {
            let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, vw(), H));
            camera.render_target = Some(rt.clone());
            set_camera(&camera);
            let shake = if fx.shake > 0.2 {
                vec2(rand::gen_range(-fx.shake, fx.shake), rand::gen_range(-fx.shake, fx.shake))
            } else {
                Vec2::ZERO
            };
            let cam = vec2((cam_pos.x + shake.x).round(), (cam_pos.y + shake.y).round());
            draw_world(&map, &player, render_pos, cam, &hero, &enemies, &fx);
        }

        // ----- everything below is drawn at real screen resolution -----
        set_default_camera();
        clear_background(BLACK);
        let ui = Ui::new();

        if in_world {
            draw_texture_ex(
                &rt.texture,
                ui.ox,
                ui.oy,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(vw() * ui.s, H * ui.s)),
                    flip_y: true,
                    ..Default::default()
                },
            );
        }

        match state {
            GameState::Menu => draw_menu(&ui, &font, &hero),
            GameState::Controls => draw_controls(&ui, &font),
            GameState::Playing => {
                draw_hud(&ui, &hero, player.hp);
                draw_touch_ui(&font, &btn, pb, held);
                if player.dead {
                    draw_death(&ui, &font, death_t);
                }
            }
            GameState::Paused => {
                draw_hud(&ui, &hero, player.hp);
                draw_pause(&ui, &font);
            }
        }

        next_frame().await;
    }
}
