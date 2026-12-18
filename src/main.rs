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

// Tile IDs for level geometry.
const TILE_EMPTY: u8 = 0;
const TILE_SOLID: u8 = 1;
const TILE_THORNS: u8 = 2;
const TILE_PILLAR: u8 = 3;

// Hero sprite atlas (assets/hero_sheet.png): 8 columns x 6 rows of equal cells.
const HERO_CELL_W: f32 = 188.0;
const HERO_CELL_H: f32 = 130.0;
const HERO_ANCHOR_X: f32 = 94.0;
const HERO_ANCHOR_Y: f32 = 102.0;
const HERO_SCALE: f32 = 0.38;
const ROW_IDLE: usize = 0;
const ROW_RUN: usize = 1;
const ROW_AIR: usize = 2;
const ROW_ATTACK: usize = 4;
const ROW_LAND: usize = 5;
const ATTACK_TIME: f32 = 0.32;

// Menu layout (logical 640x360 space).
const BTN_NEW: f32 = 158.0;
const BTN_CONT: f32 = 200.0;
const BTN_CTRL: f32 = 262.0;
const BTN_RESUME: f32 = 168.0;
const BTN_MAIN_MENU: f32 = 214.0;
const BTN_BACK: f32 = 292.0;
const BTN_REPLAY: f32 = 232.0;
const BTN_COMPLETE_MENU: f32 = 276.0;

#[derive(Clone, Copy, PartialEq)]
enum GameState {
    Menu,
    Playing,
    Paused,
    Controls,
    LevelComplete,
}

#[derive(Clone, Copy, PartialEq)]
enum EnemyKind {
    Sentinel,
    Stalker,
    Warden,
    Wisp,
}

struct Map {
    w: usize,
    h: usize,
    tiles: Vec<u8>,
}

impl Map {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            tiles: vec![TILE_EMPTY; w * h],
        }
    }

    /// Fills tiles in [x0..x1) x [y0..y1).
    fn fill(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, v: u8) {
        let ex = x1.min(self.w);
        let ey = y1.min(self.h);
        for y in y0..ey {
            for x in x0..ex {
                self.tiles[y * self.w + x] = v;
            }
        }
    }

    /// Places background pillars only in empty air so they never overwrite floors or ledges.
    fn fill_pillars(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) {
        let ex = x1.min(self.w);
        let ey = y1.min(self.h);
        for y in y0..ey {
            for x in x0..ex {
                if self.tiles[y * self.w + x] == TILE_EMPTY {
                    self.tiles[y * self.w + x] = TILE_PILLAR;
                }
            }
        }
    }

    fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || x >= self.w as i32 || y < 0 {
            return TILE_SOLID;
        }
        if y >= self.h as i32 {
            return TILE_EMPTY;
        }
        self.tiles[y as usize * self.w + x as usize]
    }

    fn solid(&self, x: i32, y: i32) -> bool {
        self.get(x, y) == TILE_SOLID
    }

    fn is_hazard(&self, x: i32, y: i32) -> bool {
        self.get(x, y) == TILE_THORNS
    }
}

struct Checkpoint {
    pos: Vec2,
    spawn_pos: Vec2,
    lit: bool,
}

struct SoulShard {
    pos: Vec2,
    collected: bool,
    phase: f32,
}

struct LoreTablet {
    pos: Vec2,
    title: &'static str,
    line1: &'static str,
    line2: &'static str,
    read: bool,
}

struct CrumblePlatform {
    rect: Rect,
    shake_timer: f32,
    respawn_timer: f32,
    triggered: bool,
    broken: bool,
}

impl CrumblePlatform {
    fn new(tx: f32, ty: f32, tw: f32) -> Self {
        Self {
            rect: Rect::new(tx * TILE, ty * TILE, tw * TILE, TILE),
            shake_timer: 0.0,
            respawn_timer: 0.0,
            triggered: false,
            broken: false,
        }
    }

    fn is_solid(&self) -> bool {
        !self.broken
    }
}

struct BreakableWall {
    rect: Rect,
    health: i32,
    hit_flash: f32,
    broken: bool,
}

impl BreakableWall {
    fn new(tx: f32, ty: f32, tw: f32, th: f32) -> Self {
        Self {
            rect: Rect::new(tx * TILE, ty * TILE, tw * TILE, th * TILE),
            health: 2,
            hit_flash: 0.0,
            broken: false,
        }
    }
}

struct IronBell {
    rect: Rect,
    anchor_y: f32,
    rung: bool,
    sway_timer: f32,
}

struct SoulWave {
    pos: Vec2,
    vel_x: f32,
    life: f32,
}

struct EnemyOrb {
    pos: Vec2,
    vel: Vec2,
    life: f32,
}

struct Particle {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    max_life: f32,
    size: f32,
    color: Color,
}

fn spawn_burst(
    particles: &mut Vec<Particle>,
    origin: Vec2,
    count: usize,
    speed: f32,
    color: Color,
    seed_offset: f32,
) {
    for i in 0..count {
        if particles.len() >= 72 {
            particles.remove(0);
        }
        let a = (i as f32 / count.max(1) as f32) * std::f32::consts::TAU + seed_offset;
        let sp = speed * (0.45 + ((i * 37) % 10) as f32 * 0.07);
        let max_life = 0.22 + ((i * 19) % 7) as f32 * 0.04;
        particles.push(Particle {
            pos: origin,
            vel: vec2(a.cos() * sp, a.sin() * sp - 25.0),
            life: max_life,
            max_life,
            size: 1.4 + (i % 3) as f32 * 0.7,
            color,
        });
    }
}

struct Level {
    map: Map,
    enemies: Vec<Enemy>,
    shards: Vec<SoulShard>,
    checkpoints: Vec<Checkpoint>,
    tablets: Vec<LoreTablet>,
    crumbles: Vec<CrumblePlatform>,
    walls: Vec<BreakableWall>,
    bell: IronBell,
    braziers: Vec<Vec2>,
    waves: Vec<SoulWave>,
    orbs: Vec<EnemyOrb>,
    particles: Vec<Particle>,
    exit_gate: Rect,
    gate_unlocked: bool,
    spawn_pos: Vec2,
    banner_title: &'static str,
    banner_sub: &'static str,
    banner_timer: f32,
    active_lore: Option<usize>,
    enemies_slain: usize,
    shards_collected: usize,
    clear_time: f32,
    hit_stop: f32,
    shake: f32,
}

impl Level {
    /// World 1, Level 1: "The Ashen Descent" (220 x 36 tiles).
    /// First of seven chapters leading to Vesper, the Hollow Bell-Keeper.
    fn world_1_1() -> Self {
        let (w, h) = (220, 36);
        let mut m = Map::new(w, h);

        // Outer cavern shell: ceiling, side walls, and deep bedrock.
        m.fill(0, 0, w, 3, TILE_SOLID);
        m.fill(0, 0, 2, h, TILE_SOLID);
        m.fill(w - 2, 0, w, h, TILE_SOLID);
        m.fill(0, h - 2, w, h, TILE_SOLID);

        // Natural uneven cavern ceiling ribs.
        m.fill(10, 3, 24, 5, TILE_SOLID);
        m.fill(36, 3, 46, 6, TILE_SOLID);
        m.fill(66, 3, 76, 5, TILE_SOLID);
        m.fill(92, 3, 102, 5, TILE_SOLID);
        m.fill(124, 3, 138, 6, TILE_SOLID);
        m.fill(152, 3, 164, 5, TILE_SOLID);
        m.fill(184, 3, 198, 5, TILE_SOLID);

        // ===================================================================
        // ZONE 1: THE SUNKEN THRESHOLD (x: 2..44)
        // Arrival shrine, Tablet #1, warm-up ledges, Shard #1, first Sentinel.
        // ===================================================================
        m.fill(2, 28, 44, h, TILE_SOLID);
        m.fill(13, 24, 18, 25, TILE_SOLID);
        m.fill(20, 20, 25, 21, TILE_SOLID);
        m.fill(40, 25, 44, 28, TILE_SOLID);

        m.fill_pillars(4, 5, 6, 28);
        m.fill_pillars(26, 5, 28, 28);
        m.fill_pillars(39, 6, 41, 25);

        // ===================================================================
        // ZONE 2: THE THORN CHASM (x: 44..84)
        // Obsidian thorns, crumbling slab, Bell-Wisp overhead, Stalker, Shard #2.
        // ===================================================================
        m.fill(44, 32, 84, h, TILE_SOLID);
        m.fill(44, 31, 84, 32, TILE_THORNS);

        m.fill(48, 25, 53, 26, TILE_SOLID);
        m.fill(57, 23, 64, 24, TILE_SOLID);
        m.fill(56, 18, 62, 19, TILE_SOLID);
        // x: 68..73 at y: 25 is a CrumblePlatform (added below).
        m.fill(78, 23, 83, 24, TILE_SOLID);

        m.fill_pillars(59, 5, 61, 31);
        m.fill_pillars(70, 5, 72, 31);

        // ===================================================================
        // ZONE 3: THE HOLLOW BELLWAY (x: 84..142)
        // Waystone checkpoint, Tablet #2, upper/lower split, hidden secret room!
        // ===================================================================
        m.fill(84, 24, 98, h, TILE_SOLID);
        // Secret chamber hollowed beneath the checkpoint terrace (behind BreakableWall at x=97).
        m.fill(92, 25, 98, 28, TILE_EMPTY);

        // Lower combat hall.
        m.fill(98, 28, 134, h, TILE_SOLID);
        m.fill(131, 26, 134, 28, TILE_SOLID);
        m.fill(134, 24, 142, h, TILE_SOLID);

        // Upper rafters route.
        m.fill(101, 20, 109, 21, TILE_SOLID);
        m.fill(113, 18, 122, 19, TILE_SOLID);
        m.fill(126, 21, 133, 22, TILE_SOLID);

        m.fill_pillars(88, 5, 90, 24);
        m.fill_pillars(104, 5, 106, 28);
        m.fill_pillars(117, 5, 119, 28);
        m.fill_pillars(136, 6, 138, 24);

        // ===================================================================
        // ZONE 4: THE OSSUARY DESCENT (x: 142..181)
        // Shielded Warden, hovering Bell-Wisp, crumbling pit bridge, Shard #4.
        // ===================================================================
        m.fill(142, 27, 152, h, TILE_SOLID);
        m.fill(152, 32, 158, h, TILE_SOLID);
        m.fill(152, 31, 158, 32, TILE_THORNS);
        m.fill(154, 27, 156, 32, TILE_SOLID);

        m.fill(158, 29, 176, h, TILE_SOLID);
        m.fill(158, 25, 161, 26, TILE_SOLID);
        m.fill(162, 22, 171, 23, TILE_SOLID);

        m.fill(176, 32, 181, h, TILE_SOLID);
        m.fill(176, 31, 181, 32, TILE_THORNS);

        m.fill_pillars(146, 5, 148, 27);
        m.fill_pillars(165, 5, 167, 29);

        // ===================================================================
        // ZONE 5: THE SEALED GATE (x: 181..218)
        // Ring the hanging Iron Bell on the upper ledge to unseal the Waygate!
        // ===================================================================
        m.fill(181, 28, 218, h, TILE_SOLID);
        m.fill(196, 26, 218, 28, TILE_SOLID);
        m.fill(184, 24, 187, 25, TILE_SOLID);
        m.fill(188, 20, 194, 21, TILE_SOLID);

        m.fill_pillars(198, 5, 200, 26);
        m.fill_pillars(210, 5, 212, 26);

        let start_spawn = vec2(5.0 * TILE, 28.0 * TILE - 24.0);

        let checkpoints = vec![
            Checkpoint {
                pos: vec2(5.0 * TILE, 28.0 * TILE),
                spawn_pos: start_spawn,
                lit: true,
            },
            Checkpoint {
                pos: vec2(90.0 * TILE, 24.0 * TILE),
                spawn_pos: vec2(90.0 * TILE, 24.0 * TILE - 24.0),
                lit: false,
            },
        ];

        let tablets = vec![
            LoreTablet {
                pos: vec2(11.0 * TILE, 28.0 * TILE),
                title: "INSCRIPTION I",
                line1: "THE BELLS FELL SILENT WHEN THE HUSH CREPT UP FROM BELOW.",
                line2: "WALK LIGHTLY, VESSEL. THE STONE REMEMBERS EVERY STEP.",
                read: false,
            },
            LoreTablet {
                pos: vec2(94.0 * TILE, 24.0 * TILE),
                title: "INSCRIPTION II",
                line1: "SEVEN GATES WERE SEALED TO BIND THE BELL-KEEPER IN THE DEEP.",
                line2: "DASH THROUGH A WARDEN'S GUARD, OR CLEAVE IT WITH FULL SOUL.",
                read: false,
            },
            LoreTablet {
                pos: vec2(94.0 * TILE, 28.0 * TILE),
                title: "HIDDEN VERSE",
                line1: "ONLY ONE BORN OF ASH MAY STRIKE THE SEVEN IRON BELLS.",
                line2: "AT THE BOTTOM OF THE DESCENT, VESPER STILL LISTENS.",
                read: false,
            },
        ];

        let crumbles = vec![
            CrumblePlatform::new(68.0, 25.0, 5.0),
            CrumblePlatform::new(177.0, 29.0, 3.0),
        ];

        let walls = vec![BreakableWall::new(97.0, 25.0, 1.0, 3.0)];

        let shards = vec![
            SoulShard { pos: vec2(22.5 * TILE, 18.2 * TILE), collected: false, phase: 0.0 },
            SoulShard { pos: vec2(59.0 * TILE, 16.2 * TILE), collected: false, phase: 1.1 },
            SoulShard { pos: vec2(95.5 * TILE, 26.5 * TILE), collected: false, phase: 2.0 },
            SoulShard { pos: vec2(128.0 * TILE, 26.2 * TILE), collected: false, phase: 2.9 },
            SoulShard { pos: vec2(166.5 * TILE, 20.2 * TILE), collected: false, phase: 3.8 },
            SoulShard { pos: vec2(193.0 * TILE, 18.2 * TILE), collected: false, phase: 4.9 },
        ];

        let enemies = vec![
            // Zone 1: Threshold guard.
            Enemy::spawn(EnemyKind::Sentinel, 33.0, 28.0, 27.0, 38.0),
            // Zone 2: Chasm Stalker + hovering Bell-Wisp.
            Enemy::spawn(EnemyKind::Stalker, 60.0, 23.0, 57.5, 62.5),
            Enemy::spawn_wisp(69.5, 17.5),
            // Zone 3: Lower hall guards + Upper rafter Stalker.
            Enemy::spawn(EnemyKind::Sentinel, 108.0, 28.0, 101.0, 114.0),
            Enemy::spawn(EnemyKind::Stalker, 124.0, 28.0, 118.0, 129.0),
            Enemy::spawn(EnemyKind::Stalker, 117.0, 18.0, 113.5, 120.5),
            // Zone 4: Descent Sentinel + Ossuary Shielded Warden + hovering Bell-Wisp.
            Enemy::spawn(EnemyKind::Sentinel, 147.0, 27.0, 143.0, 150.5),
            Enemy::spawn(EnemyKind::Warden, 167.0, 29.0, 160.0, 174.0),
            Enemy::spawn_wisp(169.0, 17.5),
            // Zone 5: Gate approach Stalker + Gatekeeper Warden.
            Enemy::spawn(EnemyKind::Stalker, 188.0, 28.0, 182.5, 194.5),
            Enemy::spawn(EnemyKind::Warden, 203.0, 26.0, 197.5, 208.0),
        ];

        let braziers = vec![
            vec2(8.0 * TILE, 28.0 * TILE),
            vec2(41.5 * TILE, 25.0 * TILE),
            vec2(86.5 * TILE, 24.0 * TILE),
            vec2(137.0 * TILE, 24.0 * TILE),
            vec2(160.0 * TILE, 29.0 * TILE),
            vec2(197.0 * TILE, 26.0 * TILE),
            vec2(215.0 * TILE, 26.0 * TILE),
        ];

        let bell = IronBell {
            rect: Rect::new(190.0 * TILE, 17.5 * TILE, 2.0 * TILE, 2.0 * TILE),
            anchor_y: 5.0 * TILE,
            rung: false,
            sway_timer: 0.0,
        };

        let exit_gate = Rect::new(211.0 * TILE, 26.0 * TILE - 48.0, 32.0, 48.0);

        Self {
            map: m,
            enemies,
            shards,
            checkpoints,
            tablets,
            crumbles,
            walls,
            bell,
            braziers,
            waves: Vec::new(),
            orbs: Vec::new(),
            particles: Vec::new(),
            exit_gate,
            gate_unlocked: false,
            spawn_pos: start_spawn,
            banner_title: "WORLD 1 - 1",
            banner_sub: "THE ASHEN DESCENT",
            banner_timer: 3.4,
            active_lore: None,
            enemies_slain: 0,
            shards_collected: 0,
            clear_time: 0.0,
            hit_stop: 0.0,
            shake: 0.0,
        }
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
    soul: f32,
    invuln: f32,
    attack_active: f32,
    attack_cooldown: f32,
    pogo_used: bool,
    // Animation bookkeeping (does not affect physics).
    anim_time: f32,
    run_phase: f32,
    land_timer: f32,
    dash_timer: f32,
    dash_cooldown: f32,
    flip_timer: f32,
}

impl Player {
    fn at(spawn: Vec2) -> Self {
        Self {
            pos: spawn,
            vel: Vec2::ZERO,
            size: vec2(12.0, 24.0),
            on_ground: false,
            coyote: 0.0,
            buffer: 0.0,
            facing: 1.0,
            health: 5,
            soul: 0.0,
            invuln: 0.6,
            attack_active: 0.0,
            attack_cooldown: 0.0,
            pogo_used: false,
            anim_time: 0.0,
            run_phase: 0.0,
            land_timer: 0.0,
            dash_timer: 0.0,
            dash_cooldown: 0.0,
            flip_timer: 0.0,
        }
    }

