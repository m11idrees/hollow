use macroquad::prelude::*;

const W: f32 = 640.0;
const H: f32 = 360.0;
const TILE: f32 = 16.0;
const DT: f32 = 1.0 / 60.0;

const RUN_SPEED: f32 = 130.0;
const GRAVITY: f32 = 900.0;
const JUMP_VEL: f32 = -310.0;
const MAX_FALL: f32 = 420.0;
const COYOTE: f32 = 0.10;
const BUFFER: f32 = 0.12;

struct Map {
    w: usize,
    h: usize,
    tiles: Vec<u8>,
}

impl Map {
    fn demo() -> Map {
        let (w, h) = (80usize, 30usize);
        let mut m = Map { w, h, tiles: vec![0; w * h] };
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
        for y in (h - 6)..(h - 2) { m.set(58, y, 1); m.set(59, y, 1); }
        for x in 62..70 { m.set(x, h - 11, 1); }
        m
    }

    fn set(&mut self, x: usize, y: usize, v: u8) {
        self.tiles[y * self.w + x] = v;
    }

    fn solid(&self, x: i32, y: i32) -> bool {
        if x < 0 || x >= self.w as i32 || y < 0 { return true; }
        if y >= self.h as i32 { return false; }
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
}

impl Player {
    fn new() -> Self {
        Player {
            pos: vec2(40.0, 300.0),
            vel: Vec2::ZERO,
            size: vec2(12.0, 24.0),
            on_ground: false,
            coyote: 0.0,
            buffer: 0.0,
            facing: 1.0,
        }
    }

    fn tile_range(&self) -> (i32, i32, i32, i32) {
        (
            (self.pos.x / TILE).floor() as i32,
            ((self.pos.x + self.size.x - 0.001) / TILE).floor() as i32,
            (self.pos.y / TILE).floor() as i32,
            ((self.pos.y + self.size.y - 0.001) / TILE).floor() as i32,
        )
    }

    fn move_x(&mut self, map: &Map, dx: f32) {
        self.pos.x += dx;
        let (x0, x1, y0, y1) = self.tile_range();
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if map.solid(tx, ty) {
                    if dx > 0.0 { self.pos.x = tx as f32 * TILE - self.size.x; }
                    else if dx < 0.0 { self.pos.x = (tx + 1) as f32 * TILE; }
                    self.vel.x = 0.0;
                    return;
                }
            }
        }
    }

    fn move_y(&mut self, map: &Map, dy: f32) {
        self.pos.y += dy;
        self.on_ground = false;
        let (x0, x1, y0, y1) = self.tile_range();
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if map.solid(tx, ty) {
                    if dy > 0.0 {
                        self.pos.y = ty as f32 * TILE - self.size.y;
                        self.on_ground = true;
                    } else if dy < 0.0 {
                        self.pos.y = (ty + 1) as f32 * TILE;
                    }
                    self.vel.y = 0.0;
                    return;
                }
            }
        }
    }

    fn update(&mut self, map: &Map, dir: f32, jump_pressed: bool, jump_held: bool) {
        self.vel.x = dir * RUN_SPEED;
        if dir != 0.0 { self.facing = dir; }

        self.coyote = if self.on_ground { COYOTE } else { (self.coyote - DT).max(0.0) };
        self.buffer = if jump_pressed { BUFFER } else { (self.buffer - DT).max(0.0) };

        if self.buffer > 0.0 && self.coyote > 0.0 {
            self.vel.y = JUMP_VEL;
            self.buffer = 0.0;
            self.coyote = 0.0;
        }

        let g = if self.vel.y < 0.0 && !jump_held { GRAVITY * 2.5 } else { GRAVITY };
        self.vel.y = (self.vel.y + g * DT).min(MAX_FALL);

        self.move_x(map, self.vel.x * DT);
        self.move_y(map, self.vel.y * DT);

        if self.pos.y > map.h as f32 * TILE + 100.0 {
            *self = Player::new();
        }
    }
}

// ---------- touch controls ----------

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
        v.push(Pt { pos: vec2(x, y), started: is_mouse_button_pressed(MouseButton::Left) });
    }
    v
}

// returns (left, right, jump) button rectangles in screen pixels
fn button_rects() -> (Rect, Rect, Rect) {
    let sh = screen_height();
    let sw = screen_width();
    let s = (sh * 0.24).max(90.0);
    let m = s * 0.35;
    let y = sh - s - m;
    let left = Rect::new(m, y, s, s);
    let right = Rect::new(m * 2.0 + s, y, s, s);
    let jump = Rect::new(sw - s * 1.3 - m, y - s * 0.1, s * 1.3, s * 1.3);
    (left, right, jump)
}

