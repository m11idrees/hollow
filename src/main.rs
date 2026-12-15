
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

        for x in 10..16 {
            m.set(x, h - 6, 1);
        }

        for x in 20..26 {
            m.set(x, h - 9, 1);
        }

        for x in 30..38 {
            m.set(x, h - 12, 1);
        }

        for x in 44..50 {
            m.set(x, h - 8, 1);
        }

        for y in (h - 6)..(h - 2) {
            m.set(58, y, 1);
            m.set(59, y, 1);
        }

        for x in 62..70 {
            m.set(x, h - 11, 1);
        }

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

    // Move in small steps to prevent passing through tiles.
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
    ) {
        // Jump grace period after leaving a platform.
        if self.on_ground {
            self.coyote = COYOTE;
        } else {
            self.coyote = (self.coyote - DT).max(0.0);
        }

        // Remember a jump pressed slightly before landing.
        if jump_pressed {
            self.buffer = BUFFER;
        } else {
            self.buffer = (self.buffer - DT).max(0.0);
        }

        // Horizontal acceleration.
        if dir != 0.0 {
            self.vel.x += dir * ACCEL * DT;
            self.vel.x = self.vel.x.clamp(-MAX_SPEED, MAX_SPEED);
            self.facing = dir;
        } else {
            if self.vel.x > 0.0 {
                self.vel.x = (self.vel.x - FRICTION * DT).max(0.0);
            } else {
                self.vel.x = (self.vel.x + FRICTION * DT).min(0.0);
            }
        }

        // Jump.
        if self.buffer > 0.0 && self.coyote > 0.0 {
            self.vel.y = JUMP_FORCE;
            self.buffer = 0.0;
            self.coyote = 0.0;
            self.on_ground = false;
        }

        // Variable jump height.
        // Releasing jump early cuts upward velocity.
        if !jump_held && self.vel.y < -200.0 {
            self.vel.y = -200.0;
        }

        // Gravity.
        self.vel.y = (self.vel.y + GRAVITY * DT).min(MAX_FALL);

        // IMPORTANT:
        // Resolve vertical movement before horizontal movement.
        // This helps the player jump over obstacle corners.
        self.on_ground = false;

        self.move_axis(map, self.vel.y * DT, false);
        self.move_axis(map, self.vel.x * DT, true);

        // Ground probe: reliably detect standing on a platform.
        self.pos.y += 1.0;

        if self.collides(map) {
            self.on_ground = true;
        }

        self.pos.y -= 1.0;

        // Respawn after falling.
        if self.pos.y > map.h as f32 * TILE + 100.0 {
            *self = Player::new();
        }
    }
}

struct Pt {
    pos: Vec2,
    started: bool,
}