    fn collides(&self, map: &Map, crumbles: &[CrumblePlatform], walls: &[BreakableWall]) -> bool {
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

        let p_rect = Rect::new(self.pos.x, self.pos.y, self.size.x, self.size.y);
        for c in crumbles {
            if c.is_solid() && overlaps(p_rect, c.rect) {
                return true;
            }
        }
        for w in walls {
            if !w.broken && overlaps(p_rect, w.rect) {
                return true;
            }
        }
        false
    }

    fn touches_hazard(&self, map: &Map) -> bool {
        let x0 = ((self.pos.x + 2.0) / TILE).floor() as i32;
        let x1 = ((self.pos.x + self.size.x - 2.0) / TILE).floor() as i32;
        let y0 = ((self.pos.y + 5.0) / TILE).floor() as i32;
        let y1 = ((self.pos.y + self.size.y - 1.0) / TILE).floor() as i32;

        for y in y0..=y1 {
            for x in x0..=x1 {
                if map.is_hazard(x, y) {
                    return true;
                }
            }
        }
        false
    }

    fn move_axis(
        &mut self,
        map: &Map,
        crumbles: &[CrumblePlatform],
        walls: &[BreakableWall],
        amount: f32,
        horizontal: bool,
    ) {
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

            if self.collides(map, crumbles, walls) {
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
        crumbles: &[CrumblePlatform],
        walls: &[BreakableWall],
        spawn_pos: Vec2,
        dir: f32,
        jump_pressed: bool,
        jump_held: bool,
        attack_pressed: bool,
    ) -> bool {
        let was_airborne = !self.on_ground;
        let vy_in = self.vel.y;
        let mut fired_wave = false;

        self.invuln = (self.invuln - DT).max(0.0);
        self.dash_timer = (self.dash_timer - DT).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - DT).max(0.0);
        self.flip_timer = (self.flip_timer - DT).max(0.0);
        self.attack_active = (self.attack_active - DT).max(0.0);
        self.attack_cooldown = (self.attack_cooldown - DT).max(0.0);

        if attack_pressed && self.attack_cooldown <= 0.0 {
            self.attack_active = 0.18;
            self.attack_cooldown = 0.32;
            self.pogo_used = false;
            if self.soul >= 100.0 {
                self.soul = 0.0;
                fired_wave = true;
            }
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

        if self.dash_timer <= 0.0 {
            if dir != 0.0 {
                self.vel.x += dir * ACCEL * DT;
                self.vel.x = self.vel.x.clamp(-MAX_SPEED, MAX_SPEED);
                self.facing = dir;
            } else if self.vel.x > 0.0 {
                self.vel.x = (self.vel.x - FRICTION * DT).max(0.0);
            } else {
                self.vel.x = (self.vel.x + FRICTION * DT).min(0.0);
            }
        }

        if self.dash_timer <= 0.0 && self.buffer > 0.0 && self.coyote > 0.0 {
            self.vel.y = JUMP_FORCE;
            self.buffer = 0.0;
            self.coyote = 0.0;
            self.on_ground = false;
        }

        if self.dash_timer <= 0.0 && !jump_held && self.vel.y < -200.0 {
            self.vel.y = -200.0;
        }

        if self.dash_timer <= 0.0 {
            self.vel.y = (self.vel.y + GRAVITY * DT).min(MAX_FALL);
        }

        self.on_ground = false;
        self.move_axis(map, crumbles, walls, self.vel.y * DT, false);
        self.move_axis(map, crumbles, walls, self.vel.x * DT, true);

        // Ground probe.
        self.pos.y += 1.0;
        if self.collides(map, crumbles, walls) {
            self.on_ground = true;
        }
        self.pos.y -= 1.0;

        // Animation bookkeeping.
        self.anim_time += DT;
        if self.on_ground && was_airborne && vy_in > 170.0 {
            self.land_timer = 0.16;
        }
        self.land_timer = (self.land_timer - DT).max(0.0);
        if self.on_ground && self.vel.x.abs() > 12.0 {
            self.run_phase += self.vel.x.abs() / MAX_SPEED * 13.0 * DT;
        }

        if self.pos.y > map.h as f32 * TILE + 100.0 {
            *self = Player::at(spawn_pos);
        }

        fired_wave
    }
}

struct Enemy {
    kind: EnemyKind,
    pos: Vec2,
    home: Vec2,
    size: Vec2,
    min_x: f32,
    max_x: f32,
    health: i32,
    max_health: i32,
    facing: f32,
    patrol_dir: f32,
    hurt_timer: f32,
    guard_flash: f32,
    attack_timer: f32,
    attack_windup: f32,
    lunge_timer: f32,
    hover_phase: f32,
    alive: bool,
}

impl Enemy {
    fn spawn(kind: EnemyKind, tile_x: f32, floor_tile_y: f32, min_tile_x: f32, max_tile_x: f32) -> Self {
        let (size, max_health) = match kind {
            EnemyKind::Sentinel => (vec2(18.0, 24.0), 3),
            EnemyKind::Stalker => (vec2(16.0, 20.0), 2),
            EnemyKind::Warden => (vec2(22.0, 30.0), 5),
            EnemyKind::Wisp => (vec2(16.0, 18.0), 2),
        };
        let pos = vec2(tile_x * TILE, floor_tile_y * TILE - size.y);
        Self {
            kind,
            pos,
            home: pos,
            size,
            min_x: min_tile_x * TILE,
            max_x: max_tile_x * TILE - size.x,
            health: max_health,
            max_health,
            facing: -1.0,
            patrol_dir: 1.0,
            hurt_timer: 0.0,
            guard_flash: 0.0,
            attack_timer: 0.0,
            attack_windup: 0.0,
            lunge_timer: 0.0,
            hover_phase: tile_x * 0.37,
            alive: true,
        }
    }

    fn spawn_wisp(tile_x: f32, tile_y: f32) -> Self {
        let size = vec2(16.0, 18.0);
        let pos = vec2(tile_x * TILE, tile_y * TILE);
        Self {
            kind: EnemyKind::Wisp,
            pos,
            home: pos,
            size,
            min_x: (tile_x - 3.0) * TILE,
            max_x: (tile_x + 3.0) * TILE,
            health: 2,
            max_health: 2,
            facing: -1.0,
            patrol_dir: 1.0,
            hurt_timer: 0.0,
            guard_flash: 0.0,
            attack_timer: 1.4,
            attack_windup: 0.0,
            lunge_timer: 0.0,
            hover_phase: tile_x * 0.41,
            alive: true,
        }
    }

    fn weapon_reach(&self) -> f32 {
        match self.kind {
            EnemyKind::Sentinel => 30.0,
            EnemyKind::Stalker => 22.0,
            EnemyKind::Warden => 38.0,
            EnemyKind::Wisp => 0.0,
        }
    }

    /// Wardens guard frontal melee swings unless winding up, thrusting, or stunned.
    fn is_guarding(&self) -> bool {
        self.kind == EnemyKind::Warden
            && self.attack_windup <= 0.0
            && !self.is_thrusting()
            && self.hurt_timer <= 0.0
    }