fn draw_button(r: Rect, held: bool) {
    let a = if held { 0.40 } else { 0.18 };
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 1.0, 1.0, a));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, Color::new(1.0, 1.0, 1.0, 0.5));
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Hollow (prototype)".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let map = Map::demo();
    let mut player = Player::new();

    let rt = render_target(W as u32, H as u32);
    rt.texture.set_filter(FilterMode::Nearest);
    let mut cam_pos = vec2(0.0, 0.0);

    let mut acc = 0.0;
    let mut jump_pressed = false;

    loop {
        // ---- input: keyboard + touch ----
        let (lb, rb, jb) = button_rects();
        let pts = pointers();
        let left_t = pts.iter().any(|p| lb.contains(p.pos));
        let right_t = pts.iter().any(|p| rb.contains(p.pos));
        let jump_t = pts.iter().any(|p| jb.contains(p.pos));
        let jump_t_start = pts.iter().any(|p| p.started && jb.contains(p.pos));

        if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Z) || is_key_pressed(KeyCode::Up) || jump_t_start {
            jump_pressed = true;
        }
        let jump_held = is_key_down(KeyCode::Space) || is_key_down(KeyCode::Z) || is_key_down(KeyCode::Up) || jump_t;
        let mut dir = 0.0;
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) || left_t { dir -= 1.0; }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) || right_t { dir += 1.0; }

        acc += get_frame_time().min(0.1);
        while acc >= DT {
            player.update(&map, dir, jump_pressed, jump_held);
            jump_pressed = false;
            acc -= DT;
        }

        let target = player.pos + player.size / 2.0 - vec2(W / 2.0, H / 2.0);
        cam_pos += (target - cam_pos) * 0.12;
        cam_pos.x = cam_pos.x.clamp(0.0, (map.w as f32 * TILE - W).max(0.0));
        cam_pos.y = cam_pos.y.clamp(0.0, (map.h as f32 * TILE - H).max(0.0));
        let cam = vec2(cam_pos.x.round(), cam_pos.y.round());

        let mut cam2d = Camera2D::from_display_rect(Rect::new(0.0, 0.0, W, H));
        cam2d.render_target = Some(rt.clone());
        set_camera(&cam2d);
        clear_background(Color::from_rgba(18, 20, 32, 255));

        let tx0 = (cam.x / TILE).floor().max(0.0) as usize;
        let tx1 = (((cam.x + W) / TILE).ceil() as usize + 1).min(map.w);
        let ty0 = (cam.y / TILE).floor().max(0.0) as usize;
        let ty1 = (((cam.y + H) / TILE).ceil() as usize + 1).min(map.h);
        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                if map.tiles[ty * map.w + tx] == 1 {
                    draw_rectangle(tx as f32 * TILE - cam.x, ty as f32 * TILE - cam.y, TILE, TILE, Color::from_rgba(70, 80, 110, 255));
                }
            }
        }
        draw_rectangle(player.pos.x.round() - cam.x, player.pos.y.round() - cam.y, player.size.x, player.size.y, WHITE);
        let ex = if player.facing > 0.0 { player.size.x - 4.0 } else { 1.0 };
        draw_rectangle(player.pos.x.round() - cam.x + ex, player.pos.y.round() - cam.y + 5.0, 3.0, 3.0, BLACK);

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

        // ---- draw touch buttons on top ----
        draw_button(lb, left_t);
        draw_button(rb, right_t);
        draw_button(jb, jump_t);
        let c = Color::new(1.0, 1.0, 1.0, 0.8);
        let (lc, rc) = (lb.center(), rb.center());
        let q = lb.w * 0.22;
        draw_triangle(vec2(lc.x - q, lc.y), vec2(lc.x + q, lc.y - q), vec2(lc.x + q, lc.y + q), c);
        draw_triangle(vec2(rc.x + q, rc.y), vec2(rc.x - q, rc.y - q), vec2(rc.x - q, rc.y + q), c);
        let jc = jb.center();
        draw_text("JUMP", jc.x - jb.w * 0.25, jc.y + 8.0, jb.w * 0.25, c);

        draw_text(&format!("{} fps", get_fps()), 10.0, 20.0, 20.0, GREEN);

        next_frame().await;
    }
}