fn pointers() -> Vec<Pt> {
    let mut v = Vec::new();

    for t in touches() {
        if t.phase != TouchPhase::Ended
            && t.phase != TouchPhase::Cancelled
        {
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

    draw_text(
        text,
        W * 0.5 - d.width * 0.5,
        y,
        size,
        color,
    );
}

fn draw_frame() {
    draw_rectangle_lines(
        12.0, 12.0, W - 24.0, H - 24.0,
        1.0,
        Color::new(0.75, 0.72, 0.82, 0.25),
    );

    draw_line(
        28.0, 42.0, 120.0, 42.0,
        1.0,
        Color::new(0.75, 0.72, 0.82, 0.3),
    );

    draw_line(
        520.0, 42.0, 612.0, 42.0,
        1.0,
        Color::new(0.75, 0.72, 0.82, 0.3),
    );

    draw_circle(320.0, 26.0, 2.0, PURPLE);
}

fn draw_menu_button(text: &str, y: f32, selected: bool) {
    let r = menu_rect(y);

    if selected {
        draw_rectangle(
            r.x, r.y, r.w, r.h,
            Color::new(0.35, 0.15, 0.48, 0.35),
        );

        draw_rectangle_lines(
            r.x, r.y, r.w, r.h, 1.0, PURPLE,
        );

        draw_rectangle(
            r.x + 5.0, r.y + 5.0, 2.0, r.h - 10.0, PURPLE,
        );
    } else {
        draw_rectangle_lines(
            r.x, r.y, r.w, r.h, 1.0,
            Color::new(0.8, 0.8, 0.85, 0.25),
        );
    }

    draw_center(text, y + 23.0, 18.0, ASH);
}

fn draw_menu() {
    clear_background(DARK);
    draw_frame();

    draw_circle_lines(320.0, 105.0, 72.0, 2.0, ASH);

    draw_circle_lines(
        320.0, 105.0, 60.0, 1.0,
        Color::new(0.7, 0.65, 0.75, 0.35),
    );

    draw_center("H O L L O W", 105.0, 40.0, WHITE);
    draw_center("A KINGDOM BURIED IN SILENCE", 128.0, 10.0, PURPLE);

    draw_menu_button("NEW GAME", 175.0, true);
    draw_menu_button("CONTINUE", 217.0, false);

    draw_center(
        "NO SAVE DATA", 264.0, 9.0,
        Color::new(0.5, 0.48, 0.55, 0.8),
    );

    draw_menu_button("CONTROLS", 282.0, false);

    draw_center(
        "A DARKNESS WAITS BELOW", 333.0, 10.0,
        Color::new(0.55, 0.52, 0.6, 0.8),
    );
}

fn draw_controls() {
    clear_background(DARK);
    draw_frame();

    draw_center("CONTROLS", 82.0, 30.0, WHITE);
    draw_center("MOVE       A / D OR ARROW KEYS", 145.0, 15.0, ASH);
    draw_center("JUMP       SPACE / Z / UP", 180.0, 15.0, ASH);
    draw_center("PAUSE      ESC / P", 215.0, 15.0, ASH);
    draw_center("TOUCH      USE ON-SCREEN BUTTONS", 250.0, 12.0, PURPLE);

    draw_menu_button("BACK", 292.0, true);
}

fn draw_pause() {
    draw_rectangle(
        0.0, 0.0, W, H,
        Color::new(0.0, 0.0, 0.0, 0.78),
    );

    draw_center("PAUSED", 112.0, 34.0, WHITE);
    draw_center("THE WORLD HOLDS ITS BREATH", 135.0, 10.0, PURPLE);

    draw_menu_button("RESUME", 170.0, true);
    draw_menu_button("MAIN MENU", 220.0, false);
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

fn draw_button(r: Rect, held: bool) {
    let a = if held { 0.40 } else { 0.18 };

    draw_rectangle(
        r.x, r.y, r.w, r.h,
        Color::new(0.65, 0.35, 0.85, a),
    );

    draw_rectangle_lines(
        r.x, r.y, r.w, r.h, 3.0,
        Color::new(0.85, 0.75, 0.95, 0.5),
    );
}

fn draw_tile(x: f32, y: f32) {
    draw_rectangle(
        x, y, TILE, TILE,
        Color::new(0.12, 0.11, 0.15, 1.0),
    );

    draw_rectangle_lines(
        x, y, TILE, TILE, 0.7,
        Color::new(0.52, 0.49, 0.58, 0.45),
    );

    draw_line(
        x + 3.0, y + 4.0, x + 8.0, y + 3.0,
        0.7,
        Color::new(0.8, 0.78, 0.85, 0.25),
    );

    draw_line(
        x + 8.0, y + 12.0, x + 13.0, y + 10.0,
        0.7,
        Color::new(0.8, 0.78, 0.85, 0.2),
    );
}

fn draw_player(p: &Player, cam: Vec2) {
    let x = p.pos.x.round() - cam.x;
    let y = p.pos.y.round() - cam.y;

    draw_ellipse(
        x + 6.0, y + 20.0, 8.0, 3.0,
        0.0,
        Color::new(0.0, 0.0, 0.0, 0.5),
    );

    draw_rectangle(x + 2.0, y + 8.0, 8.0, 13.0, WHITE);

    draw_triangle(
        vec2(x + 2.0, y + 11.0),
        vec2(x - 1.0, y + 22.0),
        vec2(x + 6.0, y + 20.0),
        ASH,
    );

    draw_triangle(
        vec2(x + 10.0, y + 11.0),
        vec2(x + 14.0, y + 22.0),
        vec2(x + 6.0, y + 20.0),
        WHITE,
    );

    draw_circle(x + 6.0, y + 5.0, 5.0, WHITE);

    let eye_x = if p.facing > 0.0 {
        x + 9.0
    } else {
        x + 2.0
    };

    draw_rectangle(eye_x, y + 4.0, 2.0, 2.0, PURPLE);
}

fn draw_world(map: &Map, player: &Player, cam: Vec2) {
    clear_background(Color::from_rgba(8, 7, 12, 255));

    for i in 0..8 {
        let x = i as f32 * 100.0 - cam.x * 0.25;
        let base = 310.0 - cam.y * 0.15;

        draw_rectangle(
            x, base - 85.0, 25.0, 85.0,
            Color::new(0.045, 0.04, 0.055, 1.0),
        );

        draw_triangle(
            vec2(x - 5.0, base - 85.0),
            vec2(x + 12.0, base - 120.0),
            vec2(x + 30.0, base - 85.0),
            Color::new(0.045, 0.04, 0.055, 1.0),
        );
    }

    let tx0 = (cam.x / TILE).floor().max(0.0) as usize;
    let tx1 = (((cam.x + W) / TILE).ceil() as usize + 1).min(map.w);
    let ty0 = (cam.y / TILE).floor().max(0.0) as usize;
    let ty1 = (((cam.y + H) / TILE).ceil() as usize + 1).min(map.h);

    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            if map.tiles[ty * map.w + tx] == 1 {
                draw_tile(
                    tx as f32 * TILE - cam.x,
                    ty as f32 * TILE - cam.y,
                );
            }
        }
    }

    for i in 0..7 {
        let x = 90.0 + i as f32 * 130.0 - cam.x;
        let y = 255.0 - (i as f32 % 3.0) * 55.0 - cam.y;

        draw_triangle(
            vec2(x, y - 5.0),
            vec2(x - 3.0, y + 3.0),
            vec2(x + 3.0, y + 3.0),
            Color::new(0.65, 0.3, 0.9, 0.75),
        );
    }

    draw_player(player, cam);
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
    let map = Map::demo();
    let mut player = Player::new();

    let rt = render_target(W as u32, H as u32);
    rt.texture.set_filter(FilterMode::Nearest);

    let mut state = GameState::Menu;
    let mut cam_pos = Vec2::ZERO;
    let mut acc = 0.0;
    let mut jump_pressed = false;

    loop {
        let dt = get_frame_time().min(0.1);
        let pressed = pointer_pressed();

        if state == GameState::Menu {
            if is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::Space)
            {
                player = Player::new();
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
            if is_key_pressed(KeyCode::Escape)
                || is_key_pressed(KeyCode::Backspace)
            {
                state = GameState::Menu;
            }

            if let Some(p) = pressed {
                if hit(menu_rect(292.0), p) {
                    state = GameState::Menu;
                }
            }
        } else if state == GameState::Playing {
            if is_key_pressed(KeyCode::Escape)
                || is_key_pressed(KeyCode::P)
            {
                state = GameState::Paused;
            }
        } else if state == GameState::Paused {
            if is_key_pressed(KeyCode::Escape)
                || is_key_pressed(KeyCode::P)
            {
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
            let (lb, rb, jb) = button_rects();
            let pts = pointers();

            let left_t = pts.iter().any(|p| lb.contains(p.pos));
            let right_t = pts.iter().any(|p| rb.contains(p.pos));
            let jump_t = pts.iter().any(|p| jb.contains(p.pos));

            let jump_t_start = pts.iter().any(|p|
                p.started && jb.contains(p.pos)
            );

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

            if is_key_down(KeyCode::A)
                || is_key_down(KeyCode::Left)
                || left_t
            {
                dir -= 1.0;
            }

            if is_key_down(KeyCode::D)
                || is_key_down(KeyCode::Right)
                || right_t
            {
                dir += 1.0;
            }

            acc += dt;

            while acc >= DT {
                player.update(
                    &map,
                    dir,
                    jump_pressed,
                    jump_held,
                );

                jump_pressed = false;
                acc -= DT;
            }

            let target = player.pos + player.size / 2.0
                - vec2(W / 2.0, H / 2.0);

            cam_pos += (target - cam_pos) * 0.12;

            cam_pos.x = cam_pos.x.clamp(
                0.0,
                (map.w as f32 * TILE - W).max(0.0),
            );

            cam_pos.y = cam_pos.y.clamp(
                0.0,
                (map.h as f32 * TILE - H).max(0.0),
            );
        } else {
            acc = 0.0;
            jump_pressed = false;
        }

        let mut camera = Camera2D::from_display_rect(
            Rect::new(0.0, 0.0, W, H),
        );

        camera.render_target = Some(rt.clone());
        set_camera(&camera);

        match state {
            GameState::Menu => draw_menu(),
            GameState::Controls => draw_controls(),

            GameState::Playing | GameState::Paused => {
                let cam = vec2(
                    cam_pos.x.round(),
                    cam_pos.y.round(),
                );

                draw_world(&map, &player, cam);

                if state == GameState::Paused {
                    draw_pause();
                }
            }
        }

        set_default_camera();
        clear_background(BLACK);

        let scale = (screen_width() / W).min(screen_height() / H);
        let dw = W * scale;
        let dh = H * scale;

        draw_texture_ex(
            &rt.texture,
            (screen_width() - dw) / 2.0,
            (screen_height() - dh) / 2.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(dw, dh)),
                flip_y: true,
                ..Default::default()
            },
        );

        if state == GameState::Playing {
            let (lb, rb, jb) = button_rects();
            let pts = pointers();

            let left = pts.iter().any(|p| lb.contains(p.pos));
            let right = pts.iter().any(|p| rb.contains(p.pos));
            let jump = pts.iter().any(|p| jb.contains(p.pos));

            draw_button(lb, left);
            draw_button(rb, right);
            draw_button(jb, jump);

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

            draw_text(
                "JUMP",
                jc.x - jb.w * 0.25,
                jc.y + 8.0,
                jb.w * 0.25,
                c,
            );

            draw_text("ESC: PAUSE", 12.0, 22.0, 16.0, ASH);
        }

        next_frame().await;
    }
}