    fn update(&mut self, player: &Player, orbs: &mut Vec<EnemyOrb>) {
        if !self.alive {
            return;
        }

        self.hurt_timer = (self.hurt_timer - DT).max(0.0);
        self.guard_flash = (self.guard_flash - DT).max(0.0);
        self.attack_timer = (self.attack_timer - DT).max(0.0);
        self.attack_windup = (self.attack_windup - DT).max(0.0);
        self.lunge_timer = (self.lunge_timer - DT).max(0.0);

        let dx = (player.pos.x + player.size.x * 0.5) - (self.pos.x + self.size.x * 0.5);
        let dy = (player.pos.y + player.size.y * 0.5) - (self.pos.y + self.size.y * 0.5);

        if self.kind == EnemyKind::Wisp {
            self.hover_phase += DT * 2.2;
            self.pos.x = self.home.x + (self.hover_phase * 0.65).sin() * 26.0;
            self.pos.y = self.home.y + self.hover_phase.sin() * 9.0;
            self.facing = if dx >= 0.0 { 1.0 } else { -1.0 };

            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 240.0 {
                if self.attack_windup > 0.0 && self.attack_windup - DT <= 0.0 {
                    // Release aimed violet orb.
                    let dir = vec2(dx, dy).normalize_or_zero();
                    orbs.push(EnemyOrb {
                        pos: self.pos + self.size * 0.5,
                        vel: dir * 115.0,
                        life: 2.6,
                    });
                }
                if self.attack_timer <= 0.0 && self.attack_windup <= 0.0 {
                    self.attack_windup = 0.48;
                    self.attack_timer = 2.55;
                }
            }
            return;
        }

        let (aggro_x, chase_speed, patrol_speed, attack_dist, windup, cooldown) = match self.kind {
            EnemyKind::Sentinel => (150.0, 52.0, 32.0, 34.0, 0.30, 1.05),
            EnemyKind::Stalker => (175.0, 80.0, 44.0, 68.0, 0.24, 1.02),
            EnemyKind::Warden => (175.0, 42.0, 24.0, 42.0, 0.36, 1.22),
            EnemyKind::Wisp => (0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        };

        // Stalker burst lunge right after its crouch windup finishes.
        if self.kind == EnemyKind::Stalker && self.lunge_timer > 0.0 {
            self.pos.x += self.facing * 185.0 * DT;
            self.pos.x = self.pos.x.clamp(self.min_x, self.max_x.max(self.min_x));
            return;
        }

        if dx.abs() < aggro_x && dy.abs() < 60.0 {
            if self.attack_windup <= 0.0 {
                self.facing = if dx >= 0.0 { 1.0 } else { -1.0 };
            }

            if self.kind == EnemyKind::Stalker
                && self.attack_windup > 0.0
                && self.attack_windup - DT <= 0.0
            {
                self.lunge_timer = 0.16;
            }

            if dx.abs() > attack_dist && self.attack_windup <= 0.0 {
                self.pos.x += self.facing * chase_speed * DT;
            } else if self.attack_timer <= 0.0 && self.attack_windup <= 0.0 {
                self.attack_windup = windup;
                self.attack_timer = cooldown;
            }
        } else {
            self.pos.x += self.patrol_dir * patrol_speed * DT;

            if self.pos.x <= self.min_x {
                self.pos.x = self.min_x;
                self.patrol_dir = 1.0;
            } else if self.pos.x >= self.max_x {
                self.pos.x = self.max_x;
                self.patrol_dir = -1.0;
            }

            self.facing = self.patrol_dir;
        }

        self.pos.x = self.pos.x.clamp(self.min_x, self.max_x.max(self.min_x));
    }

    fn damage(&mut self, amount: i32, direction: f32) {
        if !self.alive || self.hurt_timer > 0.0 {
            return;
        }

        let knock = match self.kind {
            EnemyKind::Warden => 7.0,
            EnemyKind::Wisp => 0.0,
            _ => 13.0,
        };
        self.health -= amount;
        self.hurt_timer = 0.24;
        if self.kind != EnemyKind::Wisp {
            self.pos.x = (self.pos.x + direction * knock).clamp(self.min_x, self.max_x.max(self.min_x));
        }

        if self.health <= 0 {
            self.alive = false;
        }
    }

    fn is_thrusting(&self) -> bool {
        match self.kind {
            EnemyKind::Sentinel => {
                self.attack_timer > 0.72 && self.attack_timer < 0.88 && self.attack_windup <= 0.0
            }
            EnemyKind::Stalker => {
                self.lunge_timer > 0.0
                    || (self.attack_timer > 0.68 && self.attack_timer < 0.84 && self.attack_windup <= 0.0)
            }
            EnemyKind::Warden => {
                self.attack_timer > 0.74 && self.attack_timer < 0.92 && self.attack_windup <= 0.0
            }
            EnemyKind::Wisp => false,
        }
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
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

// ===========================================================================
// Screen-space UI (drawn at native resolution).
// ===========================================================================

#[derive(Clone, Copy)]
struct Ui {
    s: f32,
    ox: f32,
    oy: f32,
    sw: f32,
    sh: f32,
}

impl Ui {
    fn new() -> Self {
        let sw = screen_width().max(1.0);
        let sh = screen_height().max(1.0);
        let s = (sw / W).min(sh / H).max(0.1);
        Self {
            s,
            ox: (sw - W * s) * 0.5,
            oy: (sh - H * s) * 0.5,
            sw,
            sh,
        }
    }

    fn pt(&self, x: f32, y: f32) -> Vec2 {
        vec2(self.ox + x * self.s, self.oy + y * self.s)
    }

    fn to_logical(&self, p: Vec2) -> Vec2 {
        vec2((p.x - self.ox) / self.s, (p.y - self.oy) / self.s)
    }

    fn line(&self) -> f32 {
        (self.s * 0.55).max(1.0)
    }
}

struct View {
    w: f32,
    h: f32,
}

impl View {
    fn new() -> Self {
        let aspect = (screen_width() / screen_height().max(1.0)).clamp(0.5, 4.0);
        let w = (H * aspect).clamp(W, 960.0);
        Self { w, h: w / aspect }
    }
}

fn menu_rect(y: f32) -> Rect {
    Rect::new(220.0, y, 200.0, 34.0)
}

fn hit(r: Rect, p: Vec2) -> bool {
    r.contains(p)
}

fn pointer_pressed() -> Option<Vec2> {
    if is_mouse_button_pressed(MouseButton::Left) {
        let (x, y) = mouse_position();
        return Some(vec2(x, y));
    }

    for t in touches() {
        if t.phase == TouchPhase::Started {
            return Some(t.position);
        }
    }
    None
}

fn text_px(ui: &Ui, size: f32) -> u16 {
    (size * ui.s).round().clamp(6.0, 400.0) as u16
}

fn ui_text(
    ui: &Ui,
    font: Option<&Font>,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    color: Color,
    align: f32,
) {
    let px = text_px(ui, size);
    let d = measure_text(text, font, px, 1.0);
    let p = ui.pt(x, y);
    draw_text_ex(
        text,
        (p.x - d.width * align).round(),
        p.y.round(),
        TextParams {
            font,
            font_size: px,
            color,
            ..Default::default()
        },
    );
}

fn ui_text_tracked(
    ui: &Ui,
    font: Option<&Font>,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    track: f32,
    color: Color,
) {
    let px = text_px(ui, size);
    let tr = track * ui.s;
    let mut buf = [0u8; 4];

    let mut total = 0.0;
    let mut n = 0;
    for ch in text.chars() {
        let s: &str = ch.encode_utf8(&mut buf);
        total += measure_text(s, font, px, 1.0).width;
        n += 1;
    }
    if n > 1 {
        total += tr * (n - 1) as f32;
    }

    let p = ui.pt(x, y);
    let mut cx = p.x - total * 0.5;
    let cy = p.y.round();
    for ch in text.chars() {
        let s: &str = ch.encode_utf8(&mut buf);
        let w = measure_text(s, font, px, 1.0).width;
        draw_text_ex(
            s,
            cx.round(),
            cy,
            TextParams {
                font,
                font_size: px,
                color,
                ..Default::default()
            },
        );
        cx += w + tr;
    }
}

fn draw_label(font: Option<&Font>, text: &str, c: Vec2, px: u16, color: Color) {
    let d = measure_text(text, font, px, 1.0);
    draw_text_ex(
        text,
        (c.x - d.width * 0.5).round(),
        (c.y + px as f32 * 0.34).round(),
        TextParams {
            font,
            font_size: px,
            color,
            ..Default::default()
        },
    );
}

fn draw_frame(ui: &Ui) {
    let lw = ui.line();
    let m = 12.0 * ui.s;
    let c = Color::new(0.75, 0.72, 0.82, 0.20);
    draw_rectangle_lines(m, m, ui.sw - 2.0 * m, ui.sh - 2.0 * m, lw, c);

    let b = Color::new(0.80, 0.77, 0.88, 0.60);
    let l = 22.0 * ui.s;
    let t = lw * 1.8;
    let (x0, y0, x1, y1) = (m, m, ui.sw - m, ui.sh - m);
    draw_line(x0, y0, x0 + l, y0, t, b);
    draw_line(x0, y0, x0, y0 + l, t, b);
    draw_line(x1, y0, x1 - l, y0, t, b);
    draw_line(x1, y0, x1, y0 + l, t, b);
    draw_line(x0, y1, x0 + l, y1, t, b);
    draw_line(x0, y1, x0, y1 - l, t, b);
    draw_line(x1, y1, x1 - l, y1, t, b);
    draw_line(x1, y1, x1, y1 - l, t, b);

    draw_circle(ui.sw * 0.5, m, 2.4 * ui.s, PURPLE);
}

fn draw_divider(ui: &Ui, cx: f32, y: f32, half: f32) {
    let lw = ui.line();
    let c = Color::new(0.78, 0.74, 0.86, 0.45);
    let a = ui.pt(cx - half, y);
    let b = ui.pt(cx - 9.0, y);
    let d = ui.pt(cx + 9.0, y);
    let e = ui.pt(cx + half, y);
    draw_line(a.x, a.y, b.x, b.y, lw, c);
    draw_line(d.x, d.y, e.x, e.y, lw, c);
    let m = ui.pt(cx, y);
    draw_poly(m.x, m.y, 4, 4.2 * ui.s, 0.0, PURPLE);
}

fn draw_motes(time: f32, w: f32, h: f32, k: f32) {
    let lw = w / k;
    for i in 0..18 {
        let seed = i as f32;
        let drift = (time * (4.0 + seed % 3.0) + seed * 71.0).rem_euclid(lw + 40.0);
        let x = (drift - 20.0) * k;
        let bob = (time * (0.65 + seed * 0.025) + seed).sin() * 10.0;
        let band = (i * 47 % 270) as f32 / 270.0;
        let y = (0.12 + band * 0.75) * h + bob * k;
        let pulse = 0.45 + 0.35 * (time * 1.7 + seed).sin().abs();
        let radius = (0.8 + (i % 3) as f32 * 0.45) * k;

        draw_circle(x, y, radius * 3.0, Color::new(0.65, 0.25, 0.91, 0.075 * pulse));
        draw_circle(x, y, radius, Color::new(0.88, 0.66, 1.0, 0.72 * pulse));
    }
}

fn draw_backdrop(ui: &Ui, bg: &Texture2D, time: f32, dim: f32) {
    clear_background(DARK);

    let scale = (ui.sw / bg.width().max(1.0)).max(ui.sh / bg.height().max(1.0));
    let dw = bg.width() * scale;
    let dh = bg.height() * scale;
    draw_texture_ex(
        bg,
        (ui.sw - dw) * 0.5,
        (ui.sh - dh) * 0.5,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(dw, dh)),
            ..Default::default()
        },
    );
    draw_rectangle(0.0, 0.0, ui.sw, ui.sh, Color::new(0.02, 0.012, 0.04, dim));

    let steps = 16;
    let step = ui.sh * 0.022;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let c = Color::new(0.0, 0.0, 0.0, 0.085 * (1.0 - t));
        let o = i as f32 * step;
        draw_rectangle(0.0, o, ui.sw, step, c);
        draw_rectangle(0.0, ui.sh - o - step, ui.sw, step, c);
        draw_rectangle(o, 0.0, step, ui.sh, c);
        draw_rectangle(ui.sw - o - step, 0.0, step, ui.sh, c);
    }

    draw_motes(time, ui.sw, ui.sh, ui.sh / H);
}

fn draw_menu_button(
    ui: &Ui,
    font: Option<&Font>,
    text: &str,
    y: f32,
    selected: bool,
    enabled: bool,
) {
    let r = menu_rect(y);
    let a = ui.pt(r.x, r.y);
    let (w, h) = (r.w * ui.s, r.h * ui.s);
    let lw = ui.line();

    if selected {
        let g = 3.0 * ui.s;
        draw_rectangle(
            a.x - g,
            a.y - g,
            w + 2.0 * g,
            h + 2.0 * g,
            Color::new(0.45, 0.18, 0.65, 0.12),
        );
        draw_rectangle(a.x, a.y, w, h, Color::new(0.30, 0.12, 0.44, 0.60));
        draw_rectangle_lines(a.x, a.y, w, h, lw, PURPLE);
        draw_rectangle(
            a.x + 6.0 * ui.s,
            a.y + 7.0 * ui.s,
            2.0 * ui.s,
            h - 14.0 * ui.s,
            PURPLE,
        );
    } else {
        draw_rectangle(a.x, a.y, w, h, Color::new(0.04, 0.03, 0.07, 0.60));
        let edge = if enabled { 0.32 } else { 0.14 };
        draw_rectangle_lines(a.x, a.y, w, h, lw, Color::new(0.80, 0.78, 0.88, edge));
    }

    let col = if !enabled {
        Color::new(0.52, 0.50, 0.58, 0.75)
    } else if selected {
        WHITE
    } else {
        ASH
    };
    ui_text_tracked(ui, font, text, r.x + r.w * 0.5, r.y + 22.5, 14.0, 2.6, col);
}

fn draw_menu(ui: &Ui, font: Option<&Font>, bg: &Texture2D, time: f32) {
    draw_backdrop(ui, bg, time, 0.70);
    draw_frame(ui);

    let glow = Color::new(0.62, 0.28, 0.95, 0.16);
    for (dx, dy) in [(-1.8f32, 0.0f32), (1.8, 0.0), (0.0, -1.8), (0.0, 1.8)] {
        ui_text_tracked(ui, font, "HOLLOW", 320.0 + dx, 98.0 + dy, 56.0, 12.0, glow);
    }
    ui_text_tracked(
        ui,
        font,
        "HOLLOW",
        320.0,
        98.0,
        56.0,
        12.0,
        Color::new(0.96, 0.94, 1.0, 1.0),
    );
    ui_text_tracked(
        ui,
        font,
        "WORLD 1-1: THE ASHEN DESCENT",
        320.0,
        124.0,
        10.0,
        3.0,
        PURPLE,
    );
    draw_divider(ui, 320.0, 138.0, 92.0);

    draw_menu_button(ui, font, "NEW GAME", BTN_NEW, true, true);
    draw_menu_button(ui, font, "CONTINUE", BTN_CONT, false, false);
    ui_text(
        ui,
        font,
        "NO SAVE DATA",
        320.0,
        BTN_CONT + 34.0 + 12.0,
        8.0,
        Color::new(0.58, 0.55, 0.66, 0.85),
        0.5,
    );
    draw_menu_button(ui, font, "CONTROLS", BTN_CTRL, false, true);

    ui_text_tracked(
        ui,
        font,
        "SEVEN GATES SEAL THE BELL-KEEPER",
        320.0,
        336.0,
        8.5,
        2.8,
        Color::new(0.62, 0.59, 0.70, 0.85),
    );
}

fn draw_controls(ui: &Ui, font: Option<&Font>, bg: &Texture2D, time: f32) {
    draw_backdrop(ui, bg, time, 0.84);
    draw_frame(ui);

    ui_text_tracked(ui, font, "CONTROLS", 320.0, 68.0, 28.0, 8.0, WHITE);
    draw_divider(ui, 320.0, 84.0, 84.0);

    let rows = [
        ("MOVE", "A / D  OR  ARROW KEYS"),
        ("JUMP", "SPACE / Z / UP"),
        ("DASH", "DOUBLE-TAP LEFT / RIGHT"),
        ("FLIP", "DOUBLE-TAP JUMP"),
        ("ATTACK", "X / K  (FULL SOUL = WAVE)"),
        ("POGO", "ATTACK MID-AIR ON FOES / THORNS"),
        ("PAUSE", "ESC / P  OR  TOP-RIGHT"),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = 114.0 + i as f32 * 23.0;
        ui_text(ui, font, k, 155.0, y, 11.0, PURPLE, 0.0);
        ui_text(ui, font, v, 250.0, y, 11.5, ASH, 0.0);
    }

    draw_menu_button(ui, font, "BACK", BTN_BACK, true, true);
}

fn draw_pause(ui: &Ui, font: Option<&Font>) {
    draw_rectangle(0.0, 0.0, ui.sw, ui.sh, Color::new(0.01, 0.005, 0.03, 0.76));
    ui_text_tracked(ui, font, "PAUSED", 320.0, 112.0, 36.0, 9.0, WHITE);
    ui_text_tracked(
        ui,
        font,
        "THE WORLD HOLDS ITS BREATH",
        320.0,
        134.0,
        9.5,
        3.0,
        PURPLE,
    );
    draw_divider(ui, 320.0, 147.0, 84.0);
    draw_menu_button(ui, font, "RESUME", BTN_RESUME, true, true);
    draw_menu_button(ui, font, "MAIN MENU", BTN_MAIN_MENU, false, true);
}

fn draw_level_complete(ui: &Ui, font: Option<&Font>, level: &Level) {
    draw_rectangle(0.0, 0.0, ui.sw, ui.sh, Color::new(0.015, 0.008, 0.035, 0.86));
    draw_frame(ui);

    ui_text_tracked(ui, font, "WORLD 1-1 CLEARED", 320.0, 82.0, 26.0, 6.0, WHITE);
    ui_text_tracked(ui, font, "THE ASHEN DESCENT", 320.0, 104.0, 10.0, 3.2, PURPLE);
    draw_divider(ui, 320.0, 118.0, 96.0);

    let mins = (level.clear_time / 60.0).floor() as i32;
    let secs = (level.clear_time % 60.0).floor() as i32;
    let time_str = format!("{:02}:{:02}", mins, secs);
    let shards_str = format!("{} / {}", level.shards_collected, level.shards.len());
    let foes_str = format!("{} / {}", level.enemies_slain, level.enemies.len());
    let lore_read = level.tablets.iter().filter(|t| t.read).count();
    let lore_str = format!("{} / {}", lore_read, level.tablets.len());

    ui_text(ui, font, "CLEAR TIME", 210.0, 144.0, 11.0, PURPLE, 0.0);
    ui_text(ui, font, &time_str, 430.0, 144.0, 12.0, ASH, 1.0);

    ui_text(ui, font, "SOUL SHARDS", 210.0, 165.0, 11.0, PURPLE, 0.0);
    ui_text(ui, font, &shards_str, 430.0, 165.0, 12.0, ASH, 1.0);

    ui_text(ui, font, "FOES VANQUISHED", 210.0, 186.0, 11.0, PURPLE, 0.0);
    ui_text(ui, font, &foes_str, 430.0, 186.0, 12.0, ASH, 1.0);

    ui_text(ui, font, "LORE TABLETS", 210.0, 207.0, 11.0, PURPLE, 0.0);
    ui_text(ui, font, &lore_str, 430.0, 207.0, 12.0, ASH, 1.0);

    draw_menu_button(ui, font, "PLAY AGAIN", BTN_REPLAY, true, true);
    draw_menu_button(ui, font, "MAIN MENU", BTN_COMPLETE_MENU, false, true);

    ui_text_tracked(
        ui,
        font,
        "THE FIRST SEAL BREAKS. BELOW WAITS THE WEEPING CISTERN...",
        320.0,
        332.0,
        8.0,
        2.0,
        Color::new(0.72, 0.64, 0.84, 0.90),
    );
}

fn pause_rect(ui: &Ui) -> Rect {
    let s = (ui.sh * 0.085).max(44.0);
    let m = s * 0.35;
    Rect::new(ui.sw - s - m, m, s, s)
}

/// Health masks, Soul Vessel meter, Shard counter, banners, and Lore whispers.
fn draw_hud(
    ui: &Ui,
    font: Option<&Font>,
    player: &Player,
    level: &Level,
    time: f32,
    show_pause_button: bool,
) {
    let k = ui.sh / H;
    for i in 0..5 {
        let c = if i < player.health {
            ASH
        } else {
            Color::new(0.25, 0.22, 0.28, 0.8)
        };
        let x = (22.0 + i as f32 * 16.0) * k;
        let y = 24.0 * k;
        draw_circle(x, y, 5.8 * k, Color::new(0.0, 0.0, 0.0, 0.45));
        draw_circle(x, y, 5.2 * k, c);
        draw_circle(x, y, 2.2 * k, DARK);
    }

    // Soul Gauge bar right below health masks (glows white-violet when full = Soul Wave ready).
    let bar_x = 16.0 * k;
    let bar_y = 36.0 * k;
    let bar_w = 74.0 * k;
    let bar_h = 5.5 * k;
    let ratio = (player.soul / 100.0).clamp(0.0, 1.0);
    let full = player.soul >= 100.0;
    draw_rectangle(bar_x, bar_y, bar_w, bar_h, Color::new(0.04, 0.03, 0.07, 0.78));
    let fill_col = if full {
        let pulse = 0.78 + 0.22 * (time * 8.0).sin();
        Color::new(0.88 * pulse + 0.12, 0.65 * pulse + 0.25, 1.0, 1.0)
    } else {
        PURPLE
    };
    draw_rectangle(bar_x, bar_y, bar_w * ratio, bar_h, fill_col);
    draw_rectangle_lines(
        bar_x,
        bar_y,
        bar_w,
        bar_h,
        (1.0 * k).max(1.0),
        Color::new(0.82, 0.76, 0.92, if full { 0.95 } else { 0.45 }),
    );

    // Soul Shard counter + Bell objective status.
    let sx = 22.0 * k;
    let sy = 53.0 * k;
    draw_poly(sx, sy, 4, 4.0 * k, 0.0, PURPLE);
    let shard_text = if full {
        format!("{} / {}  •  WAVE READY", level.shards_collected, level.shards.len())
    } else if level.gate_unlocked {
        format!("{} / {}  •  GATE OPEN", level.shards_collected, level.shards.len())
    } else {
        format!("{} / {}  •  RING BELL", level.shards_collected, level.shards.len())
    };
    let px = (9.5 * k).round().clamp(8.0, 80.0) as u16;
    draw_text_ex(
        &shard_text,
        (sx + 8.5 * k).round(),
        (sy + 3.2 * k).round(),
        TextParams {
            font,
            font_size: px,
            color: if full {
                Color::new(0.96, 0.88, 1.0, 0.98)
            } else {
                Color::new(0.84, 0.80, 0.92, 0.90)
            },
            ..Default::default()
        },
    );

    // Fading zone / event banner near the top-center.
    if level.banner_timer > 0.0 {
        let alpha = if level.banner_timer < 0.7 {
            (level.banner_timer / 0.7).clamp(0.0, 1.0)
        } else {
            1.0
        };
        ui_text_tracked(
            ui,
            font,
            level.banner_title,
            320.0,
            46.0,
            18.0,
            5.0,
            Color::new(0.95, 0.93, 1.0, alpha),
        );
        ui_text_tracked(
            ui,
            font,
            level.banner_sub,
            320.0,
            63.0,
            8.5,
            3.0,
            Color::new(0.72, 0.42, 0.98, alpha),
        );
    }

    // Lore Tablet whisper panel (top-center below banner so it never blocks touch buttons).
    if let Some(idx) = level.active_lore {
        if let Some(tab) = level.tablets.get(idx) {
            let box_a = ui.pt(115.0, 74.0);
            let bw = 410.0 * ui.s;
            let bh = 54.0 * ui.s;
            draw_rectangle(box_a.x, box_a.y, bw, bh, Color::new(0.03, 0.02, 0.06, 0.82));
            draw_rectangle_lines(
                box_a.x,
                box_a.y,
                bw,
                bh,
                ui.line(),
                Color::new(0.68, 0.36, 0.96, 0.65),
            );
            ui_text_tracked(ui, font, tab.title, 320.0, 89.0, 8.5, 2.8, PURPLE);
            ui_text(ui, font, tab.line1, 320.0, 105.0, 8.8, WHITE, 0.5);
            ui_text(ui, font, tab.line2, 320.0, 118.0, 8.5, ASH, 0.5);
        }
    }

    if show_pause_button {
        let r = pause_rect(ui);
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.65, 0.35, 0.85, 0.18));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, Color::new(0.85, 0.75, 0.95, 0.5));
        let bw = r.w * 0.13;
        let bh = r.h * 0.44;
        let by = r.y + (r.h - bh) * 0.5;
        let c = Color::new(1.0, 1.0, 1.0, 0.8);
        draw_rectangle(r.x + r.w * 0.5 - bw * 1.7, by, bw, bh, c);
        draw_rectangle(r.x + r.w * 0.5 + bw * 0.7, by, bw, bh, c);
    }
}

fn draw_touch_controls(font: Option<&Font>) {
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

    let px = (jb.w * 0.145).round().max(10.0) as u16;
    draw_label(font, "JUMP", jb.center(), px, c);
    draw_label(font, "ATTACK", ab.center(), px, Color::new(0.80, 0.52, 1.0, 0.95));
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
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, Color::new(0.85, 0.75, 0.95, 0.5));
}

fn tile_noise(x: i32, y: i32, salt: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(salt.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

fn draw_tile(x: f32, y: f32, tx: i32, ty: i32, exposed_top: bool) {
    draw_rectangle(x, y, TILE, TILE, Color::new(0.055, 0.048, 0.073, 1.0));
    draw_rectangle(
        x + 1.0,
        y + 4.0,
        TILE - 2.0,
        TILE - 5.0,
        Color::new(0.105, 0.087, 0.135, 1.0),
    );

    let n0 = tile_noise(tx, ty, 1);
    let n1 = tile_noise(tx, ty, 2);
    let n2 = tile_noise(tx, ty, 3);
    draw_ellipse(
        x + 4.0 + n0 * 3.0,
        y + 7.0 + n1 * 3.0,
        5.0 + n2 * 2.0,
        2.2 + n0,
        0.0,
        Color::new(0.17, 0.14, 0.21, 0.72),
    );
    draw_ellipse(
        x + 12.0 - n1 * 2.0,
        y + 12.0 - n2,
        4.0 + n1,
        2.0,
        0.0,
        Color::new(0.035, 0.03, 0.048, 0.8),
    );

    if exposed_top {
        draw_rectangle(x, y, TILE, 2.0, Color::new(0.23, 0.19, 0.29, 1.0));
        draw_ellipse(x + 4.0, y + 1.0, 5.5, 2.0, 0.0, Color::new(0.39, 0.32, 0.46, 1.0));
        draw_ellipse(x + 12.0, y + 1.5, 5.0, 2.2, 0.0, Color::new(0.30, 0.25, 0.37, 1.0));
        draw_line(
            x + 1.0,
            y,
            x + 6.0 + n0 * 3.0,
            y - 0.6,
            0.8,
            Color::new(0.72, 0.62, 0.77, 0.7),
        );
        draw_line(
            x + 8.0,
            y + 1.0,
            x + 14.0,
            y + 0.2,
            0.65,
            Color::new(0.58, 0.48, 0.66, 0.55),
        );

        if n1 > 0.38 {
            draw_circle(
                x + 3.0 + n2 * 8.0,
                y + 3.0,
                0.8,
                Color::new(0.82, 0.65, 0.91, 0.72),
            );
        }
        if n2 > 0.68 {
            draw_circle(x + 11.0, y + 4.0, 0.65, Color::new(0.67, 0.55, 0.76, 0.65));
        }
    }

    let cx = x + 3.0 + n1 * 7.0;
    draw_line(
        cx,
        y + 6.0,
        cx + 2.0,
        y + 9.0,
        0.65,
        Color::new(0.018, 0.014, 0.027, 0.95),
    );
    draw_line(
        cx + 2.0,
        y + 9.0,
        cx + 1.0,
        y + 12.0,
        0.65,
        Color::new(0.018, 0.014, 0.027, 0.95),
    );
    draw_line(
        x + 9.0,
        y + 6.0,
        x + 13.0,
        y + 5.0,
        0.55,
        Color::new(0.55, 0.46, 0.64, 0.28),
    );
}

fn draw_pillar_tile(x: f32, y: f32, tx: i32, ty: i32) {
    let n = tile_noise(tx, ty, 7);
    draw_rectangle(x, y, TILE, TILE, Color::new(0.045, 0.038, 0.062, 0.62));
    draw_rectangle(x + 2.0, y, TILE - 4.0, TILE, Color::new(0.075, 0.064, 0.10, 0.55));
    draw_line(x + 2.0, y, x + 2.0, y + TILE, 0.7, Color::new(0.28, 0.24, 0.36, 0.28));
    if ty % 3 == 0 {
        draw_line(
            x + 1.0,
            y + 2.0 + n * 2.0,
            x + TILE - 1.0,
            y + 2.0 + n * 2.0,
            0.7,
            Color::new(0.02, 0.015, 0.03, 0.65),
        );
    }
}

fn draw_thorn_tile(x: f32, y: f32, tx: i32, ty: i32) {
    let n0 = tile_noise(tx, ty, 4);
    let n1 = tile_noise(tx, ty, 5);
    let base_y = y + TILE;
    let body = Color::new(0.11, 0.07, 0.16, 1.0);
    let rim = Color::new(0.66, 0.34, 0.95, 0.85);

    let peaks = [
        (x + 3.0 + n0 * 1.5, y + 4.5 + n1 * 2.0),
        (x + 8.0 + (n1 - 0.5) * 2.0, y + 2.0 + n0 * 2.0),
        (x + 13.0 - n0 * 1.5, y + 5.0 + n1 * 2.0),
    ];
    for (i, (px, py)) in peaks.iter().enumerate() {
        let bx = x + i as f32 * 5.0;
        draw_triangle(vec2(bx, base_y), vec2(*px, *py), vec2(bx + 6.0, base_y), body);
        draw_line(bx + 0.5, base_y - 1.0, *px, *py, 1.0, rim);
    }
    draw_rectangle(x, base_y - 2.0, TILE, 2.0, Color::new(0.06, 0.04, 0.09, 1.0));
}

fn draw_crumble(c: &CrumblePlatform, cam: Vec2, time: f32) {
    if c.broken {
        // Faint reforming outline so the player can tell it will return.
        let alpha = (1.0 - c.respawn_timer / 3.0).clamp(0.0, 1.0) * 0.35;
        draw_rectangle_lines(
            c.rect.x - cam.x,
            c.rect.y - cam.y,
            c.rect.w,
            c.rect.h,
            1.0,
            Color::new(0.65, 0.45, 0.85, alpha),
        );
        return;
    }

    let jitter = if c.triggered {
        (time * 55.0).sin() * 1.6
    } else {
        0.0
    };
    let x = c.rect.x - cam.x + jitter;
    let y = c.rect.y - cam.y;
    draw_rectangle(x, y, c.rect.w, c.rect.h, Color::new(0.14, 0.11, 0.19, 1.0));
    draw_rectangle(x, y, c.rect.w, 3.0, Color::new(0.45, 0.36, 0.56, 1.0));
    draw_rectangle_lines(x, y, c.rect.w, c.rect.h, 1.0, Color::new(0.62, 0.48, 0.78, 0.55));
    // Deep fracture lines signaling instability.
    let cols = (c.rect.w / TILE).round() as i32;
    for i in 0..cols {
        let fx = x + i as f32 * TILE + 6.0;
        draw_line(fx, y + 2.0, fx + 3.0, y + 9.0, 1.0, DARK);
        draw_line(fx + 3.0, y + 9.0, fx - 1.0, y + 14.0, 1.0, DARK);
    }
}

fn draw_breakable_wall(w: &BreakableWall, cam: Vec2) {
    if w.broken {
        return;
    }
    let x = w.rect.x - cam.x;
    let y = w.rect.y - cam.y;
    let body = if w.hit_flash > 0.0 {
        Color::new(0.55, 0.32, 0.78, 1.0)
    } else {
        Color::new(0.13, 0.10, 0.17, 1.0)
    };
    draw_rectangle(x, y, w.rect.w, w.rect.h, body);
    draw_rectangle_lines(x, y, w.rect.w, w.rect.h, 1.0, Color::new(0.40, 0.34, 0.48, 0.55));
    // Glowing hairline cracks hinting the wall can be shattered.
    draw_line(x + 3.0, y + 6.0, x + 12.0, y + 18.0, 1.2, DARK);
    draw_line(x + 12.0, y + 18.0, x + 5.0, y + 32.0, 1.2, DARK);
    draw_line(x + 5.0, y + 32.0, x + 11.0, y + 44.0, 1.2, DARK);
    draw_line(
        x + 4.0,
        y + 7.0,
        x + 11.0,
        y + 18.0,
        0.7,
        Color::new(0.70, 0.40, 0.96, 0.55),
    );
}

fn draw_tablet(tab: &LoreTablet, cam: Vec2, time: f32, active: bool) {
    let x = tab.pos.x - cam.x;
    let y = tab.pos.y - cam.y;
    draw_rectangle(x - 8.0, y - 3.0, 16.0, 3.0, Color::new(0.18, 0.16, 0.24, 1.0));
    draw_rectangle(x - 6.0, y - 24.0, 12.0, 21.0, Color::new(0.22, 0.20, 0.28, 1.0));
    draw_rectangle_lines(
        x - 6.0,
        y - 24.0,
        12.0,
        21.0,
        1.0,
        Color::new(0.56, 0.50, 0.68, if active { 0.9 } else { 0.45 }),
    );
    let glow = if active {
        0.85 + 0.15 * (time * 5.0).sin()
    } else {
        0.45
    };
    let rune_col = Color::new(0.72, 0.40, 0.98, glow);
    draw_line(x - 3.0, y - 19.0, x + 3.0, y - 19.0, 1.0, rune_col);
    draw_line(x - 3.0, y - 14.0, x + 2.0, y - 14.0, 1.0, rune_col);
    draw_line(x - 2.0, y - 9.0, x + 3.0, y - 9.0, 1.0, rune_col);
    if active {
        draw_circle(x, y - 15.0, 16.0, Color::new(0.64, 0.26, 0.96, 0.12));
    }
}

fn draw_iron_bell(bell: &IronBell, cam: Vec2, time: f32) {
    let cx = bell.rect.x + bell.rect.w * 0.5 - cam.x;
    let cy = bell.rect.y + bell.rect.h * 0.5 - cam.y;
    let top_y = bell.anchor_y - cam.y;
    let sway = if bell.sway_timer > 0.0 {
        (time * 18.0).sin() * 4.5 * (bell.sway_timer / 1.4).clamp(0.0, 1.0)
    } else {
        (time * 1.4).sin() * 0.7
    };

    // Chain from cavern ceiling.
    draw_line(cx, top_y, cx + sway * 0.4, cy - 12.0, 1.5, Color::new(0.32, 0.28, 0.40, 0.9));

    let bx = cx + sway;
    if bell.rung {
        draw_circle(bx, cy, 24.0, Color::new(0.68, 0.34, 0.98, 0.16));
    } else {
        let pulse = 0.65 + 0.35 * (time * 3.5).sin();
        draw_circle(bx, cy, 16.0 * pulse, Color::new(0.65, 0.30, 0.95, 0.10));
    }

    let metal = if bell.rung {
        Color::new(0.42, 0.34, 0.56, 1.0)
    } else {
        Color::new(0.24, 0.21, 0.30, 1.0)
    };
    draw_circle(bx, cy - 5.0, 7.5, metal);
    draw_triangle(
        vec2(bx - 7.5, cy - 5.0),
        vec2(bx - 12.0, cy + 10.0),
        vec2(bx + 12.0, cy + 10.0),
        metal,
    );
    draw_triangle(
        vec2(bx + 7.5, cy - 5.0),
        vec2(bx - 7.5, cy - 5.0),
        vec2(bx + 12.0, cy + 10.0),
        metal,
    );
    draw_line(bx - 12.0, cy + 10.0, bx + 12.0, cy + 10.0, 1.6, ASH);
    // Clapper.
    draw_circle(bx + sway * 0.4, cy + 12.0, 2.5, if bell.rung { PURPLE } else { ASH });
}

fn draw_brazier(pos: Vec2, cam: Vec2, time: f32) {
    let x = pos.x - cam.x;
    let y = pos.y - cam.y;
    let pulse = 0.82 + 0.18 * (time * 5.2 + pos.x * 0.1).sin();

    draw_circle(x, y - 16.0, 22.0 * pulse, Color::new(0.58, 0.22, 0.92, 0.08));
    draw_circle(x, y - 16.0, 10.0 * pulse, Color::new(0.75, 0.40, 1.0, 0.18));

    draw_rectangle(x - 1.5, y - 13.0, 3.0, 13.0, Color::new(0.16, 0.14, 0.20, 1.0));
    draw_rectangle(x - 5.0, y - 2.0, 10.0, 2.0, Color::new(0.22, 0.19, 0.27, 1.0));
    draw_ellipse(x, y - 13.0, 5.5, 2.2, 0.0, Color::new(0.24, 0.21, 0.30, 1.0));

    let sway = (time * 7.0 + pos.x).sin() * 1.2;
    draw_triangle(
        vec2(x - 3.5, y - 14.0),
        vec2(x + sway, y - 22.0 - pulse * 2.0),
        vec2(x + 3.5, y - 14.0),
        PURPLE,
    );
    draw_triangle(
        vec2(x - 1.8, y - 14.0),
        vec2(x + sway * 0.5, y - 19.0),
        vec2(x + 1.8, y - 14.0),
        Color::new(0.95, 0.86, 1.0, 0.92),
    );
}

fn draw_checkpoint(cp: &Checkpoint, cam: Vec2, time: f32) {
    let x = cp.pos.x - cam.x;
    let y = cp.pos.y - cam.y;

    draw_rectangle(x - 6.0, y - 4.0, 12.0, 4.0, Color::new(0.18, 0.16, 0.23, 1.0));
    draw_rectangle(x - 4.0, y - 28.0, 8.0, 24.0, Color::new(0.24, 0.21, 0.30, 1.0));
    draw_triangle(
        vec2(x - 4.0, y - 28.0),
        vec2(x, y - 35.0),
        vec2(x + 4.0, y - 28.0),
        Color::new(0.30, 0.26, 0.38, 1.0),
    );
    draw_rectangle_lines(x - 4.0, y - 28.0, 8.0, 24.0, 1.0, Color::new(0.50, 0.45, 0.60, 0.55));

    if cp.lit {
        let pulse = 0.85 + 0.15 * (time * 4.0).sin();
        draw_circle(x, y - 20.0, 20.0 * pulse, Color::new(0.62, 0.25, 0.96, 0.14));
        draw_poly(x, y - 20.0, 4, 4.2, 0.0, PURPLE);
        draw_poly(x, y - 20.0, 4, 2.0, 0.0, WHITE);
    } else {
        draw_poly(x, y - 20.0, 4, 3.5, 0.0, Color::new(0.12, 0.10, 0.16, 1.0));
    }
}

fn draw_shard(shard: &SoulShard, cam: Vec2, time: f32) {
    if shard.collected {
        return;
    }
    let bob = (time * 2.8 + shard.phase).sin() * 3.0;
    let x = shard.pos.x - cam.x;
    let y = shard.pos.y - cam.y + bob;
    let pulse = 0.8 + 0.2 * (time * 4.5 + shard.phase).sin();

    draw_circle(x, y, 12.0 * pulse, Color::new(0.62, 0.25, 0.95, 0.16));
    draw_poly(x, y, 4, 6.2, 0.0, PURPLE);
    draw_poly(x, y, 4, 3.2, 0.0, Color::new(0.95, 0.88, 1.0, 0.96));
}

fn draw_exit_gate(gate: Rect, unlocked: bool, cam: Vec2, time: f32) {
    let x = gate.x - cam.x;
    let y = gate.y - cam.y;
    let cx = x + gate.w * 0.5;
    let pulse = 0.78 + 0.22 * (time * 2.6).sin();

    let stone = Color::new(0.20, 0.17, 0.26, 1.0);
    let edge = Color::new(0.62, 0.55, 0.74, 0.60);
    draw_rectangle(x - 4.0, y - 6.0, gate.w + 8.0, 8.0, stone);
    draw_rectangle(x - 3.0, y, 7.0, gate.h, stone);
    draw_rectangle(x + gate.w - 4.0, y, 7.0, gate.h, stone);
    draw_rectangle_lines(x - 4.0, y - 6.0, gate.w + 8.0, 8.0, 1.0, edge);

    if unlocked {
        draw_rectangle(
            x + 4.0,
            y + 2.0,
            gate.w - 8.0,
            gate.h - 2.0,
            Color::new(0.14, 0.06, 0.24, 0.88),
        );
        draw_ellipse(
            cx,
            y + gate.h * 0.5,
            10.0 * pulse,
            18.0 * pulse,
            0.0,
            Color::new(0.68, 0.34, 0.98, 0.28 * pulse),
        );
        draw_ellipse(
            cx,
            y + gate.h * 0.5,
            4.5 * pulse,
            11.0 * pulse,
            0.0,
            Color::new(0.92, 0.82, 1.0, 0.65 * pulse),
        );
        draw_poly(cx, y - 2.0, 4, 4.0, 0.0, PURPLE);
    } else {
        // Sealed iron bars + violet lock sigil until the Iron Bell is rung.
        draw_rectangle(
            x + 4.0,
            y + 2.0,
            gate.w - 8.0,
            gate.h - 2.0,
            Color::new(0.05, 0.04, 0.08, 0.92),
        );
        for i in 1..=3 {
            let bx = x + 4.0 + i as f32 * ((gate.w - 8.0) / 4.0);
            draw_line(bx, y + 2.0, bx, y + gate.h, 1.6, Color::new(0.32, 0.28, 0.40, 0.95));
        }
        draw_line(
            x + 4.0,
            y + gate.h * 0.45,
            x + gate.w - 4.0,
            y + gate.h * 0.55,
            1.4,
            PURPLE,
        );
        draw_line(
            x + 4.0,
            y + gate.h * 0.55,
            x + gate.w - 4.0,
            y + gate.h * 0.45,
            1.4,
            PURPLE,
        );
        draw_poly(cx, y - 2.0, 4, 3.5, 0.0, Color::new(0.28, 0.24, 0.35, 1.0));
    }
}

fn draw_cave_background(cam: Vec2, time: f32, background: &Texture2D, view: &View) {
    clear_background(Color::from_rgba(10, 8, 17, 255));

    let aspect = background.width() / background.height().max(1.0);
    let mut bh = (view.w + 180.0) / aspect;
    if bh < view.h + 100.0 {
        bh = view.h + 100.0;
    }
    let bw = bh * aspect;

    let max_px = ((bw - view.w) * 0.45).max(0.0);
    let max_py = ((bh - view.h) * 0.45).max(0.0);
    let px = (cam.x * 0.025).clamp(-max_px, max_px);
    let py = (cam.y * 0.015).clamp(-max_py, max_py);
    draw_texture_ex(
        background,
        (view.w - bw) * 0.5 - px,
        (view.h - bh) * 0.5 - py,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(bw, bh)),
            ..Default::default()
        },
    );

    draw_motes(time, view.w, view.h, 1.0);
}

fn hero_frame(p: &Player) -> (usize, usize) {
    if p.attack_cooldown > 0.0 {
        let t = 1.0 - p.attack_cooldown / ATTACK_TIME;
        return (ROW_ATTACK, ((t * 8.0) as usize).min(7));
    }

    if !p.on_ground {
        let vy = p.vel.y;
        let c = if vy < -300.0 {
            0
        } else if vy < -150.0 {
            1
        } else if vy < -40.0 {
            2
        } else if vy < 40.0 {
            3
        } else if vy < 130.0 {
            4
        } else if vy < 260.0 {
            5
        } else if vy < 380.0 {
            6
        } else {
            7
        };
        return (ROW_AIR, c);
    }

    if p.land_timer > 0.0 {
        return (ROW_LAND, if p.land_timer > 0.08 { 2 } else { 1 });
    }

    if p.vel.x.abs() > 12.0 {
        return (ROW_RUN, (p.run_phase as usize) % 8);
    }

    (ROW_IDLE, ((p.anim_time * 8.0) as usize) % 8)
}

fn draw_player(p: &Player, cam: Vec2, sheet: Option<&Texture2D>, single: Option<&Texture2D>) {
    let x = p.pos.x.round() - cam.x;
    let y = p.pos.y.round() - cam.y;
    let flicker = p.invuln > 0.0 && ((p.invuln * 18.0) as i32 % 2 == 0);
    let alpha = if flicker { 0.4 } else { 1.0 };
    let tint = Color::new(1.0, 1.0, 1.0, alpha);

    let feet_x = x + p.size.x * 0.5;
    let feet_y = y + p.size.y + 1.0;

    if p.on_ground {
        draw_ellipse(
            feet_x,
            feet_y - 0.5,
            9.0,
            2.2,
            0.0,
            Color::new(0.0, 0.0, 0.0, 0.38 * alpha),
        );
    }

    if let Some(tex) = sheet {
        let (row, col) = hero_frame(p);
        draw_texture_ex(
            tex,
            feet_x - HERO_ANCHOR_X * HERO_SCALE,
            feet_y - HERO_ANCHOR_Y * HERO_SCALE,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(HERO_CELL_W * HERO_SCALE, HERO_CELL_H * HERO_SCALE)),
                source: Some(Rect::new(
                    col as f32 * HERO_CELL_W,
                    row as f32 * HERO_CELL_H,
                    HERO_CELL_W,
                    HERO_CELL_H,
                )),
                flip_x: p.facing < 0.0,
                ..Default::default()
            },
        );
    } else if let Some(tex) = single {
        draw_texture_ex(
            tex,
            x - 13.0,
            y - 10.0,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(38.0, 38.0)),
                flip_x: p.facing < 0.0,
                ..Default::default()
            },
        );
    } else {
        draw_ellipse(
            feet_x,
            feet_y - 8.0,
            6.0,
            9.0,
            0.0,
            Color::new(0.30, 0.27, 0.36, alpha),
        );
        draw_circle(
            feet_x,
            feet_y - 19.0,
            7.0,
            Color::new(0.88, 0.86, 0.92, alpha),
        );
    }
}

fn draw_world(level: &Level, cam: Vec2, background: &Texture2D, time: f32, view: &View) {
    draw_cave_background(cam, time, background, view);

    let map = &level.map;
    let tx0 = (cam.x / TILE).floor().max(0.0) as usize;
    let tx1 = (((cam.x + view.w) / TILE).ceil() as usize + 1).min(map.w);
    let ty0 = (cam.y / TILE).floor().max(0.0) as usize;
    let ty1 = (((cam.y + view.h) / TILE).ceil() as usize + 1).min(map.h);

    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            if map.tiles[ty * map.w + tx] == TILE_PILLAR {
                draw_pillar_tile(
                    tx as f32 * TILE - cam.x,
                    ty as f32 * TILE - cam.y,
                    tx as i32,
                    ty as i32,
                );
            }
        }
    }

    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            let t = map.tiles[ty * map.w + tx];
            if t == TILE_SOLID {
                let exposed_top = !map.solid(tx as i32, ty as i32 - 1);
                draw_tile(
                    tx as f32 * TILE - cam.x,
                    ty as f32 * TILE - cam.y,
                    tx as i32,
                    ty as i32,
                    exposed_top,
                );
            } else if t == TILE_THORNS {
                draw_thorn_tile(
                    tx as f32 * TILE - cam.x,
                    ty as f32 * TILE - cam.y,
                    tx as i32,
                    ty as i32,
                );
            }
        }
    }

    let left = cam.x - 64.0;
    let right = cam.x + view.w + 64.0;

    for c in &level.crumbles {
        if c.rect.x + c.rect.w >= left && c.rect.x <= right {
            draw_crumble(c, cam, time);
        }
    }

    for w in &level.walls {
        if w.rect.x + w.rect.w >= left && w.rect.x <= right {
            draw_breakable_wall(w, cam);
        }
    }

    for &b in &level.braziers {
        if b.x >= left && b.x <= right {
            draw_brazier(b, cam, time);
        }
    }

    for (i, tab) in level.tablets.iter().enumerate() {
        if tab.pos.x >= left && tab.pos.x <= right {
            draw_tablet(tab, cam, time, level.active_lore == Some(i));
        }
    }

    for cp in &level.checkpoints {
        if cp.pos.x >= left && cp.pos.x <= right {
            draw_checkpoint(cp, cam, time);
        }
    }

    if level.bell.rect.x + level.bell.rect.w >= left && level.bell.rect.x <= right {
        draw_iron_bell(&level.bell, cam, time);
    }

    if level.exit_gate.x + level.exit_gate.w >= left && level.exit_gate.x <= right {
        draw_exit_gate(level.exit_gate, level.gate_unlocked, cam, time);
    }

    for shard in &level.shards {
        if !shard.collected && shard.pos.x >= left && shard.pos.x <= right {
            draw_shard(shard, cam, time);
        }
    }

    for enemy in &level.enemies {
        if enemy.alive && enemy.pos.x + enemy.size.x >= left && enemy.pos.x <= right {
            draw_enemy(enemy, cam, time);
        }
    }

    // Soul Crescent Waves.
    for wv in &level.waves {
        let wx = wv.pos.x - cam.x;
        let wy = wv.pos.y - cam.y;
        let dir = if wv.vel_x >= 0.0 { 1.0 } else { -1.0 };
        draw_slash_ribbon(
            vec2(wx, wy),
            16.0,
            -1.15,
            2.3,
            5.0,
            Color::new(0.72, 0.34, 1.0, 0.85),
            dir,
        );
        draw_slash_ribbon(
            vec2(wx, wy),
            14.0,
            -1.05,
            2.1,
            2.2,
            Color::new(0.96, 0.90, 1.0, 0.96),
            dir,
        );
    }

    // Enemy Violet Orbs.
    for orb in &level.orbs {
        let ox = orb.pos.x - cam.x;
        let oy = orb.pos.y - cam.y;
        draw_circle(ox, oy, 7.5, Color::new(0.65, 0.25, 0.96, 0.30));
        draw_circle(ox, oy, 4.2, PURPLE);
        draw_circle(ox, oy, 2.0, WHITE);
    }

    // Ink & violet particles.
    for p in &level.particles {
        let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
        let c = Color::new(p.color.r, p.color.g, p.color.b, p.color.a * alpha);
        draw_circle(p.pos.x - cam.x, p.pos.y - cam.y, p.size * alpha, c);
    }
}

async fn load_ui_font() -> Option<Font> {
    for name in ["cinzel.ttf", "font.ttf"] {
        match load_ttf_font(name).await {
            Ok(f) => return Some(f),
            Err(e) => eprintln!("Hollow: font {} not usable: {:?}", name, e),
        }
    }
    None
}

fn draw_enemy(enemy: &Enemy, cam: Vec2, time: f32) {
    if !enemy.alive {
        return;
    }

    let x = enemy.pos.x - cam.x;
    let y = enemy.pos.y - cam.y;
    let cx = x + enemy.size.x * 0.5;
    let base_body = match enemy.kind {
        EnemyKind::Sentinel => Color::new(0.22, 0.21, 0.26, 1.0),
        EnemyKind::Stalker => Color::new(0.16, 0.13, 0.22, 1.0),
        EnemyKind::Warden => Color::new(0.25, 0.22, 0.30, 1.0),
        EnemyKind::Wisp => Color::new(0.18, 0.12, 0.28, 0.92),
    };
    let body = if enemy.hurt_timer > 0.0 { PURPLE } else { base_body };

    if enemy.kind != EnemyKind::Wisp {
        draw_ellipse(
            cx,
            y + enemy.size.y - 1.0,
            enemy.size.x * 0.62,
            3.0,
            0.0,
            Color::new(0.0, 0.0, 0.0, 0.55),
        );
    }

    match enemy.kind {
        EnemyKind::Sentinel => {
            draw_rectangle(x + 3.0, y + 9.0, 12.0, 13.0, body);
            draw_triangle(
                vec2(x + 3.0, y + 13.0),
                vec2(x - 2.0, y + 23.0),
                vec2(x + 8.0, y + 20.0),
                body,
            );
            draw_triangle(
                vec2(x + 14.0, y + 13.0),
                vec2(x + 20.0, y + 23.0),
                vec2(x + 9.0, y + 20.0),
                body,
            );
            draw_circle(cx, y + 6.0, 7.0, ASH);
            draw_circle(cx, y + 6.0, 5.0, Color::new(0.12, 0.10, 0.15, 1.0));
            draw_circle(cx - 3.0, y + 6.0, 1.5, PURPLE);
            draw_circle(cx + 3.0, y + 6.0, 1.5, PURPLE);
        }
        EnemyKind::Stalker => {
            let crouch = if enemy.attack_windup > 0.0 { 3.0 } else { 0.0 };
            draw_ellipse(cx, y + 13.0 + crouch, 7.5, 5.5 - crouch * 0.3, 0.0, body);
            draw_triangle(
                vec2(cx - 6.0, y + 15.0 + crouch * 0.5),
                vec2(cx - 9.0, y + 20.0),
                vec2(cx - 1.0, y + 18.0),
                body,
            );
            draw_triangle(
                vec2(cx + 6.0, y + 15.0 + crouch * 0.5),
                vec2(cx + 9.0, y + 20.0),
                vec2(cx + 1.0, y + 18.0),
                body,
            );
            draw_ellipse(cx + enemy.facing * 2.0, y + 7.0 + crouch, 6.0, 5.0, 0.0, ASH);
            draw_circle(cx + enemy.facing * 4.0, y + 7.0 + crouch, 1.6, PURPLE);
        }
        EnemyKind::Warden => {
            draw_rectangle(x + 3.0, y + 11.0, 16.0, 17.0, body);
            draw_triangle(
                vec2(x + 3.0, y + 15.0),
                vec2(x - 3.0, y + 29.0),
                vec2(x + 10.0, y + 26.0),
                body,
            );
            draw_triangle(
                vec2(x + 19.0, y + 15.0),
                vec2(x + 25.0, y + 29.0),
                vec2(x + 12.0, y + 26.0),
                body,
            );
            draw_triangle(
                vec2(cx - 6.0, y + 4.0),
                vec2(cx - 9.0, y - 5.0),
                vec2(cx - 2.0, y + 2.0),
                ASH,
            );
            draw_triangle(
                vec2(cx + 6.0, y + 4.0),
                vec2(cx + 9.0, y - 5.0),
                vec2(cx + 2.0, y + 2.0),
                ASH,
            );
            draw_circle(cx, y + 7.5, 8.2, ASH);
            draw_circle(cx, y + 7.5, 6.0, Color::new(0.10, 0.08, 0.14, 1.0));
            draw_circle(cx - 3.2, y + 7.5, 1.7, PURPLE);
            draw_circle(cx + 3.2, y + 7.5, 1.7, PURPLE);

            // Visible front shield bar when guarding.
            if enemy.is_guarding() {
                let sx = cx + enemy.facing * 12.0;
                let sc = if enemy.guard_flash > 0.0 {
                    WHITE
                } else {
                    Color::new(0.72, 0.68, 0.82, 0.85)
                };
                draw_line(sx, y + 6.0, sx, y + 25.0, 2.5, sc);
            }
        }
        EnemyKind::Wisp => {
            let glow = 0.75 + 0.25 * (time * 6.0).sin();
            draw_circle(cx, y + 9.0, 13.0 * glow, Color::new(0.62, 0.25, 0.96, 0.16));
            draw_triangle(
                vec2(cx - 7.0, y + 9.0),
                vec2(cx, y + 21.0),
                vec2(cx + 7.0, y + 9.0),
                body,
            );
            draw_circle(cx, y + 7.0, 6.8, ASH);
            draw_circle(cx, y + 7.0, 4.6, Color::new(0.10, 0.08, 0.16, 1.0));
            draw_circle(cx + enemy.facing * 2.0, y + 7.0, 1.8, PURPLE);
            if enemy.attack_windup > 0.0 {
                draw_circle(cx, y + 7.0, 9.0, Color::new(0.85, 0.55, 1.0, 0.40));
            }
        }
    }

    // Melee weapon telegraph & thrust for ground enemies.
    if enemy.kind != EnemyKind::Wisp {
        let wind = enemy.attack_windup > 0.0;
        let thrust = enemy.is_thrusting();
        let reach = enemy.weapon_reach();
        let hand = vec2(cx, y + enemy.size.y * 0.62);
        let len = if thrust {
            reach + 8.0
        } else if wind {
            reach + 1.0
        } else {
            reach - 6.0
        };
        let tip = vec2(
            hand.x + enemy.facing * len,
            hand.y + if wind { -10.0 } else { 2.0 },
        );
        draw_line(hand.x, hand.y, tip.x, tip.y, 3.0, Color::new(0.24, 0.20, 0.19, 1.0));
        draw_line(tip.x - enemy.facing * 5.0, tip.y - 3.0, tip.x, tip.y, 2.0, ASH);
        draw_line(tip.x, tip.y, tip.x - enemy.facing * 5.0, tip.y + 3.0, 2.0, ASH);
        if wind {
            draw_circle(hand.x + enemy.facing * 18.0, hand.y - 7.0, 3.0, PURPLE);
        }
    }

    // Enemy health pips.
    let total_w = enemy.max_health as f32 * 6.0 - 2.0;
    let px0 = cx - total_w * 0.5;
    for i in 0..enemy.max_health {
        let c = if i < enemy.health {
            PURPLE
        } else {
            Color::new(0.22, 0.20, 0.25, 1.0)
        };
        draw_rectangle(px0 + i as f32 * 6.0, y - 9.0, 4.0, 2.0, c);
    }
}

fn draw_slash_ribbon(
    center: Vec2,
    radius: f32,
    start: f32,
    sweep: f32,
    thickness: f32,
    color: Color,
    facing: f32,
) {
    let segments = 16;
    for i in 0..segments {
        let a0 = start + sweep * i as f32 / segments as f32;
        let a1 = start + sweep * (i + 1) as f32 / segments as f32;
        let p0 = vec2(a0.cos() * radius * facing, a0.sin() * radius);
        let p1 = vec2(a1.cos() * radius * facing, a1.sin() * radius);
        let q0 = vec2(
            a0.cos() * (radius - thickness) * facing,
            a0.sin() * (radius - thickness),
        );
        let q1 = vec2(
            a1.cos() * (radius - thickness) * facing,
            a1.sin() * (radius - thickness),
        );
        let v0 = center + p0;
        let v1 = center + p1;
        let u0 = center + q0;
        let u1 = center + q1;
        draw_triangle(v0, v1, u0, color);
        draw_triangle(v1, u1, u0, color);
    }
}

fn draw_sword_effect(player: &Player, cam: Vec2, am: f32) {
    if player.attack_active <= 0.0 {
        return;
    }

    let x = player.pos.x - cam.x;
    let y = player.pos.y - cam.y;
    let facing = player.facing;
    let center = vec2(x + 7.0 + facing * 8.0, y + 12.0);

    let progress = (1.0 - player.attack_active / 0.18).clamp(0.0, 1.0);
    let sweep = (progress * 3.15).clamp(0.12, 3.15);
    let start_angle = -2.05;
    let fade = (1.0 - progress * 0.72).clamp(0.0, 1.0);

    draw_slash_ribbon(
        center,
        35.0,
        start_angle,
        sweep,
        9.0,
        Color::new(0.62, 0.20, 0.95, 0.20 * fade * am),
        facing,
    );
    draw_slash_ribbon(
        center,
        32.0,
        start_angle,
        sweep,
        4.5,
        Color::new(0.72, 0.34, 1.0, 0.78 * fade * am),
        facing,
    );
    draw_slash_ribbon(
        center,
        29.0,
        start_angle,
        sweep,
        1.8,
        Color::new(0.94, 0.86, 1.0, 0.95 * fade * am),
        facing,
    );

    let tip_angle = start_angle + sweep;
    let tip = center + vec2(tip_angle.cos() * 33.0 * facing, tip_angle.sin() * 33.0);
    draw_circle(tip.x, tip.y, 2.0 * fade, Color::new(1.0, 1.0, 1.0, am));
    if progress > 0.35 && progress < 0.78 {
        draw_circle(tip.x, tip.y, 6.0, Color::new(0.75, 0.35, 1.0, 0.18 * am));
    }
}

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

fn ogg_pages_ok(b: &[u8]) -> Result<(), String> {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut r = i << 24;
        for _ in 0..8 {
            r = if r & 0x8000_0000 != 0 {
                (r << 1) ^ 0x04C1_1DB7
            } else {
                r << 1
            };
        }
        table[i as usize] = r;
    }

    let mut pos = 0usize;
    while pos < b.len() {
        if b.len() - pos < 27 || &b[pos..pos + 4] != b"OggS" {
            return Err(format!("damaged Ogg data at byte {}", pos));
        }
        let segments = b[pos + 26] as usize;
        let header = 27 + segments;
        if b.len() - pos < header {
            return Err("file is cut off".to_string());
        }
        let body: usize = b[pos + 27..pos + header].iter().map(|&x| x as usize).sum();
        let end = pos + header + body;
        if end > b.len() {
            return Err("file is cut off (incomplete upload?)".to_string());
        }

        let stored = u32::from_le_bytes([b[pos + 22], b[pos + 23], b[pos + 24], b[pos + 25]]);
        let mut crc = 0u32;
        for (i, &byte) in b[pos..end].iter().enumerate() {
            let byte = if (22..26).contains(&i) { 0 } else { byte };
            crc = (crc << 8) ^ table[(((crc >> 24) as u8) ^ byte) as usize];
        }
        if crc != stored {
            return Err(format!("damaged Ogg data (bad checksum at byte {})", pos));
        }
        pos = end;
    }
    Ok(())
}

fn audio_bytes_ok(bytes: &[u8]) -> Result<(), String> {
    let is_ogg = bytes.starts_with(b"OggS");
    if is_ogg {
        ogg_pages_ok(bytes)?;
    }

    let mut reader = audrey::Reader::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("not a readable WAV/OGG file ({:?})", e))?;

    let desc = reader.description();
    let channels = desc.channel_count();
    if channels != 1 && channels != 2 {
        return Err(format!("{} channels (only mono or stereo work)", channels));
    }
    let rate = desc.sample_rate();
    if !(8_000..=192_000).contains(&rate) {
        return Err(format!("odd sample rate {} Hz", rate));
    }

    let limit = if is_ogg { 16_384 } else { usize::MAX };
    for (i, sample) in reader.samples::<f32>().enumerate() {
        if sample.is_err() {
            return Err("corrupt audio data".to_string());
        }
        if i >= limit {
            break;
        }
    }
    Ok(())
}

async fn load_game_sound(path: &str) -> Option<macroquad::audio::Sound> {
    let bytes = match macroquad::file::load_file(path).await {
        Ok(b) => b,
        Err(error) => {
            eprintln!("Hollow: audio asset {} could not be read: {:?}", path, error);
            return None;
        }
    };

    if let Err(why) = audio_bytes_ok(&bytes) {
        eprintln!("Hollow: audio asset {} skipped: {}", path, why);
        return None;
    }

    match macroquad::audio::load_sound_from_bytes(&bytes).await {
        Ok(sound) => Some(sound),
        Err(error) => {
            eprintln!("Hollow: audio asset {} failed to load: {:?}", path, error);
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
    macroquad::file::set_pc_assets_folder("assets");

    let hero_sheet = load_texture_safe("hero_sheet.png").await;
    if let Some(t) = &hero_sheet {
        t.set_filter(FilterMode::Linear);
    }
    let hero_single = load_texture_safe("hero_idle.png").await;
    if let Some(t) = &hero_single {
        t.set_filter(FilterMode::Linear);
    }

    let cave_background = load_texture_safe("cave_background(1).jpg")
        .await
        .unwrap_or_else(|| solid_texture(2, 2, Color::from_rgba(16, 12, 24, 255)));
    cave_background.set_filter(FilterMode::Linear);

    let font = load_ui_font().await;

    let music = load_game_sound("music/music_gothic_loop.ogg").await;
    let footstep_sounds = vec![
        load_game_sound("sfx/footstep_stone_01.wav").await,
        load_game_sound("sfx/footstep_stone_02.wav").await,
        load_game_sound("sfx/footstep_stone_03.wav").await,
        load_game_sound("sfx/footstep_stone_04.wav").await,
    ];
    let jump_sound = load_game_sound("sfx/jump.wav").await;
    let dash_sound = load_game_sound("sfx/dash.wav").await;
    let flip_sound = load_game_sound("sfx/flip.wav").await;
    let sword_sound = load_game_sound("sfx/sword_swing.wav").await;
    let sword_hit_sound = load_game_sound("sfx/sword_hit.wav").await;
    let enemy_sound = load_game_sound("sfx/enemy_attack.wav").await;
    let landing_sound = load_game_sound("sfx/landing.wav").await;
    let player_damage_sound = load_game_sound("sfx/player_damage.wav").await;
    let death_sound = load_game_sound("sfx/death.wav").await;
    let mut music_started = false;
    let mut footstep_clock = 0.0f32;
    let mut footstep_index = 0usize;

    let mut level = Level::world_1_1();
    let mut player = Player::at(level.spawn_pos);

    let mut rt: Option<RenderTarget> = None;
    let mut rt_size = (0u32, 0u32);

    let mut state = GameState::Menu;
    let mut acc = 0.0;
    let mut world_time = 0.0f32;
    let mut cam_pos = Vec2::ZERO;
    let mut jump_pressed = false;
    let mut attack_queued = false;
    let mut last_left_tap = -10.0f64;
    let mut last_right_tap = -10.0f64;
    let mut last_up_tap = -10.0f64;

    loop {
        let dt = get_frame_time().min(0.1);
        let ui = Ui::new();
        let view = View::new();
        let menu_time = get_time() as f32;

        if state == GameState::Playing {
            world_time += dt;
            level.banner_timer = (level.banner_timer - dt).max(0.0);
            level.shake = (level.shake - dt * 14.0).max(0.0);
        }

        let press_screen = pointer_pressed();
        let pressed = press_screen.map(|p| ui.to_logical(p));

        if state == GameState::Menu {
            let start_new = is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::Space)
                || pressed.map_or(false, |p| hit(menu_rect(BTN_NEW), p));

            if start_new {
                level = Level::world_1_1();
                player = Player::at(level.spawn_pos);
                world_time = 0.0;
                let start_cam = player.pos + player.size * 0.5 - vec2(view.w * 0.5, view.h * 0.5);
                cam_pos = vec2(
                    start_cam.x.clamp(0.0, (level.map.w as f32 * TILE - view.w).max(0.0)),
                    start_cam.y.clamp(0.0, (level.map.h as f32 * TILE - view.h).max(0.0)),
                );
                state = GameState::Playing;
            } else if let Some(p) = pressed {
                if hit(menu_rect(BTN_CTRL), p) {
                    state = GameState::Controls;
                }
            }
        } else if state == GameState::Controls {
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Backspace) {
                state = GameState::Menu;
            }
            if let Some(p) = pressed {
                if hit(menu_rect(BTN_BACK), p) {
                    state = GameState::Menu;
                }
            }
        } else if state == GameState::Playing {
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) {
                state = GameState::Paused;
            }
            if let Some(sp) = press_screen {
                if pause_rect(&ui).contains(sp) {
                    state = GameState::Paused;
                }
            }
        } else if state == GameState::Paused {
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) {
                state = GameState::Playing;
            }
            if let Some(p) = pressed {
                if hit(menu_rect(BTN_RESUME), p) {
                    state = GameState::Playing;
                } else if hit(menu_rect(BTN_MAIN_MENU), p) {
                    state = GameState::Menu;
                }
            }
        } else if state == GameState::LevelComplete {
            let replay = is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::Space)
                || pressed.map_or(false, |p| hit(menu_rect(BTN_REPLAY), p));
            if replay {
                level = Level::world_1_1();
                player = Player::at(level.spawn_pos);
                world_time = 0.0;
                let start_cam = player.pos + player.size * 0.5 - vec2(view.w * 0.5, view.h * 0.5);
                cam_pos = vec2(
                    start_cam.x.clamp(0.0, (level.map.w as f32 * TILE - view.w).max(0.0)),
                    start_cam.y.clamp(0.0, (level.map.h as f32 * TILE - view.h).max(0.0)),
                );
                state = GameState::Playing;
            } else if is_key_pressed(KeyCode::Escape)
                || pressed.map_or(false, |p| hit(menu_rect(BTN_COMPLETE_MENU), p))
            {
                state = GameState::Menu;
            }
        }

        if state == GameState::Playing {
            if !music_started {
                if let Some(sound) = &music {
                    macroquad::audio::play_sound(
                        sound,
                        macroquad::audio::PlaySoundParams {
                            looped: true,
                            volume: 0.78,
                        },
                    );
                }
                music_started = true;
            }

            let (lb, rb, jb, ab) = button_rects();
            let pts = pointers();

            let left_t = pts.iter().any(|p| lb.contains(p.pos));
            let right_t = pts.iter().any(|p| rb.contains(p.pos));
            let jump_t = pts.iter().any(|p| jb.contains(p.pos));
            let jump_t_start = pts.iter().any(|p| p.started && jb.contains(p.pos));
            let now = get_time();
            let left_tap = pts.iter().any(|p| p.started && lb.contains(p.pos));
            let right_tap = pts.iter().any(|p| p.started && rb.contains(p.pos));
            let up_tap = jump_t_start
                || is_key_pressed(KeyCode::Up)
                || is_key_pressed(KeyCode::Space)
                || is_key_pressed(KeyCode::Z);
            let mut dash_request = 0.0f32;
            let mut flip_request = false;
            if left_tap || is_key_pressed(KeyCode::A) || is_key_pressed(KeyCode::Left) {
                if now - last_left_tap < 0.27 {
                    dash_request = -1.0;
                }
                last_left_tap = now;
            }
            if right_tap || is_key_pressed(KeyCode::D) || is_key_pressed(KeyCode::Right) {
                if now - last_right_tap < 0.27 {
                    dash_request = 1.0;
                }
                last_right_tap = now;
            }
            if up_tap {
                if now - last_up_tap < 0.27 {
                    flip_request = true;
                }
                last_up_tap = now;
            }
            let attack_t_start = pts.iter().any(|p| p.started && ab.contains(p.pos));
            if is_key_pressed(KeyCode::X) || is_key_pressed(KeyCode::K) || attack_t_start {
                attack_queued = true;
            }

            if is_key_pressed(KeyCode::Space)
                || is_key_pressed(KeyCode::Z)
                || is_key_pressed(KeyCode::Up)
                || jump_t_start
            {
                jump_pressed = true;
            }

            let jump_held = is_key_down(KeyCode::Space)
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

            if dash_request != 0.0 && player.dash_cooldown <= 0.0 {
                if let Some(sound) = &dash_sound {
                    macroquad::audio::play_sound(
                        sound,
                        macroquad::audio::PlaySoundParams {
                            looped: false,
                            volume: 0.62,
                        },
                    );
                }
                player.facing = dash_request;
                player.vel.x = dash_request * 560.0;
                player.vel.y = 0.0;
                player.dash_timer = 0.20;
                player.dash_cooldown = 0.65;
                player.invuln = player.invuln.max(0.20);
                spawn_burst(
                    &mut level.particles,
                    player.pos + player.size * 0.5,
                    6,
                    75.0,
                    PURPLE,
                    world_time,
                );
            }
            if flip_request && player.dash_cooldown <= 0.0 {
                if let Some(sound) = &flip_sound {
                    macroquad::audio::play_sound(
                        sound,
                        macroquad::audio::PlaySoundParams {
                            looped: false,
                            volume: 0.70,
                        },
                    );
                }
                player.vel.x = player.facing * 175.0;
                player.vel.y = -390.0;
                player.flip_timer = 0.32;
                player.dash_timer = 0.32;
                player.dash_cooldown = 0.85;
                player.invuln = player.invuln.max(0.32);
                player.on_ground = false;
                jump_pressed = false;
            }

            acc += dt;
            while acc >= DT {
                // Brief tactile hit-stop on heavy impacts.
                if level.hit_stop > 0.0 {
                    level.hit_stop = (level.hit_stop - DT).max(0.0);
                    acc -= DT;
                    continue;
                }

                let was_grounded = player.on_ground;
                let old_attack = player.attack_active;

                let fired_wave = player.update(
                    &level.map,
                    &level.crumbles,
                    &level.walls,
                    level.spawn_pos,
                    dir,
                    jump_pressed,
                    jump_held,
                    attack_queued,
                );

                if fired_wave {
                    level.waves.push(SoulWave {
                        pos: vec2(
                            player.pos.x + player.size.x * 0.5 + player.facing * 14.0,
                            player.pos.y + player.size.y * 0.5,
                        ),
                        vel_x: player.facing * 330.0,
                        life: 0.75,
                    });
                    level.shake = level.shake.max(2.2);
                    spawn_burst(
                        &mut level.particles,
                        player.pos + player.size * 0.5,
                        10,
                        110.0,
                        Color::new(0.90, 0.72, 1.0, 1.0),
                        world_time,
                    );
                }

                if was_grounded && player.vel.y < -80.0 {
                    if let Some(sound) = &jump_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams {
                                looped: false,
                                volume: 0.72,
                            },
                        );
                    }
                }
                if !was_grounded && player.on_ground {
                    if let Some(sound) = &landing_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams {
                                looped: false,
                                volume: 0.78,
                            },
                        );
                    }
                    spawn_burst(
                        &mut level.particles,
                        vec2(player.pos.x + player.size.x * 0.5, player.pos.y + player.size.y),
                        4,
                        45.0,
                        ASH,
                        world_time,
                    );
                }
                if old_attack <= 0.0 && player.attack_active > 0.0 {
                    if let Some(sound) = &sword_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams {
                                looped: false,
                                volume: 0.72,
                            },
                        );
                    }
                }

                // Update particles.
                for p in &mut level.particles {
                    p.pos += p.vel * DT;
                    p.vel.y += 220.0 * DT;
                    p.life -= DT;
                }
                level.particles.retain(|p| p.life > 0.0);

                // Update crumbling platforms.
                let feet_probe = Rect::new(
                    player.pos.x + 1.0,
                    player.pos.y + player.size.y,
                    player.size.x - 2.0,
                    3.0,
                );
                for c in &mut level.crumbles {
                    if c.broken {
                        c.respawn_timer -= DT;
                        if c.respawn_timer <= 0.0 {
                            c.broken = false;
                            c.triggered = false;
                        }
                    } else {
                        if !c.triggered && overlaps(feet_probe, c.rect) {
                            c.triggered = true;
                            c.shake_timer = 0.65;
                        }
                        if c.triggered {
                            c.shake_timer -= DT;
                            if c.shake_timer <= 0.0 {
                                c.broken = true;
                                c.respawn_timer = 3.0;
                                spawn_burst(
                                    &mut level.particles,
                                    c.rect.center(),
                                    10,
                                    85.0,
                                    ASH,
                                    world_time,
                                );
                            }
                        }
                    }
                }

                let player_box = Rect::new(player.pos.x, player.pos.y, player.size.x, player.size.y);

                // Lore Tablet proximity detection.
                level.active_lore = None;
                for (i, tab) in level.tablets.iter_mut().enumerate() {
                    let t_box = Rect::new(tab.pos.x - 22.0, tab.pos.y - 38.0, 44.0, 38.0);
                    if overlaps(player_box, t_box) {
                        tab.read = true;
                        level.active_lore = Some(i);
                        break;
                    }
                }

                // Waystone checkpoints.
                for cp in &mut level.checkpoints {
                    if !cp.lit {
                        let cp_box = Rect::new(cp.pos.x - 10.0, cp.pos.y - 34.0, 20.0, 34.0);
                        if overlaps(player_box, cp_box) {
                            cp.lit = true;
                            level.spawn_pos = cp.spawn_pos;
                            player.health = 5;
                            level.banner_title = "WAYSTONE KINDLED";
                            level.banner_sub = "CHECKPOINT RESTORED";
                            level.banner_timer = 2.6;
                            spawn_burst(
                                &mut level.particles,
                                vec2(cp.pos.x, cp.pos.y - 20.0),
                                14,
                                115.0,
                                PURPLE,
                                world_time,
                            );
                            if let Some(sound) = &flip_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams {
                                        looped: false,
                                        volume: 0.45,
                                    },
                                );
                            }
                        }
                    }
                }

                // Soul Shards (+35 Soul, +1 mask heal if injured).
                for shard in &mut level.shards {
                    if !shard.collected {
                        let s_box = Rect::new(shard.pos.x - 8.0, shard.pos.y - 8.0, 16.0, 16.0);
                        if overlaps(player_box, s_box) {
                            shard.collected = true;
                            level.shards_collected += 1;
                            player.soul = (player.soul + 35.0).min(100.0);
                            if player.health < 5 {
                                player.health += 1;
                            }
                            spawn_burst(
                                &mut level.particles,
                                shard.pos,
                                10,
                                95.0,
                                PURPLE,
                                world_time,
                            );
                            if let Some(sound) = &flip_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams {
                                        looped: false,
                                        volume: 0.40,
                                    },
                                );
                            }
                        }
                    }
                }

                // Sword hitbox.
                let sword_box = if player.attack_active > 0.0 {
                    let hit_x = if player.facing > 0.0 {
                        player.pos.x + player.size.x
                    } else {
                        player.pos.x - 30.0
                    };
                    Some(Rect::new(hit_x, player.pos.y + 2.0, 30.0, 24.0))
                } else {
                    None
                };

                // Air Pogo off obsidian thorns when swinging mid-air!
                if let Some(sb) = sword_box {
                    if !player.on_ground && !player.pogo_used {
                        let tx0 = (sb.x / TILE).floor() as i32;
                        let tx1 = ((sb.x + sb.w) / TILE).floor() as i32;
                        let ty0 = ((sb.y + 8.0) / TILE).floor() as i32;
                        let ty1 = ((sb.y + sb.h + 4.0) / TILE).floor() as i32;
                        let mut hit_thorn = false;
                        for ty in ty0..=ty1 {
                            for tx in tx0..=tx1 {
                                if level.map.is_hazard(tx, ty) {
                                    hit_thorn = true;
                                }
                            }
                        }
                        if hit_thorn {
                            player.vel.y = -325.0;
                            player.pogo_used = true;
                            level.shake = level.shake.max(1.8);
                            spawn_burst(
                                &mut level.particles,
                                vec2(sb.x + sb.w * 0.5, sb.y + sb.h),
                                7,
                                80.0,
                                WHITE,
                                world_time,
                            );
                            if let Some(sound) = &sword_hit_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams {
                                        looped: false,
                                        volume: 0.55,
                                    },
                                );
                            }
                        }
                    }
                }

                // Breakable cracked walls.
                for w in &mut level.walls {
                    w.hit_flash = (w.hit_flash - DT).max(0.0);
                    if !w.broken {
                        if let Some(sb) = sword_box {
                            if w.hit_flash <= 0.0 && overlaps(sb, w.rect) {
                                w.health -= 1;
                                w.hit_flash = 0.22;
                                level.hit_stop = 0.035;
                                level.shake = level.shake.max(3.0);
                                spawn_burst(
                                    &mut level.particles,
                                    w.rect.center(),
                                    10,
                                    105.0,
                                    ASH,
                                    world_time,
                                );
                                if let Some(sound) = &sword_hit_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams {
                                            looped: false,
                                            volume: 0.80,
                                        },
                                    );
                                }
                                if w.health <= 0 {
                                    w.broken = true;
                                    level.banner_title = "SECRET UNCOVERED";
                                    level.banner_sub = "THE CRACKED STONE GIVES WAY";
                                    level.banner_timer = 2.4;
                                }
                            }
                        }
                    }
                }

                // Iron Bell in Zone 5 (unseals the Waygate when struck!).
                level.bell.sway_timer = (level.bell.sway_timer - DT).max(0.0);
                let mut ring_bell = false;
                if let Some(sb) = sword_box {
                    if !level.bell.rung && overlaps(sb, level.bell.rect) {
                        ring_bell = true;
                    }
                }
                for wv in &level.waves {
                    let w_box = Rect::new(wv.pos.x - 10.0, wv.pos.y - 12.0, 20.0, 24.0);
                    if !level.bell.rung && overlaps(w_box, level.bell.rect) {
                        ring_bell = true;
                    }
                }
                if ring_bell {
                    level.bell.rung = true;
                    level.bell.sway_timer = 1.4;
                    level.gate_unlocked = true;
                    level.hit_stop = 0.05;
                    level.shake = 4.5;
                    level.banner_title = "IRON BELL RUNG";
                    level.banner_sub = "THE FIRST WAYGATE UNSEALS";
                    level.banner_timer = 3.0;
                    spawn_burst(
                        &mut level.particles,
                        level.bell.rect.center(),
                        18,
                        145.0,
                        PURPLE,
                        world_time,
                    );
                    if let Some(sound) = &sword_hit_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams {
                                looped: false,
                                volume: 0.90,
                            },
                        );
                    }
                }

                // Update Soul Crescent Waves (pierce enemies and break Warden guards!).
                for wv in &mut level.waves {
                    wv.pos.x += wv.vel_x * DT;
                    wv.life -= DT;
                    let tx = (wv.pos.x / TILE).floor() as i32;
                    let ty = (wv.pos.y / TILE).floor() as i32;
                    if level.map.solid(tx, ty) {
                        wv.life = 0.0;
                        spawn_burst(&mut level.particles, wv.pos, 8, 90.0, PURPLE, world_time);
                    }
                }
                level.waves.retain(|w| w.life > 0.0);

                // Update Enemy Orbs.
                for orb in &mut level.orbs {
                    orb.pos += orb.vel * DT;
                    orb.life -= DT;
                    let tx = (orb.pos.x / TILE).floor() as i32;
                    let ty = (orb.pos.y / TILE).floor() as i32;
                    if level.map.solid(tx, ty) {
                        orb.life = 0.0;
                        spawn_burst(&mut level.particles, orb.pos, 5, 65.0, PURPLE, world_time);
                        continue;
                    }
                    let o_box = Rect::new(orb.pos.x - 4.0, orb.pos.y - 4.0, 8.0, 8.0);
                    // Player can deflect/destroy orbs with a sword swing!
                    if let Some(sb) = sword_box {
                        if overlaps(sb, o_box) {
                            orb.life = 0.0;
                            player.soul = (player.soul + 15.0).min(100.0);
                            spawn_burst(&mut level.particles, orb.pos, 6, 85.0, WHITE, world_time);
                            continue;
                        }
                    }
                    if player.invuln <= 0.0 && overlaps(o_box, player_box) {
                        orb.life = 0.0;
                        player.health -= 1;
                        player.invuln = 0.85;
                        player.vel.x = if orb.vel.x >= 0.0 { 160.0 } else { -160.0 };
                        player.vel.y = -170.0;
                        level.shake = level.shake.max(3.5);
                        if let Some(sound) = &player_damage_sound {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams {
                                    looped: false,
                                    volume: 0.78,
                                },
                            );
                        }
                        if player.health <= 0 {
                            if let Some(sound) = &death_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams {
                                        looped: false,
                                        volume: 0.90,
                                    },
                                );
                            }
                            player = Player::at(level.spawn_pos);
                        }
                    }
                }
                level.orbs.retain(|o| o.life > 0.0);

                // Obsidian thorn hazards.
                if player.invuln <= 0.0 && player.touches_hazard(&level.map) {
                    player.health -= 1;
                    level.shake = level.shake.max(3.5);
                    if let Some(sound) = &player_damage_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams {
                                looped: false,
                                volume: 0.78,
                            },
                        );
                    }
                    player.invuln = 0.95;
                    player.vel.y = -290.0;
                    player.vel.x = -player.facing * 120.0;
                    if player.health <= 0 {
                        if let Some(sound) = &death_sound {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams {
                                    looped: false,
                                    volume: 0.90,
                                },
                            );
                        }
                        player = Player::at(level.spawn_pos);
                    }
                }

                // Enemies: update, Soul Wave hits, sword hits (with Warden shield & Air Pogo), attacks.
                for enemy in &mut level.enemies {
                    if !enemy.alive {
                        continue;
                    }
                    let was_thrusting = enemy.is_thrusting();
                    enemy.update(&player, &mut level.orbs);

                    if !was_thrusting
                        && enemy.is_thrusting()
                        && (enemy.pos.x - player.pos.x).abs() < 360.0
                    {
                        if let Some(sound) = &enemy_sound {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams {
                                    looped: false,
                                    volume: 0.60,
                                },
                            );
                        }
                    }

                    let enemy_box = Rect::new(enemy.pos.x, enemy.pos.y, enemy.size.x, enemy.size.y);

                    // Soul Crescent Wave hits (deals 2 damage and breaks Warden shields!).
                    for wv in &level.waves {
                        let w_box = Rect::new(wv.pos.x - 12.0, wv.pos.y - 14.0, 24.0, 28.0);
                        if enemy.hurt_timer <= 0.0 && overlaps(w_box, enemy_box) {
                            let dir_w = if wv.vel_x >= 0.0 { 1.0 } else { -1.0 };
                            enemy.damage(2, dir_w);
                            level.hit_stop = 0.04;
                            level.shake = level.shake.max(3.0);
                            spawn_burst(
                                &mut level.particles,
                                enemy_box.center(),
                                10,
                                120.0,
                                PURPLE,
                                world_time,
                            );
                            if !enemy.alive {
                                level.enemies_slain += 1;
                            }
                            if let Some(sound) = &sword_hit_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams {
                                        looped: false,
                                        volume: 0.85,
                                    },
                                );
                            }
                        }
                    }

                    if !enemy.alive {
                        continue;
                    }

                    // Player melee sword hit.
                    if let Some(sb) = sword_box {
                        if enemy.hurt_timer <= 0.0 && overlaps(sb, enemy_box) {
                            let hit_from_front = (player.pos.x - enemy.pos.x) * enemy.facing > 0.0;
                            if enemy.is_guarding() && hit_from_front {
                                // Clang off the Warden's front guard!
                                enemy.guard_flash = 0.22;
                                enemy.hurt_timer = 0.18;
                                player.vel.x = -player.facing * 130.0;
                                level.shake = level.shake.max(2.0);
                                spawn_burst(
                                    &mut level.particles,
                                    vec2(
                                        enemy.pos.x + enemy.size.x * 0.5 + enemy.facing * 10.0,
                                        enemy.pos.y + 14.0,
                                    ),
                                    7,
                                    95.0,
                                    WHITE,
                                    world_time,
                                );
                                if let Some(sound) = &sword_hit_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams {
                                            looped: false,
                                            volume: 0.55,
                                        },
                                    );
                                }
                            } else {
                                enemy.damage(1, player.facing);
                                player.soul = (player.soul + 25.0).min(100.0);
                                level.hit_stop = 0.042;
                                level.shake = level.shake.max(2.6);
                                if !player.on_ground && !player.pogo_used && player.pos.y < enemy.pos.y {
                                    player.vel.y = -320.0;
                                    player.pogo_used = true;
                                }
                                spawn_burst(
                                    &mut level.particles,
                                    enemy_box.center(),
                                    if enemy.alive { 8 } else { 14 },
                                    if enemy.alive { 95.0 } else { 130.0 },
                                    PURPLE,
                                    world_time,
                                );
                                if !enemy.alive {
                                    level.enemies_slain += 1;
                                }
                                if let Some(sound) = &sword_hit_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams {
                                            looped: false,
                                            volume: 0.82,
                                        },
                                    );
                                }
                            }
                        }
                    }

                    if !enemy.alive {
                        continue;
                    }

                    let p_box = Rect::new(player.pos.x, player.pos.y, player.size.x, player.size.y);

                    // Enemy weapon thrust.
                    if enemy.is_thrusting() && player.invuln <= 0.0 {
                        let reach = enemy.weapon_reach();
                        let weapon_box = Rect::new(
                            if enemy.facing > 0.0 {
                                enemy.pos.x + enemy.size.x
                            } else {
                                enemy.pos.x - reach
                            },
                            enemy.pos.y + enemy.size.y * 0.28,
                            reach,
                            enemy.size.y * 0.52,
                        );
                        if overlaps(weapon_box, p_box) {
                            player.health -= 1;
                            level.shake = level.shake.max(3.8);
                            if let Some(sound) = &player_damage_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams {
                                        looped: false,
                                        volume: 0.78,
                                    },
                                );
                            }
                            player.invuln = 0.85;
                            player.vel.x = enemy.facing * 210.0;
                            player.vel.y = -210.0;
                            if player.health <= 0 {
                                if let Some(sound) = &death_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams {
                                            looped: false,
                                            volume: 0.90,
                                        },
                                    );
                                }
                                player = Player::at(level.spawn_pos);
                            }
                        }
                    }

                    // Enemy body contact damage.
                    if player.invuln <= 0.0 && overlaps(p_box, enemy_box) {
                        player.health -= 1;
                        level.shake = level.shake.max(3.5);
                        if let Some(sound) = &player_damage_sound {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams {
                                    looped: false,
                                    volume: 0.78,
                                },
                            );
                        }
                        player.invuln = 0.85;
                        player.vel.x = if player.pos.x < enemy.pos.x { -190.0 } else { 190.0 };
                        player.vel.y = -190.0;
                        if player.health <= 0 {
                            if let Some(sound) = &death_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams {
                                        looped: false,
                                        volume: 0.90,
                                    },
                                );
                            }
                            player = Player::at(level.spawn_pos);
                        }
                    }
                }

                // Exit Waygate check (requires ringing the Iron Bell).
                let final_box = Rect::new(player.pos.x, player.pos.y, player.size.x, player.size.y);
                if overlaps(final_box, level.exit_gate) {
                    if level.gate_unlocked {
                        level.clear_time = world_time;
                        state = GameState::LevelComplete;
                        acc = 0.0;
                        break;
                    } else if level.banner_timer <= 0.0 {
                        level.banner_title = "WAYGATE SEALED";
                        level.banner_sub = "STRIKE THE IRON BELL ON THE HIGH LEDGE";
                        level.banner_timer = 2.4;
                    }
                }

                jump_pressed = false;
                attack_queued = false;
                acc -= DT;
            }

            if player.on_ground && player.vel.x.abs() > 35.0 {
                footstep_clock += dt;
                if footstep_clock >= 0.34 {
                    footstep_clock = 0.0;
                    if let Some(Some(sound)) =
                        footstep_sounds.get(footstep_index % footstep_sounds.len())
                    {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams {
                                looped: false,
                                volume: 0.58,
                            },
                        );
                    }
                    footstep_index = (footstep_index + 1) % footstep_sounds.len();
                }
            } else {
                footstep_clock = 0.12;
            }

            let target = player.pos + player.size / 2.0 - vec2(view.w / 2.0, view.h / 2.0);
            cam_pos += (target - cam_pos) * 0.12;

            cam_pos.x = cam_pos
                .x
                .clamp(0.0, (level.map.w as f32 * TILE - view.w).max(0.0));
            cam_pos.y = cam_pos
                .y
                .clamp(0.0, (level.map.h as f32 * TILE - view.h).max(0.0));
        } else {
            acc = 0.0;
            jump_pressed = false;
            attack_queued = false;
        }

        if state == GameState::Playing
            || state == GameState::Paused
            || state == GameState::LevelComplete
        {
            let want = ((view.w * 2.0).round() as u32, (view.h * 2.0).round() as u32);
            if rt.is_none() || want != rt_size {
                let t = render_target(want.0.max(2), want.1.max(2));
                t.texture.set_filter(FilterMode::Linear);
                rt = Some(t);
                rt_size = want;
            }
        }

        match state {
            GameState::Menu => draw_menu(&ui, font.as_ref(), &cave_background, menu_time),
            GameState::Controls => draw_controls(&ui, font.as_ref(), &cave_background, menu_time),
            GameState::Playing | GameState::Paused | GameState::LevelComplete => {
                let shake_off = if level.shake > 0.05 && state == GameState::Playing {
                    vec2(
                        (world_time * 95.0).sin() * level.shake,
                        (world_time * 127.0).cos() * level.shake,
                    )
                } else {
                    Vec2::ZERO
                };
                let cam = vec2((cam_pos.x + shake_off.x).round(), (cam_pos.y + shake_off.y).round());

                if let Some(rt) = &rt {
                    let mut camera =
                        Camera2D::from_display_rect(Rect::new(0.0, 0.0, view.w, view.h));
                    camera.render_target = Some(rt.clone());
                    set_camera(&camera);
                    draw_world(&level, cam, &cave_background, world_time, &view);

                    set_default_camera();
                    clear_background(BLACK);
                    draw_texture_ex(
                        &rt.texture,
                        0.0,
                        0.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(vec2(ui.sw, ui.sh)),
                            flip_y: true,
                            ..Default::default()
                        },
                    );

                    let mut native =
                        Camera2D::from_display_rect(Rect::new(0.0, 0.0, view.w, view.h));
                    native.zoom.y = -native.zoom.y;
                    set_camera(&native);
                    draw_player(&player, cam, hero_sheet.as_ref(), hero_single.as_ref());
                    draw_sword_effect(&player, cam, 0.30);
                    set_default_camera();
                }

                if state == GameState::Playing {
                    draw_hud(&ui, font.as_ref(), &player, &level, world_time, true);
                    draw_touch_controls(font.as_ref());
                } else if state == GameState::Paused {
                    draw_hud(&ui, font.as_ref(), &player, &level, world_time, false);
                    draw_pause(&ui, font.as_ref());
                } else {
                    draw_level_complete(&ui, font.as_ref(), &level);
                }
            }
        }

        next_frame().await;
    }
}