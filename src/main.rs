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
const VIOLET_BRIGHT: Color = Color::new(0.86, 0.56, 1.0, 1.0);
const CYAN_SOUL: Color = Color::new(0.55, 0.82, 1.0, 1.0);
const ASH: Color = Color::new(0.78, 0.76, 0.82, 1.0);
const DARK: Color = Color::new(0.035, 0.03, 0.045, 1.0);

const TILE_EMPTY: u8 = 0;
const TILE_SOLID: u8 = 1;
const TILE_THORNS: u8 = 2;
const TILE_PILLAR: u8 = 3;

const NUM_LEVELS: usize = 7;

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
const ATTACK_TIME: f32 = 0.30;

// Menu layout (logical 640x360 space).
const BTN_NEW: f32 = 154.0;
const BTN_STAGE_Y: f32 = 198.0;
const BTN_CTRL: f32 = 248.0;
const BTN_RESUME: f32 = 168.0;
const BTN_MAIN_MENU: f32 = 214.0;
const BTN_BACK: f32 = 292.0;
const BTN_NEXT: f32 = 222.0;
const BTN_REPLAY: f32 = 262.0;
const BTN_COMPLETE_MENU: f32 = 302.0;

#[derive(Clone, Copy, PartialEq)]
enum GameState {
    Menu,
    Playing,
    Paused,
    Controls,
    LevelComplete,
    WorldVictory,
}

#[derive(Clone, Copy, PartialEq)]
enum EnemyKind {
    Sentinel, // Ashen Husk bone-beetle crawler
    Stalker,  // Bramble Stalker claw pouncer
    Warden,   // Iron Bell-Warden tower-shield knight
    Wisp,     // Lantern Wisp floating bell-spirit
    Spitter,  // Cistern Spitter amphibious arcing-venom husk
    Lancer,   // Gilded Choir-Lancer high-speed lance charger
}

#[derive(Clone, Copy, PartialEq)]
enum Speaker {
    Hero,
    Mara,
    Vesper,
}

#[derive(Clone, Copy)]
struct DialogueLine {
    speaker: Speaker,
    name: &'static str,
    title: &'static str,
    line1: &'static str,
    line2: &'static str,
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

    fn fill(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, v: u8) {
        let ex = x1.min(self.w);
        let ey = y1.min(self.h);
        for y in y0..ey {
            for x in x0..ex {
                self.tiles[y * self.w + x] = v;
            }
        }
    }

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

struct PlayerBolt {
    pos: Vec2,
    vel_x: f32,
    life: f32,
    empowered: bool,
}

struct EnemyOrb {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    radius: f32,
    gravity: f32,
    color: Color,
}

#[derive(Clone, Copy)]
struct BiomeTheme {
    stone_base: Color,
    stone_hi: Color,
    stone_dark: Color,
    trim_color: Color,
    accent_glow: Color,
    bg_dim: f32,
    ambient_kind: u8, // 0=ash, 1=rain, 2=gold_rays, 3=crimson_spores, 4=storm_wind, 5=candle_embers, 6=violet_sparks
}

struct WaterZone {
    rect: Rect,
    toxic: bool, // false = swimmable cyan cistern water; true = lethal bubbling crimson mire
}

struct MovingPlatform {
    rect: Rect,
    start: Vec2,
    end: Vec2,
    speed: f32,
    phase: f32,
    dx: f32,
    dy: f32,
}

impl MovingPlatform {
    fn new(tx0: f32, ty0: f32, tx1: f32, ty1: f32, tw: f32, speed: f32, phase: f32) -> Self {
        let start = vec2(tx0 * TILE, ty0 * TILE);
        let end = vec2(tx1 * TILE, ty1 * TILE);
        let t = 0.5 - 0.5 * phase.cos();
        let pos = start.lerp(end, t);
        Self {
            rect: Rect::new(pos.x, pos.y, tw * TILE, 10.0),
            start,
            end,
            speed,
            phase,
            dx: 0.0,
            dy: 0.0,
        }
    }

    fn update(&mut self) {
        let old_x = self.rect.x;
        let old_y = self.rect.y;
        self.phase += self.speed * DT;
        let t = 0.5 - 0.5 * self.phase.cos();
        let pos = self.start.lerp(self.end, t);
        self.rect.x = pos.x;
        self.rect.y = pos.y;
        self.dx = self.rect.x - old_x;
        self.dy = self.rect.y - old_y;
    }
}

struct PendulumTrap {
    pivot: Vec2,
    length: f32,
    max_angle: f32,
    speed: f32,
    phase: f32,
    angle: f32,
    blade_radius: f32,
}

impl PendulumTrap {
    fn new(tx: f32, ty: f32, length_tiles: f32, max_angle: f32, speed: f32, phase: f32) -> Self {
        let angle = phase.sin() * max_angle;
        Self {
            pivot: vec2(tx * TILE, ty * TILE),
            length: length_tiles * TILE,
            max_angle,
            speed,
            phase,
            angle,
            blade_radius: 14.0,
        }
    }

    fn update(&mut self) {
        self.phase += self.speed * DT;
        self.angle = self.phase.sin() * self.max_angle;
    }

    fn tip(&self) -> Vec2 {
        self.pivot + vec2(self.angle.sin() * self.length, self.angle.cos() * self.length)
    }
}

struct TimedSpike {
    rect: Rect,
    cycle: f32,
    active_dur: f32,
    timer: f32,
}

impl TimedSpike {
    fn new(tx: f32, floor_ty: f32, tw: f32, cycle: f32, active_dur: f32, phase_offset: f32) -> Self {
        Self {
            rect: Rect::new(tx * TILE, floor_ty * TILE - 12.0, tw * TILE, 12.0),
            cycle,
            active_dur,
            timer: phase_offset,
        }
    }

    fn is_active(&self) -> bool {
        (self.timer % self.cycle) < self.active_dur
    }

    fn is_warning(&self) -> bool {
        let t = self.timer % self.cycle;
        t >= self.cycle - 0.55
    }
}

struct FallingRock {
    x: f32,
    y: f32,
    home_y: f32,
    vy: f32,
    w: f32,
    h: f32,
    state: u8, // 0=hanging, 1=shaking, 2=falling, 3=shattered
    timer: f32,
}

impl FallingRock {
    fn new(tx: f32, ceil_ty: f32) -> Self {
        let y = ceil_ty * TILE;
        Self {
            x: tx * TILE,
            y,
            home_y: y,
            vy: 0.0,
            w: 14.0,
            h: 22.0,
            state: 0,
            timer: 0.0,
        }
    }
}

struct SporeVent {
    x: f32,
    y: f32,
    height: f32,
    cycle: f32,
    active_dur: f32,
    timer: f32,
    color: Color,
}

impl SporeVent {
    fn new(tx: f32, floor_ty: f32, height_tiles: f32, cycle: f32, active_dur: f32, offset: f32, color: Color) -> Self {
        Self {
            x: tx * TILE,
            y: floor_ty * TILE,
            height: height_tiles * TILE,
            cycle,
            active_dur,
            timer: offset,
            color,
        }
    }

    fn is_active(&self) -> bool {
        (self.timer % self.cycle) < self.active_dur
    }

    fn is_warning(&self) -> bool {
        let t = self.timer % self.cycle;
        t >= self.cycle - 0.65
    }

    fn hitbox(&self) -> Rect {
        Rect::new(self.x - 8.0, self.y - self.height, 16.0, self.height)
    }
}

struct GameAssets {
    bgs: [Texture2D; 7],
    enemy_crawler: Option<Texture2D>,
    enemy_warden: Option<Texture2D>,
    enemy_stalker: Option<Texture2D>,
    enemy_wisp: Option<Texture2D>,
    enemy_spitter: Option<Texture2D>,
    enemy_lancer: Option<Texture2D>,
    boss_vesper: Option<Texture2D>,
    portrait_mara: Option<Texture2D>,
    portrait_vesper: Option<Texture2D>,
}

struct Shockwave {
    pos: Vec2,
    vel_x: f32,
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
        if particles.len() >= 84 {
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

// ===========================================================================
// Massive World 1 Final Boss: VESPER, THE HOLLOW BELL-KEEPER
// ===========================================================================

#[derive(Clone, Copy, PartialEq)]
enum BossAction {
    Idle,
    SweepWindup,
    SweepActive,
    LeapRise,
    LeapSlam,
    BellToll,
    Recover,
}

struct Boss {
    pos: Vec2,
    vel: Vec2,
    size: Vec2,
    floor_y: f32,
    min_x: f32,
    max_x: f32,
    health: i32,
    max_health: i32,
    facing: f32,
    action: BossAction,
    action_timer: f32,
    hurt_timer: f32,
    anim_time: f32,
    phase: u8,
    phase2_spoken: bool,
    alive: bool,
    pattern_idx: usize,
}

impl Boss {
    fn new(floor_tile_y: f32, min_tile_x: f32, max_tile_x: f32) -> Self {
        // Massive towering boss: 72 x 104 logical px (more than 4x the hero's height!).
        let size = vec2(72.0, 104.0);
        let floor_y = floor_tile_y * TILE;
        Self {
            pos: vec2(44.0 * TILE, floor_y - size.y),
            vel: Vec2::ZERO,
            size,
            floor_y,
            min_x: min_tile_x * TILE,
            max_x: max_tile_x * TILE - size.x,
            health: 34,
            max_health: 34,
            facing: -1.0,
            action: BossAction::Idle,
            action_timer: 1.0,
            hurt_timer: 0.0,
            anim_time: 0.0,
            phase: 1,
            phase2_spoken: false,
            alive: true,
            pattern_idx: 0,
        }
    }

    fn update(
        &mut self,
        player: &Player,
        orbs: &mut Vec<EnemyOrb>,
        shockwaves: &mut Vec<Shockwave>,
        particles: &mut Vec<Particle>,
        shake: &mut f32,
        time: f32,
    ) -> bool {
        if !self.alive {
            return false;
        }
        let mut played_attack_sfx = false;
        self.anim_time += DT;
        self.hurt_timer = (self.hurt_timer - DT).max(0.0);
        self.action_timer = (self.action_timer - DT).max(0.0);

        let new_phase = if self.health <= 11 {
            3
        } else if self.health <= 22 {
            2
        } else {
            1
        };
        if new_phase > self.phase {
            self.phase = new_phase;
            *shake = (*shake).max(5.5);
            spawn_burst(
                particles,
                self.pos + self.size * 0.5,
                22,
                160.0,
                VIOLET_BRIGHT,
                time,
            );
        }

        let center_x = self.pos.x + self.size.x * 0.5;
        let player_cx = player.pos.x + player.size.x * 0.5;
        let dx = player_cx - center_x;

        match self.action {
            BossAction::Idle => {
                self.facing = if dx >= 0.0 { 1.0 } else { -1.0 };
                let walk_speed = if self.phase >= 2 { 56.0 } else { 42.0 };
                if dx.abs() > 75.0 {
                    self.pos.x = (self.pos.x + self.facing * walk_speed * DT)
                        .clamp(self.min_x, self.max_x);
                }
                if self.action_timer <= 0.0 {
                    self.pattern_idx = (self.pattern_idx + 1) % 3;
                    if dx.abs() < 115.0 && self.pattern_idx != 2 {
                        self.action = BossAction::SweepWindup;
                        self.action_timer = if self.phase == 3 { 0.44 } else { 0.56 };
                    } else if self.pattern_idx == 1 {
                        self.action = BossAction::LeapRise;
                        self.action_timer = 0.45;
                        self.vel.y = -460.0;
                        self.vel.x = (dx * 1.15).clamp(-220.0, 220.0);
                        played_attack_sfx = true;
                    } else {
                        self.action = BossAction::BellToll;
                        self.action_timer = 0.85;
                        played_attack_sfx = true;
                    }
                }
            }
            BossAction::SweepWindup => {
                if self.action_timer <= 0.0 {
                    self.action = BossAction::SweepActive;
                    self.action_timer = 0.28;
                    played_attack_sfx = true;
                    *shake = (*shake).max(3.5);
                }
            }
            BossAction::SweepActive => {
                self.pos.x = (self.pos.x + self.facing * 150.0 * DT).clamp(self.min_x, self.max_x);
                if self.action_timer <= 0.0 {
                    self.action = BossAction::Recover;
                    self.action_timer = if self.phase == 3 { 0.48 } else { 0.68 };
                }
            }
            BossAction::LeapRise => {
                self.vel.y += GRAVITY * 0.95 * DT;
                self.pos += self.vel * DT;
                self.pos.x = self.pos.x.clamp(self.min_x, self.max_x);
                if self.vel.y > 0.0 {
                    self.action = BossAction::LeapSlam;
                    self.vel.y = 520.0;
                    self.vel.x *= 0.25;
                }
            }
            BossAction::LeapSlam => {
                self.pos += self.vel * DT;
                self.pos.x = self.pos.x.clamp(self.min_x, self.max_x);
                if self.pos.y + self.size.y >= self.floor_y {
                    self.pos.y = self.floor_y - self.size.y;
                    self.vel = Vec2::ZERO;
                    *shake = 6.5;
                    let ground = self.floor_y - 8.0;
                    let cx = self.pos.x + self.size.x * 0.5;
                    let spd = if self.phase >= 2 { 225.0 } else { 185.0 };
                    shockwaves.push(Shockwave {
                        pos: vec2(cx - 24.0, ground),
                        vel_x: -spd,
                        life: 2.0,
                    });
                    shockwaves.push(Shockwave {
                        pos: vec2(cx + 24.0, ground),
                        vel_x: spd,
                        life: 2.0,
                    });
                    spawn_burst(particles, vec2(cx, self.floor_y), 18, 150.0, PURPLE, time);
                    self.action = BossAction::Recover;
                    self.action_timer = if self.phase == 3 { 0.55 } else { 0.80 };
                }
            }
            BossAction::BellToll => {
                if self.action_timer <= 0.35 && self.action_timer + DT > 0.35 {
                    *shake = (*shake).max(4.5);
                    let origin = vec2(center_x + self.facing * 26.0, self.pos.y + 34.0);
                    let count = if self.phase == 3 { 5 } else if self.phase == 2 { 4 } else { 3 };
                    for i in 0..count {
                        let spread = (i as f32 - (count as f32 - 1.0) * 0.5) * 0.24;
                        let base_ang = (player.pos.y - origin.y).atan2(player_cx - origin.x);
                        let a = base_ang + spread;
                        orbs.push(EnemyOrb {
                            pos: origin,
                            vel: vec2(a.cos() * 145.0, a.sin() * 145.0),
                            life: 3.0,
                            radius: 6.0,
                            gravity: 0.0,
                            color: PURPLE,
                        });
                    }
                    // Phase 2+: raining belfry embers from above!
                    if self.phase >= 2 {
                        let drops = if self.phase == 3 { 4 } else { 2 };
                        for i in 0..drops {
                            let rx = self.min_x + 48.0 + ((i as f32 + 0.5) / drops as f32) * (self.max_x - self.min_x - 24.0);
                            orbs.push(EnemyOrb {
                                pos: vec2(rx, 5.5 * TILE),
                                vel: vec2(0.0, 125.0),
                                life: 3.4,
                                radius: 5.5,
                                gravity: 0.0,
                                color: Color::new(0.86, 0.36, 1.0, 1.0),
                            });
                        }
                    }
                    spawn_burst(particles, origin, 14, 130.0, VIOLET_BRIGHT, time);
                }
                if self.action_timer <= 0.0 {
                    self.action = BossAction::Recover;
                    self.action_timer = if self.phase == 3 { 0.52 } else { 0.72 };
                }
            }
            BossAction::Recover => {
                if self.action_timer <= 0.0 {
                    self.action = BossAction::Idle;
                    self.action_timer = if self.phase == 3 { 0.50 } else { 0.75 };
                }
            }
        }
        played_attack_sfx
    }

    fn sweep_hitbox(&self) -> Option<Rect> {
        if self.action != BossAction::SweepActive {
            return None;
        }
        let reach = 64.0;
        let x = if self.facing > 0.0 {
            self.pos.x + self.size.x - 10.0
        } else {
            self.pos.x - reach + 10.0
        };
        Some(Rect::new(x, self.pos.y + 32.0, reach, 56.0))
    }

    fn damage(&mut self, amount: i32) {
        if !self.alive || self.hurt_timer > 0.0 {
            return;
        }
        self.health = (self.health - amount).max(0);
        self.hurt_timer = 0.16;
        if self.health <= 0 {
            self.alive = false;
        }
    }
}

struct Level {
    index: usize,
    code: &'static str,
    name: &'static str,
    next_tease: &'static str,
    tint: Color,
    theme: BiomeTheme,
    map: Map,
    enemies: Vec<Enemy>,
    boss: Option<Boss>,
    shards: Vec<SoulShard>,
    checkpoints: Vec<Checkpoint>,
    crumbles: Vec<CrumblePlatform>,
    walls: Vec<BreakableWall>,
    water_zones: Vec<WaterZone>,
    moving_platforms: Vec<MovingPlatform>,
    pendulums: Vec<PendulumTrap>,
    timed_spikes: Vec<TimedSpike>,
    falling_rocks: Vec<FallingRock>,
    spore_vents: Vec<SporeVent>,
    bell: Option<IronBell>,
    braziers: Vec<Vec2>,
    waves: Vec<SoulWave>,
    bolts: Vec<PlayerBolt>,
    orbs: Vec<EnemyOrb>,
    shockwaves: Vec<Shockwave>,
    particles: Vec<Particle>,
    exit_gate: Option<Rect>,
    gate_unlocked: bool,
    spawn_pos: Vec2,
    banner_title: &'static str,
    banner_sub: &'static str,
    banner_timer: f32,
    dialogue: Vec<DialogueLine>,
    dialogue_idx: usize,
    dialogue_grace: f32,
    victory_dialogue_played: bool,
    enemies_slain: usize,
    shards_collected: usize,
    clear_time: f32,
    hit_stop: f32,
    shake: f32,
}

fn biome_theme(idx: usize) -> BiomeTheme {
    match idx {
        // 1-1 The Ashen Descent: obsidian charcoal + pale ash + violet lanterns
        0 => BiomeTheme {
            stone_base: Color::new(0.11, 0.10, 0.15, 1.0),
            stone_hi: Color::new(0.24, 0.22, 0.30, 1.0),
            stone_dark: Color::new(0.05, 0.04, 0.08, 1.0),
            trim_color: Color::new(0.36, 0.32, 0.44, 0.85),
            accent_glow: Color::new(0.72, 0.44, 1.0, 1.0),
            bg_dim: 0.24,
            ambient_kind: 0,
        },
        // 1-2 The Weeping Cistern: wet slate + glowing cyan moss + rain droplets
        1 => BiomeTheme {
            stone_base: Color::new(0.08, 0.13, 0.16, 1.0),
            stone_hi: Color::new(0.17, 0.28, 0.34, 1.0),
            stone_dark: Color::new(0.04, 0.07, 0.10, 1.0),
            trim_color: Color::new(0.24, 0.72, 0.78, 0.85),
            accent_glow: Color::new(0.30, 0.92, 1.0, 1.0),
            bg_dim: 0.22,
            ambient_kind: 1,
        },
        // 1-3 The Shattered Nave: warm weathered cathedral limestone + antique gold trim
        2 => BiomeTheme {
            stone_base: Color::new(0.15, 0.13, 0.12, 1.0),
            stone_hi: Color::new(0.30, 0.26, 0.22, 1.0),
            stone_dark: Color::new(0.07, 0.06, 0.06, 1.0),
            trim_color: Color::new(0.78, 0.62, 0.30, 0.90),
            accent_glow: Color::new(1.0, 0.84, 0.45, 1.0),
            bg_dim: 0.20,
            ambient_kind: 2,
        },
        // 1-4 The Thorned Catacombs: deep burgundy obsidian + crimson briars & spores
        3 => BiomeTheme {
            stone_base: Color::new(0.14, 0.09, 0.12, 1.0),
            stone_hi: Color::new(0.28, 0.17, 0.22, 1.0),
            stone_dark: Color::new(0.07, 0.03, 0.05, 1.0),
            trim_color: Color::new(0.78, 0.20, 0.34, 0.90),
            accent_glow: Color::new(0.95, 0.28, 0.48, 1.0),
            bg_dim: 0.24,
            ambient_kind: 3,
        },
        // 1-5 The Hanging Bridges: storm-blue iron & slate + electric indigo wind
        4 => BiomeTheme {
            stone_base: Color::new(0.09, 0.11, 0.17, 1.0),
            stone_hi: Color::new(0.20, 0.25, 0.35, 1.0),
            stone_dark: Color::new(0.04, 0.05, 0.09, 1.0),
            trim_color: Color::new(0.46, 0.58, 0.80, 0.85),
            accent_glow: Color::new(0.55, 0.78, 1.0, 1.0),
            bg_dim: 0.22,
            ambient_kind: 4,
        },
        // 1-6 The Choir's Rest: royal indigo marble + silver filigree + candle embers
        5 => BiomeTheme {
            stone_base: Color::new(0.11, 0.10, 0.19, 1.0),
            stone_hi: Color::new(0.24, 0.23, 0.38, 1.0),
            stone_dark: Color::new(0.05, 0.04, 0.10, 1.0),
            trim_color: Color::new(0.76, 0.74, 0.88, 0.90),
            accent_glow: Color::new(1.0, 0.86, 0.52, 1.0),
            bg_dim: 0.20,
            ambient_kind: 5,
        },
        // 1-7 The Sunken Belfry: ancient dark bell-tower stone + violet lightning glow
        _ => BiomeTheme {
            stone_base: Color::new(0.11, 0.09, 0.16, 1.0),
            stone_hi: Color::new(0.25, 0.21, 0.34, 1.0),
            stone_dark: Color::new(0.04, 0.03, 0.07, 1.0),
            trim_color: Color::new(0.68, 0.42, 0.98, 0.90),
            accent_glow: Color::new(0.84, 0.54, 1.0, 1.0),
            bg_dim: 0.20,
            ambient_kind: 6,
        },
    }
}

fn level_meta(idx: usize) -> (&'static str, &'static str, &'static str, Color) {
    match idx {
        0 => (
            "WORLD 1-1",
            "THE ASHEN DESCENT",
            "THE FIRST SEAL BREAKS. BELOW WAITS THE WEEPING CISTERN...",
            Color::new(0.04, 0.03, 0.07, 1.0),
        ),
        1 => (
            "WORLD 1-2",
            "THE WEEPING CISTERN",
            "THE FLOODED VAULT OPENS TOWARD THE SHATTERED NAVE...",
            Color::new(0.025, 0.04, 0.075, 1.0),
        ),
        2 => (
            "WORLD 1-3",
            "THE SHATTERED NAVE",
            "BEYOND THE BROKEN ARCHES LIE THE THORNED CATACOMBS...",
            Color::new(0.05, 0.03, 0.075, 1.0),
        ),
        3 => (
            "WORLD 1-4",
            "THE THORNED CATACOMBS",
            "YOUR BELL-FORGED BLADE SINGS. ASCEND THE HANGING BRIDGES...",
            Color::new(0.055, 0.025, 0.065, 1.0),
        ),
        4 => (
            "WORLD 1-5",
            "THE HANGING BRIDGES",
            "THE CHASM CROSSED. ONLY THE CHOIR'S REST REMAINS...",
            Color::new(0.035, 0.032, 0.08, 1.0),
        ),
        5 => (
            "WORLD 1-6",
            "THE CHOIR'S REST",
            "SIX BELLS HAVE RUNG. THE SUNKEN BELFRY AWAITS...",
            Color::new(0.045, 0.022, 0.075, 1.0),
        ),
        _ => (
            "WORLD 1-7",
            "THE SUNKEN BELFRY",
            "VESPER HAS FALLEN. THE HUSH RECEDES FROM THE KINGDOM...",
            Color::new(0.055, 0.02, 0.085, 1.0),
        ),
    }
}

fn intro_dialogue(idx: usize) -> Vec<DialogueLine> {
    match idx {
        0 => vec![
            DialogueLine {
                speaker: Speaker::Mara,
                name: "ELDER MARA",
                title: "LANTERN-KEEPER",
                line1: "You wake at last, little Vessel. The seven bells have fallen silent.",
                line2: "Use your blade up close, and press SHOOT to loose Soul Bolts from afar.",
            },
            DialogueLine {
                speaker: Speaker::Hero,
                name: "THE VESSEL",
                title: "ASHEN WANDERER",
                line1: "The purple fog rises from the deep. Who sealed these caverns?",
                line2: "I will strike the Iron Bells and break the silence below.",
            },
        ],
        1 => vec![
            DialogueLine {
                speaker: Speaker::Mara,
                name: "ELDER MARA",
                title: "LANTERN-KEEPER",
                line1: "These are the Weeping Cisterns. Watch the Bell-Wisps drifting overhead.",
                line2: "Your ranged Soul Bolts can knock them out of the dark before they fire.",
            },
        ],
        2 => vec![
            DialogueLine {
                speaker: Speaker::Mara,
                name: "ELDER MARA",
                title: "LANTERN-KEEPER",
                line1: "The Shattered Nave—where the armored Wardens still keep their oath.",
                line2: "Dash through their shield, or shatter it with an empowered Soul Bolt.",
            },
        ],
        3 => vec![
            DialogueLine {
                speaker: Speaker::Mara,
                name: "ELDER MARA",
                title: "LANTERN-KEEPER",
                line1: "Take this Bell-Forged Edge. Its reach is longer and its cut runs deeper.",
                line2: "The Thorned Catacombs ahead will test every jump and mid-air pogo.",
            },
            DialogueLine {
                speaker: Speaker::Hero,
                name: "THE VESSEL",
                title: "ASHEN WANDERER",
                line1: "The steel hums like a distant chime. I can feel Vesper's weight below.",
                line2: "Four gates down—three more until the Belfry.",
            },
        ],
        4 => vec![
            DialogueLine {
                speaker: Speaker::Vesper,
                name: "VESPER",
                title: "THE HOLLOW BELL-KEEPER",
                line1: "Small shadow... why do you climb the Hanging Bridges toward my toll?",
                line2: "Turn back, or the abyss beneath the stone will claim your ash.",
            },
        ],
        5 => vec![
            DialogueLine {
                speaker: Speaker::Mara,
                name: "ELDER MARA",
                title: "LANTERN-KEEPER",
                line1: "The Choir's Rest. Beyond this final gate stands Vesper himself.",
                line2: "Keep your Soul charged—you will need every weapon in the Belfry.",
            },
        ],
        _ => vec![
            DialogueLine {
                speaker: Speaker::Vesper,
                name: "VESPER",
                title: "THE HOLLOW BELL-KEEPER",
                line1: "SIX BELLS RUNG... AND YOU STAND BEFORE THE GREAT BELFRY.",
                line2: "I AM THE SEAL THAT HOLDS THE HUSH. COME—PROVE YOUR ASH!",
            },
            DialogueLine {
                speaker: Speaker::Hero,
                name: "THE VESSEL",
                title: "ASHEN WANDERER",
                line1: "Your vigil has turned to rot, Bell-Keeper. The kingdom cannot breathe.",
                line2: "Raise your halberd. This silence ends tonight.",
            },
        ],
    }
}

impl Level {
    fn has_bell_forged_blade(&self) -> bool {
        self.index >= 3
    }

    fn build(idx: usize) -> Self {
        let idx = idx.min(NUM_LEVELS - 1);
        if idx == 6 {
            return Self::build_boss_level();
        }

        let (code, name, next_tease, tint) = level_meta(idx);
        let theme = biome_theme(idx);
        let dialogue = intro_dialogue(idx);

        let mut enemies = Vec::new();
        let mut shards = Vec::new();
        let mut checkpoints = Vec::new();
        let mut crumbles = Vec::new();
        let mut walls = Vec::new();
        let mut water_zones = Vec::new();
        let mut moving_platforms = Vec::new();
        let mut pendulums = Vec::new();
        let mut timed_spikes = Vec::new();
        let mut falling_rocks = Vec::new();
        let mut spore_vents = Vec::new();
        let mut braziers = Vec::new();

        let (map, bell, exit_gate, spawn_pos) = match idx {
            // ================================================================
            // 1-1: THE ASHEN DESCENT — Gothic Cavern, Falling Stalactites, Husks & Bell-Warden
            // ================================================================
            0 => {
                let (w, h) = (108usize, 22usize);
                let mut m = Map::new(w, h);
                m.fill(0, 0, w, 2, TILE_SOLID);
                m.fill(0, 0, 2, h, TILE_SOLID);
                m.fill(w - 2, 0, w, h, TILE_SOLID);
                m.fill_pillars(10, 2, 12, 16);
                m.fill_pillars(34, 2, 36, 15);
                m.fill_pillars(64, 2, 66, 15);
                m.fill_pillars(90, 2, 92, 16);

                // Starting landing & descent steps
                m.fill(2, 16, 20, h, TILE_SOLID);
                m.fill(20, 17, 25, h, TILE_SOLID);
                m.fill(25, 19, 31, h, TILE_SOLID);
                m.fill(25, 18, 31, 19, TILE_THORNS);
                m.fill(31, 16, 48, h, TILE_SOLID);
                m.fill(36, 13, 42, 14, TILE_SOLID);

                // Crumbling bridge chasm
                m.fill(48, 20, 60, h, TILE_SOLID);
                m.fill(48, 19, 60, 20, TILE_THORNS);
                crumbles.push(CrumblePlatform::new(49.0, 16.0, 3.0));
                crumbles.push(CrumblePlatform::new(54.0, 15.0, 3.0));

                // Bell sanctuary & secret upper crypt
                m.fill(60, 15, 78, h, TILE_SOLID);
                m.fill(66, 12, 72, 13, TILE_SOLID);
                m.fill(78, 17, 88, h, TILE_SOLID);
                m.fill(88, 15, w - 2, h, TILE_SOLID);

                // Secret breakable wall chamber at x=12..18, y=10..13
                m.fill(10, 12, 19, 13, TILE_SOLID);
                walls.push(BreakableWall::new(18.0, 9.0, 1.0, 3.0));
                shards.push(SoulShard { pos: vec2(13.5 * TILE, 10.8 * TILE), collected: false, phase: 0.70 });

                // Falling ceiling stalactites
                falling_rocks.push(FallingRock::new(22.5, 2.0));
                falling_rocks.push(FallingRock::new(43.5, 2.0));
                falling_rocks.push(FallingRock::new(82.5, 2.0));

                // Enemies: Ashen Husks (Sentinel) + Iron Bell-Warden
                enemies.push(Enemy::spawn(EnemyKind::Sentinel, 14.0, 16.0, 8.0, 19.0));
                enemies.push(Enemy::spawn(EnemyKind::Sentinel, 37.0, 16.0, 32.0, 46.0));
                enemies.push(Enemy::spawn(EnemyKind::Warden, 68.0, 15.0, 62.0, 76.0));
                enemies.push(Enemy::spawn(EnemyKind::Sentinel, 82.0, 17.0, 79.0, 87.0));

                shards.push(SoulShard { pos: vec2(27.5 * TILE, 14.2 * TILE), collected: false, phase: 1.40 });
                shards.push(SoulShard { pos: vec2(38.5 * TILE, 11.5 * TILE), collected: false, phase: 2.10 });
                shards.push(SoulShard { pos: vec2(68.5 * TILE, 10.4 * TILE), collected: false, phase: 2.80 });

                checkpoints.push(Checkpoint { pos: vec2(32.5 * TILE, 16.0 * TILE), spawn_pos: vec2(32.5 * TILE, 16.0 * TILE - 24.0), lit: false });
                checkpoints.push(Checkpoint { pos: vec2(61.5 * TILE, 15.0 * TILE), spawn_pos: vec2(61.5 * TILE, 15.0 * TILE - 24.0), lit: false });

                for &bx in &[7.0, 21.0, 34.0, 62.0, 76.0, 94.0] {
                    let by = if bx < 20.0 { 16.0 } else if bx < 24.0 { 17.0 } else if bx < 48.0 { 16.0 } else { 15.0 };
                    braziers.push(vec2(bx * TILE, by * TILE));
                }

                let bell = Some(IronBell { rect: Rect::new(68.0 * TILE, 7.2 * TILE, 26.0, 30.0), anchor_y: 2.0 * TILE, rung: false, sway_timer: 0.0 });
                let gate = Some(Rect::new((w - 6) as f32 * TILE, 11.5 * TILE, 26.0, 56.0));
                (m, bell, gate, vec2(4.5 * TILE, 16.0 * TILE - 24.0))
            }

            // ================================================================
            // 1-2: THE WEEPING CISTERN — Flooded Aqueduct, Swimmable Water, Ferries & Spitters
            // ================================================================
            1 => {
                let (w, h) = (114usize, 24usize);
                let mut m = Map::new(w, h);
                m.fill(0, 0, w, 2, TILE_SOLID);
                m.fill(0, 0, 2, h, TILE_SOLID);
                m.fill(w - 2, 0, w, h, TILE_SOLID);
                m.fill_pillars(14, 2, 16, 15);
                m.fill_pillars(42, 2, 44, 15);
                m.fill_pillars(74, 2, 76, 15);

                // Dry entry dock
                m.fill(2, 15, 16, h, TILE_SOLID);

                // Flooded Cistern Basin #1 (swimmable water x=16..38, water surface y=15.5, floor y=21)
                m.fill(16, 21, 38, h, TILE_SOLID);
                m.fill(24, 16, 29, 17, TILE_SOLID); // stepping stone arch
                water_zones.push(WaterZone {
                    rect: Rect::new(16.0 * TILE, 15.5 * TILE, 22.0 * TILE, 5.5 * TILE),
                    toxic: false,
                });
                // Horizontal stone ferry over Basin #1
                moving_platforms.push(MovingPlatform::new(17.0, 14.5, 31.0, 14.5, 3.5, 1.35, 0.0));

                // Central dry aqueduct pier
                m.fill(38, 15, 54, h, TILE_SOLID);
                m.fill(43, 12, 49, 13, TILE_SOLID);

                // Deep Cistern Basin #2 (x=54..80, water surface y=16, floor y=22, underwater secret shard!)
                m.fill(54, 22, 80, h, TILE_SOLID);
                m.fill(64, 15, 70, 16, TILE_SOLID); // island altar
                water_zones.push(WaterZone {
                    rect: Rect::new(54.0 * TILE, 16.0 * TILE, 26.0 * TILE, 6.0 * TILE),
                    toxic: false,
                });
                moving_platforms.push(MovingPlatform::new(55.5, 14.0, 61.5, 14.0, 3.0, 1.5, 1.2));
                moving_platforms.push(MovingPlatform::new(71.0, 14.5, 77.0, 12.5, 3.0, 1.4, 2.4));

                // Eastern cistern terrace & shallow reflective pool
                m.fill(80, 14, 94, h, TILE_SOLID);
                m.fill(94, 18, 102, h, TILE_SOLID);
                water_zones.push(WaterZone {
                    rect: Rect::new(94.0 * TILE, 15.2 * TILE, 8.0 * TILE, 2.8 * TILE),
                    toxic: false,
                });
                m.fill(102, 15, w - 2, h, TILE_SOLID);

                // Wet ceiling stalactites
                falling_rocks.push(FallingRock::new(41.0, 2.0));
                falling_rocks.push(FallingRock::new(86.0, 2.0));

                // Enemies: Cistern Spitters + Lantern Wisps + 1 Husk
                enemies.push(Enemy::spawn(EnemyKind::Spitter, 26.0, 16.0, 24.2, 28.8));
                enemies.push(Enemy::spawn(EnemyKind::Sentinel, 44.0, 15.0, 39.0, 52.0));
                enemies.push(Enemy::spawn_wisp(59.0, 10.5));
                enemies.push(Enemy::spawn(EnemyKind::Spitter, 66.5, 15.0, 64.2, 69.8));
                enemies.push(Enemy::spawn_wisp(75.0, 9.5));
                enemies.push(Enemy::spawn(EnemyKind::Spitter, 87.0, 14.0, 81.0, 92.5));

                // Underwater & aerial Soul Shards
                shards.push(SoulShard { pos: vec2(26.5 * TILE, 19.5 * TILE), collected: false, phase: 3.50 }); // sunken treasure!
                shards.push(SoulShard { pos: vec2(46.0 * TILE, 10.6 * TILE), collected: false, phase: 4.20 });
                shards.push(SoulShard { pos: vec2(67.0 * TILE, 20.5 * TILE), collected: false, phase: 4.90 }); // deep underwater shard!
                shards.push(SoulShard { pos: vec2(98.0 * TILE, 13.5 * TILE), collected: false, phase: 5.60 });

                checkpoints.push(Checkpoint { pos: vec2(40.0 * TILE, 15.0 * TILE), spawn_pos: vec2(40.0 * TILE, 15.0 * TILE - 24.0), lit: false });
                checkpoints.push(Checkpoint { pos: vec2(82.0 * TILE, 14.0 * TILE), spawn_pos: vec2(82.0 * TILE, 14.0 * TILE - 24.0), lit: false });

                for &bx in &[6.0, 39.0, 52.0, 81.0, 104.0] {
                    let by = if bx >= 80.0 && bx < 95.0 { 14.0 } else { 15.0 };
                    braziers.push(vec2(bx * TILE, by * TILE));
                }

                let bell = Some(IronBell { rect: Rect::new(66.5 * TILE, 9.2 * TILE, 26.0, 30.0), anchor_y: 2.0 * TILE, rung: false, sway_timer: 0.0 });
                let gate = Some(Rect::new((w - 6) as f32 * TILE, 11.5 * TILE, 26.0, 56.0));
                (m, bell, gate, vec2(4.5 * TILE, 15.0 * TILE - 24.0))
            }

            // ================================================================
            // 1-3: THE SHATTERED NAVE — Grand Cathedral, Swinging Pendulums & Gilded Lancers
            // ================================================================
            2 => {
                let (w, h) = (118usize, 24usize);
                let mut m = Map::new(w, h);
                m.fill(0, 0, w, 2, TILE_SOLID);
                m.fill(0, 0, 2, h, TILE_SOLID);
                m.fill(w - 2, 0, w, h, TILE_SOLID);
                m.fill_pillars(18, 2, 20, 17);
                m.fill_pillars(46, 2, 48, 17);
                m.fill_pillars(78, 2, 80, 17);
                m.fill_pillars(102, 2, 104, 17);

                // Long grand cathedral aisles for Lancer charges & pendulum gauntlets
                m.fill(2, 17, 34, h, TILE_SOLID);
                m.fill(22, 13, 28, 14, TILE_SOLID); // elevated rose balcony

                // Broken nave floor with pendulum chasm
                m.fill(34, 21, 44, h, TILE_SOLID);
                m.fill(34, 20, 44, 21, TILE_THORNS);
                crumbles.push(CrumblePlatform::new(36.0, 17.0, 3.0));
                crumbles.push(CrumblePlatform::new(40.5, 16.0, 3.0));

                // Central cathedral hall (long jousting floor!)
                m.fill(44, 16, 76, h, TILE_SOLID);
                m.fill(54, 12, 62, 13, TILE_SOLID); // choir loft

                // Second ruined arch gap
                m.fill(76, 21, 84, h, TILE_SOLID);
                m.fill(76, 20, 84, 21, TILE_THORNS);
                m.fill(78, 16, 82, 17, TILE_SOLID);

                // High altar sanctuary
                m.fill(84, 15, w - 2, h, TILE_SOLID);
                m.fill(92, 11, 98, 12, TILE_SOLID);

                // 4 Giant Swinging Gothic Pendulum Scythes!
                pendulums.push(PendulumTrap::new(26.0, 2.0, 11.2, 0.72, 1.9, 0.0));
                pendulums.push(PendulumTrap::new(39.0, 2.0, 11.8, 0.68, 2.1, 1.5));
                pendulums.push(PendulumTrap::new(66.0, 2.0, 10.6, 0.74, 2.0, 0.8));
                pendulums.push(PendulumTrap::new(90.0, 2.0, 10.0, 0.70, 2.25, 2.3));

                // Enemies: Gilded Choir-Lancers & Iron Bell-Wardens!
                enemies.push(Enemy::spawn(EnemyKind::Lancer, 24.0, 17.0, 14.0, 33.0));
                enemies.push(Enemy::spawn(EnemyKind::Warden, 51.0, 16.0, 45.0, 59.0));
                enemies.push(Enemy::spawn(EnemyKind::Lancer, 68.0, 16.0, 56.0, 75.0));
                enemies.push(Enemy::spawn(EnemyKind::Lancer, 95.0, 15.0, 85.0, 106.0));
                enemies.push(Enemy::spawn(EnemyKind::Warden, 105.0, 15.0, 98.0, 110.0));

                shards.push(SoulShard { pos: vec2(25.0 * TILE, 11.5 * TILE), collected: false, phase: 6.30 });
                shards.push(SoulShard { pos: vec2(58.0 * TILE, 10.5 * TILE), collected: false, phase: 7.00 });
                shards.push(SoulShard { pos: vec2(80.0 * TILE, 14.5 * TILE), collected: false, phase: 7.70 });
                shards.push(SoulShard { pos: vec2(95.0 * TILE, 9.5 * TILE), collected: false, phase: 8.40 });

                checkpoints.push(Checkpoint { pos: vec2(45.5 * TILE, 16.0 * TILE), spawn_pos: vec2(45.5 * TILE, 16.0 * TILE - 24.0), lit: false });
                checkpoints.push(Checkpoint { pos: vec2(85.5 * TILE, 15.0 * TILE), spawn_pos: vec2(85.5 * TILE, 15.0 * TILE - 24.0), lit: false });

                for &bx in &[8.0, 32.0, 47.0, 73.0, 86.0, 109.0] {
                    let by = if bx < 34.0 { 17.0 } else if bx < 76.0 { 16.0 } else { 15.0 };
                    braziers.push(vec2(bx * TILE, by * TILE));
                }

                let bell = Some(IronBell { rect: Rect::new(57.0 * TILE, 7.0 * TILE, 26.0, 30.0), anchor_y: 2.0 * TILE, rung: false, sway_timer: 0.0 });
                let gate = Some(Rect::new((w - 6) as f32 * TILE, 11.5 * TILE, 26.0, 56.0));
                (m, bell, gate, vec2(4.5 * TILE, 17.0 * TILE - 24.0))
            }

            // ================================================================
            // 1-4: THE THORNED CATACOMBS — Toxic Mire, Timed Spikes, Spore Vents, Stalkers & Spitters
            // ================================================================
            3 => {
                let (w, h) = (116usize, 24usize);
                let mut m = Map::new(w, h);
                m.fill(0, 0, w, 2, TILE_SOLID);
                m.fill(0, 0, 2, h, TILE_SOLID);
                m.fill(w - 2, 0, w, h, TILE_SOLID);
                m.fill_pillars(16, 2, 18, 17);
                m.fill_pillars(54, 2, 56, 16);
                m.fill_pillars(86, 2, 88, 16);

                // Tight ossuary corridor with retractable floor spikes
                m.fill(2, 17, 26, h, TILE_SOLID);
                timed_spikes.push(TimedSpike::new(13.0, 17.0, 3.0, 2.8, 1.1, 0.0));
                timed_spikes.push(TimedSpike::new(20.0, 17.0, 3.0, 2.8, 1.1, 1.4));

                // Bubbling Toxic Crimson Mire #1 (x=26..42) crossed via crumbling bone slabs
                m.fill(26, 21, 42, h, TILE_SOLID);
                water_zones.push(WaterZone {
                    rect: Rect::new(26.0 * TILE, 17.6 * TILE, 16.0 * TILE, 3.4 * TILE),
                    toxic: true,
                });
                crumbles.push(CrumblePlatform::new(28.0, 16.0, 3.0));
                m.fill(33, 15, 36, 16, TILE_SOLID);
                crumbles.push(CrumblePlatform::new(38.0, 16.0, 3.0));

                // Spore Crypt (x=42..68) with floor spore vents & secret wall
                m.fill(42, 16, 68, h, TILE_SOLID);
                m.fill(48, 12, 58, 13, TILE_SOLID);
                spore_vents.push(SporeVent::new(47.0, 16.0, 3.6, 3.2, 1.2, 0.0, Color::new(0.95, 0.22, 0.44, 1.0)));
                spore_vents.push(SporeVent::new(56.0, 16.0, 3.6, 3.2, 1.2, 1.6, Color::new(0.95, 0.22, 0.44, 1.0)));
                timed_spikes.push(TimedSpike::new(62.0, 16.0, 3.0, 2.6, 1.05, 0.6));

                // Toxic Mire #2 (x=68..82) with high bone arches
                m.fill(68, 21, 82, h, TILE_SOLID);
                water_zones.push(WaterZone {
                    rect: Rect::new(68.0 * TILE, 17.6 * TILE, 14.0 * TILE, 3.4 * TILE),
                    toxic: true,
                });
                m.fill(71, 15, 74, 16, TILE_SOLID);
                m.fill(77, 14, 80, 15, TILE_SOLID);

                // Final catacomb chamber
                m.fill(82, 16, w - 2, h, TILE_SOLID);
                timed_spikes.push(TimedSpike::new(88.0, 16.0, 3.0, 2.7, 1.1, 0.4));
                spore_vents.push(SporeVent::new(97.0, 16.0, 4.0, 3.0, 1.15, 1.0, Color::new(0.95, 0.22, 0.44, 1.0)));
                timed_spikes.push(TimedSpike::new(102.0, 16.0, 3.0, 2.7, 1.1, 1.8));

                // Secret bone alcove
                m.fill(42, 9, 49, 10, TILE_SOLID);
                walls.push(BreakableWall::new(48.0, 6.0, 1.0, 3.0));
                shards.push(SoulShard { pos: vec2(44.5 * TILE, 7.8 * TILE), collected: false, phase: 9.10 });

                // Ceiling bone stalactites
                falling_rocks.push(FallingRock::new(18.0, 2.0));
                falling_rocks.push(FallingRock::new(60.0, 2.0));
                falling_rocks.push(FallingRock::new(93.0, 2.0));

                // Enemies: Bramble Stalkers + Cistern Spitters!
                enemies.push(Enemy::spawn(EnemyKind::Stalker, 17.0, 17.0, 9.0, 24.0));
                enemies.push(Enemy::spawn(EnemyKind::Spitter, 34.0, 15.0, 33.2, 35.8));
                enemies.push(Enemy::spawn(EnemyKind::Stalker, 52.0, 16.0, 44.0, 65.0));
                enemies.push(Enemy::spawn(EnemyKind::Spitter, 78.0, 14.0, 77.2, 79.8));
                enemies.push(Enemy::spawn(EnemyKind::Stalker, 94.0, 16.0, 84.0, 106.0));

                shards.push(SoulShard { pos: vec2(34.5 * TILE, 13.0 * TILE), collected: false, phase: 9.80 });
                shards.push(SoulShard { pos: vec2(53.0 * TILE, 10.6 * TILE), collected: false, phase: 10.50 });
                shards.push(SoulShard { pos: vec2(78.5 * TILE, 12.4 * TILE), collected: false, phase: 11.20 });

                checkpoints.push(Checkpoint { pos: vec2(43.5 * TILE, 16.0 * TILE), spawn_pos: vec2(43.5 * TILE, 16.0 * TILE - 24.0), lit: false });
                checkpoints.push(Checkpoint { pos: vec2(83.5 * TILE, 16.0 * TILE), spawn_pos: vec2(83.5 * TILE, 16.0 * TILE - 24.0), lit: false });

                for &bx in &[6.0, 44.0, 66.0, 84.0, 108.0] {
                    let by = if bx < 26.0 { 17.0 } else { 16.0 };
                    braziers.push(vec2(bx * TILE, by * TILE));
                }

                let bell = Some(IronBell { rect: Rect::new(53.0 * TILE, 6.8 * TILE, 26.0, 30.0), anchor_y: 2.0 * TILE, rung: false, sway_timer: 0.0 });
                let gate = Some(Rect::new((w - 6) as f32 * TILE, 12.5 * TILE, 26.0, 56.0));
                (m, bell, gate, vec2(4.5 * TILE, 17.0 * TILE - 24.0))
            }

            // ================================================================
            // 1-5: THE HANGING BRIDGES — Abyssal Chasm, Chain Lifts, Pendulums & Aerial Wisps
            // ================================================================
            4 => {
                let (w, h) = (120usize, 25usize);
                let mut m = Map::new(w, h);
                m.fill(0, 0, w, 2, TILE_SOLID);
                m.fill(0, 0, 2, h, TILE_SOLID);
                m.fill(w - 2, 0, w, h, TILE_SOLID);

                // Starting cliff tower
                m.fill(2, 16, 14, h, TILE_SOLID);

                // First abyssal chasm (x=14..38) with chain ferry + vertical lift
                moving_platforms.push(MovingPlatform::new(15.5, 16.0, 24.5, 16.0, 3.5, 1.4, 0.0));
                m.fill(29, 15, 34, 17, TILE_SOLID); // hanging stone pier
                moving_platforms.push(MovingPlatform::new(35.0, 16.0, 35.0, 11.0, 3.0, 1.55, 0.8)); // vertical elevator!

                // High bridge tower (x=39..56)
                m.fill(39, 12, 56, h, TILE_SOLID);

                // Central storm chasm (x=56..86) with crumbling planks, chain lifts & swinging scythes!
                crumbles.push(CrumblePlatform::new(58.0, 13.0, 3.0));
                moving_platforms.push(MovingPlatform::new(62.5, 13.5, 70.5, 11.5, 3.5, 1.35, 1.1));
                m.fill(74, 13, 81, 15, TILE_SOLID); // mid-chasm bell tower
                moving_platforms.push(MovingPlatform::new(82.5, 14.0, 91.5, 14.0, 3.5, 1.45, 2.2));

                // Eastern cliff fortress (x=96..118)
                m.fill(96, 15, w - 2, h, TILE_SOLID);
                m.fill(102, 11, 108, 12, TILE_SOLID);

                // 3 Swinging storm pendulums over the chasm!
                pendulums.push(PendulumTrap::new(26.0, 2.0, 10.0, 0.65, 1.85, 0.5));
                pendulums.push(PendulumTrap::new(66.5, 2.0, 8.8, 0.72, 2.05, 1.7));
                pendulums.push(PendulumTrap::new(88.0, 2.0, 9.6, 0.68, 1.95, 2.8));

                // Enemies: Lantern Wisps + Bramble Stalkers + Gilded Lancer
                enemies.push(Enemy::spawn_wisp(22.0, 10.5));
                enemies.push(Enemy::spawn(EnemyKind::Stalker, 46.0, 12.0, 40.0, 54.0));
                enemies.push(Enemy::spawn_wisp(63.0, 8.0));
                enemies.push(Enemy::spawn_wisp(86.0, 9.0));
                enemies.push(Enemy::spawn(EnemyKind::Lancer, 104.0, 15.0, 97.0, 112.0));

                shards.push(SoulShard { pos: vec2(31.5 * TILE, 13.2 * TILE), collected: false, phase: 11.90 });
                shards.push(SoulShard { pos: vec2(48.0 * TILE, 10.2 * TILE), collected: false, phase: 12.60 });
                shards.push(SoulShard { pos: vec2(77.5 * TILE, 11.2 * TILE), collected: false, phase: 13.30 });
                shards.push(SoulShard { pos: vec2(105.0 * TILE, 9.5 * TILE), collected: false, phase: 14.00 });

                checkpoints.push(Checkpoint { pos: vec2(41.0 * TILE, 12.0 * TILE), spawn_pos: vec2(41.0 * TILE, 12.0 * TILE - 24.0), lit: false });
                checkpoints.push(Checkpoint { pos: vec2(97.5 * TILE, 15.0 * TILE), spawn_pos: vec2(97.5 * TILE, 15.0 * TILE - 24.0), lit: false });

                for &bx in &[6.0, 40.0, 54.0, 77.0, 98.0, 111.0] {
                    let by = if bx >= 39.0 && bx <= 56.0 { 12.0 } else if bx == 77.0 { 13.0 } else if bx < 14.0 { 16.0 } else { 15.0 };
                    braziers.push(vec2(bx * TILE, by * TILE));
                }

                let bell = Some(IronBell { rect: Rect::new(76.5 * TILE, 7.2 * TILE, 26.0, 30.0), anchor_y: 2.0 * TILE, rung: false, sway_timer: 0.0 });
                let gate = Some(Rect::new((w - 6) as f32 * TILE, 11.5 * TILE, 26.0, 56.0));
                (m, bell, gate, vec2(4.5 * TILE, 16.0 * TILE - 24.0))
            }

            // ================================================================
            // 1-6: THE CHOIR'S REST — Final Sanctuary Gauntlet (Reflection Pools, Vents, Spikes, Elites)
            // ================================================================
            _ => {
                let (w, h) = (122usize, 24usize);
                let mut m = Map::new(w, h);
                m.fill(0, 0, w, 2, TILE_SOLID);
                m.fill(0, 0, 2, h, TILE_SOLID);
                m.fill(w - 2, 0, w, h, TILE_SOLID);
                m.fill_pillars(14, 2, 16, 16);
                m.fill_pillars(46, 2, 48, 16);
                m.fill_pillars(82, 2, 84, 16);
                m.fill_pillars(108, 2, 110, 16);

                // Entry sanctuary & first moonlit reflection pool
                m.fill(2, 16, 18, h, TILE_SOLID);
                m.fill(18, 20, 34, h, TILE_SOLID);
                water_zones.push(WaterZone {
                    rect: Rect::new(18.0 * TILE, 16.4 * TILE, 16.0 * TILE, 3.6 * TILE),
                    toxic: false,
                });
                moving_platforms.push(MovingPlatform::new(19.5, 14.5, 29.5, 14.5, 3.5, 1.5, 0.0));

                // Choir organ hall with soul-fire vents & timed floor spikes
                m.fill(34, 16, 64, h, TILE_SOLID);
                m.fill(44, 12, 54, 13, TILE_SOLID);
                spore_vents.push(SporeVent::new(40.0, 16.0, 4.0, 3.0, 1.15, 0.0, Color::new(0.76, 0.36, 1.0, 1.0)));
                timed_spikes.push(TimedSpike::new(47.0, 16.0, 3.0, 2.6, 1.05, 0.5));
                spore_vents.push(SporeVent::new(56.0, 16.0, 4.0, 3.0, 1.15, 1.5, Color::new(0.76, 0.36, 1.0, 1.0)));

                // Second reflection basin with vertical altar lift & pendulum
                m.fill(64, 20, 82, h, TILE_SOLID);
                water_zones.push(WaterZone {
                    rect: Rect::new(64.0 * TILE, 16.4 * TILE, 18.0 * TILE, 3.6 * TILE),
                    toxic: false,
                });
                moving_platforms.push(MovingPlatform::new(67.0, 15.5, 67.0, 11.0, 3.5, 1.5, 0.9));
                m.fill(73, 13, 79, 14, TILE_SOLID);

                // Final Choir Gauntlet before the Belfry Gate
                m.fill(82, 15, w - 2, h, TILE_SOLID);
                timed_spikes.push(TimedSpike::new(88.0, 15.0, 3.0, 2.5, 1.0, 0.2));
                spore_vents.push(SporeVent::new(98.0, 15.0, 4.0, 2.9, 1.1, 1.2, Color::new(0.76, 0.36, 1.0, 1.0)));
                timed_spikes.push(TimedSpike::new(104.0, 15.0, 3.0, 2.5, 1.0, 1.4));

                // 2 Sanctuary pendulums
                pendulums.push(PendulumTrap::new(26.0, 2.0, 10.5, 0.68, 2.0, 0.4));
                pendulums.push(PendulumTrap::new(76.0, 2.0, 9.2, 0.65, 2.15, 1.9));

                // Elite enemy mix: Lancer + Warden + Wisp + Stalker!
                enemies.push(Enemy::spawn_wisp(25.0, 10.0));
                enemies.push(Enemy::spawn(EnemyKind::Warden, 43.0, 16.0, 36.0, 50.0));
                enemies.push(Enemy::spawn(EnemyKind::Lancer, 58.0, 16.0, 48.0, 63.0));
                enemies.push(Enemy::spawn_wisp(74.0, 8.5));
                enemies.push(Enemy::spawn(EnemyKind::Stalker, 93.0, 15.0, 84.0, 102.0));
                enemies.push(Enemy::spawn(EnemyKind::Lancer, 107.0, 15.0, 96.0, 113.0));

                shards.push(SoulShard { pos: vec2(26.0 * TILE, 18.8 * TILE), collected: false, phase: 14.70 });
                shards.push(SoulShard { pos: vec2(49.0 * TILE, 10.4 * TILE), collected: false, phase: 15.40 });
                shards.push(SoulShard { pos: vec2(76.0 * TILE, 11.4 * TILE), collected: false, phase: 16.10 });
                shards.push(SoulShard { pos: vec2(96.0 * TILE, 11.5 * TILE), collected: false, phase: 16.80 });

                checkpoints.push(Checkpoint { pos: vec2(35.5 * TILE, 16.0 * TILE), spawn_pos: vec2(35.5 * TILE, 16.0 * TILE - 24.0), lit: false });
                checkpoints.push(Checkpoint { pos: vec2(83.5 * TILE, 15.0 * TILE), spawn_pos: vec2(83.5 * TILE, 15.0 * TILE - 24.0), lit: false });

                for &bx in &[6.0, 36.0, 62.0, 84.0, 113.0] {
                    let by = if bx >= 82.0 { 15.0 } else { 16.0 };
                    braziers.push(vec2(bx * TILE, by * TILE));
                }

                let bell = Some(IronBell { rect: Rect::new(48.0 * TILE, 6.8 * TILE, 26.0, 30.0), anchor_y: 2.0 * TILE, rung: false, sway_timer: 0.0 });
                let gate = Some(Rect::new((w - 6) as f32 * TILE, 11.5 * TILE, 26.0, 56.0));
                (m, bell, gate, vec2(4.5 * TILE, 16.0 * TILE - 24.0))
            }
        };

        Self {
            index: idx,
            code,
            name,
            next_tease,
            tint,
            theme,
            map,
            enemies,
            boss: None,
            shards,
            checkpoints,
            crumbles,
            walls,
            water_zones,
            moving_platforms,
            pendulums,
            timed_spikes,
            falling_rocks,
            spore_vents,
            bell,
            braziers,
            waves: Vec::new(),
            bolts: Vec::new(),
            orbs: Vec::new(),
            shockwaves: Vec::new(),
            particles: Vec::new(),
            exit_gate,
            gate_unlocked: false,
            spawn_pos,
            banner_title: code,
            banner_sub: name,
            banner_timer: 3.4,
            dialogue,
            dialogue_idx: 0,
            dialogue_grace: 0.25,
            victory_dialogue_played: false,
            enemies_slain: 0,
            shards_collected: 0,
            clear_time: 0.0,
            hit_stop: 0.0,
            shake: 0.0,
        }
    }

    fn build_boss_level() -> Self {
        let (code, name, next_tease, tint) = level_meta(6);
        let theme = biome_theme(6);
        let w = 46usize;
        let h = 22usize;
        let mut map = Map::new(w, h);

        map.fill(0, 0, w, 2, TILE_SOLID);
        map.fill(0, 0, 2, h, TILE_SOLID);
        map.fill(w - 2, 0, w, h, TILE_SOLID);
        map.fill(0, 17, w, h, TILE_SOLID);

        map.fill_pillars(8, 2, 10, 17);
        map.fill_pillars(22, 2, 24, 17);
        map.fill_pillars(36, 2, 38, 17);

        // Side choir balconies for dodging Vesper's ground shockwaves.
        map.fill(5, 13, 11, 14, TILE_SOLID);
        map.fill(35, 13, 41, 14, TILE_SOLID);

        // Shallow reflective rainwater sheen across the center arena floor!
        let water_zones = vec![WaterZone {
            rect: Rect::new(10.0 * TILE, 16.55 * TILE, 26.0 * TILE, 0.55 * TILE),
            toxic: false,
        }];

        let braziers = vec![
            vec2(5.0 * TILE, 17.0 * TILE),
            vec2(15.0 * TILE, 17.0 * TILE),
            vec2(31.0 * TILE, 17.0 * TILE),
            vec2(41.0 * TILE, 17.0 * TILE),
        ];

        let shards = vec![
            SoulShard { pos: vec2(8.0 * TILE, 11.4 * TILE), collected: false, phase: 17.50 },
            SoulShard { pos: vec2(38.0 * TILE, 11.4 * TILE), collected: false, phase: 18.20 },
        ];

        let boss = Boss::new(17.0, 4.0, (w - 5) as f32);

        Self {
            index: 6,
            code,
            name,
            next_tease,
            tint,
            theme,
            map,
            enemies: Vec::new(),
            boss: Some(boss),
            shards,
            checkpoints: Vec::new(),
            crumbles: Vec::new(),
            walls: Vec::new(),
            water_zones,
            moving_platforms: Vec::new(),
            pendulums: Vec::new(),
            timed_spikes: Vec::new(),
            falling_rocks: Vec::new(),
            spore_vents: Vec::new(),
            bell: None,
            braziers,
            waves: Vec::new(),
            bolts: Vec::new(),
            orbs: Vec::new(),
            shockwaves: Vec::new(),
            particles: Vec::new(),
            exit_gate: None,
            gate_unlocked: false,
            spawn_pos: vec2(5.0 * TILE, 17.0 * TILE - 24.0),
            banner_title: code,
            banner_sub: name,
            banner_timer: 3.6,
            dialogue: intro_dialogue(6),
            dialogue_idx: 0,
            dialogue_grace: 0.25,
            victory_dialogue_played: false,
            enemies_slain: 0,
            shards_collected: 0,
            clear_time: 0.0,
            hit_stop: 0.0,
            shake: 0.0,
        }
    }

    fn in_dialogue(&self) -> bool {
        self.dialogue_idx < self.dialogue.len()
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
    shoot_cooldown: f32,
    combo_step: u8,
    combo_window: f32,
    pogo_used: bool,
    anim_time: f32,
    run_phase: f32,
    land_timer: f32,
    dash_timer: f32,
    dash_cooldown: f32,
    flip_timer: f32,
    in_water: bool,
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
            soul: 30.0,
            invuln: 0.6,
            attack_active: 0.0,
            attack_cooldown: 0.0,
            shoot_cooldown: 0.0,
            combo_step: 0,
            combo_window: 0.0,
            pogo_used: false,
            anim_time: 0.0,
            run_phase: 0.0,
            land_timer: 0.0,
            dash_timer: 0.0,
            dash_cooldown: 0.0,
            flip_timer: 0.0,
            in_water: false,
        }
    }

    fn collides(
        &self,
        map: &Map,
        crumbles: &[CrumblePlatform],
        walls: &[BreakableWall],
        moving: &[MovingPlatform],
    ) -> bool {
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
        for mp in moving {
            if overlaps(p_rect, mp.rect) {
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
        moving: &[MovingPlatform],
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

            if self.collides(map, crumbles, walls, moving) {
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

    /// Returns (fired_soul_wave, fired_ranged_bolt, bolt_empowered, water_splash).
    fn update(
        &mut self,
        map: &Map,
        crumbles: &[CrumblePlatform],
        walls: &[BreakableWall],
        moving: &[MovingPlatform],
        water_zones: &[WaterZone],
        spawn_pos: Vec2,
        dir: f32,
        jump_pressed: bool,
        jump_held: bool,
        attack_pressed: bool,
        shoot_pressed: bool,
    ) -> (bool, bool, bool, bool) {
        let was_airborne = !self.on_ground;
        let vy_in = self.vel.y;
        let mut fired_wave = false;
        let mut fired_bolt = false;
        let mut bolt_empowered = false;

        self.invuln = (self.invuln - DT).max(0.0);
        self.dash_timer = (self.dash_timer - DT).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - DT).max(0.0);
        self.flip_timer = (self.flip_timer - DT).max(0.0);
        self.attack_active = (self.attack_active - DT).max(0.0);
        self.attack_cooldown = (self.attack_cooldown - DT).max(0.0);
        self.shoot_cooldown = (self.shoot_cooldown - DT).max(0.0);
        self.combo_window = (self.combo_window - DT).max(0.0);
        if self.combo_window <= 0.0 {
            self.combo_step = 0;
        }

        if attack_pressed && self.attack_cooldown <= 0.0 {
            self.attack_active = 0.18;
            self.attack_cooldown = ATTACK_TIME;
            self.pogo_used = false;
            self.combo_step = (self.combo_step % 3) + 1;
            self.combo_window = 0.65;
            if self.soul >= 100.0 {
                self.soul = 0.0;
                fired_wave = true;
            }
        }

        if shoot_pressed && self.shoot_cooldown <= 0.0 {
            self.shoot_cooldown = 0.36;
            fired_bolt = true;
            if self.soul >= 30.0 {
                self.soul -= 30.0;
                bolt_empowered = true;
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

        // Detect swimmable water overlap (exclude shallow decorative puddles < 14px tall).
        let was_in_water = self.in_water;
        let p_rect_now = Rect::new(self.pos.x, self.pos.y + 4.0, self.size.x, self.size.y - 4.0);
        self.in_water = water_zones
            .iter()
            .any(|wz| !wz.toxic && wz.rect.h >= 14.0 && overlaps(p_rect_now, wz.rect));
        let water_splash = self.in_water != was_in_water;

        if self.dash_timer <= 0.0 && self.buffer > 0.0 && (self.coyote > 0.0 || self.in_water) {
            self.vel.y = if self.in_water { JUMP_FORCE * 0.72 } else { JUMP_FORCE };
            self.buffer = 0.0;
            self.coyote = 0.0;
            self.on_ground = false;
        }

        if self.dash_timer <= 0.0 && !jump_held && self.vel.y < -200.0 {
            self.vel.y = -200.0;
        }

        if self.dash_timer <= 0.0 {
            if self.in_water {
                self.vel.y = (self.vel.y + GRAVITY * 0.40 * DT).min(115.0);
                self.vel.x = self.vel.x.clamp(-MAX_SPEED * 0.76, MAX_SPEED * 0.76);
            } else {
                self.vel.y = (self.vel.y + GRAVITY * DT).min(MAX_FALL);
            }
        }

        self.on_ground = false;
        self.move_axis(map, crumbles, walls, moving, self.vel.y * DT, false);
        self.move_axis(map, crumbles, walls, moving, self.vel.x * DT, true);

        self.pos.y += 1.0;
        if self.collides(map, crumbles, walls, moving) {
            self.on_ground = true;
        }
        self.pos.y -= 1.0;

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

        (fired_wave, fired_bolt, bolt_empowered, water_splash)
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
    anim_phase: f32,
    alive: bool,
}

impl Enemy {
    fn spawn(kind: EnemyKind, tile_x: f32, floor_tile_y: f32, min_tile_x: f32, max_tile_x: f32) -> Self {
        let (size, max_health) = match kind {
            EnemyKind::Sentinel => (vec2(22.0, 20.0), 3),
            EnemyKind::Stalker => (vec2(18.0, 22.0), 3),
            EnemyKind::Warden => (vec2(24.0, 30.0), 5),
            EnemyKind::Wisp => (vec2(18.0, 20.0), 2),
            EnemyKind::Spitter => (vec2(22.0, 22.0), 3),
            EnemyKind::Lancer => (vec2(20.0, 30.0), 5),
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
            anim_phase: tile_x * 0.37,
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
            anim_phase: tile_x * 0.41,
            alive: true,
        }
    }

    fn weapon_reach(&self) -> f32 {
        match self.kind {
            EnemyKind::Sentinel => 28.0,
            EnemyKind::Stalker => 24.0,
            EnemyKind::Warden => 38.0,
            EnemyKind::Wisp => 0.0,
            EnemyKind::Spitter => 0.0,
            EnemyKind::Lancer => 44.0,
        }
    }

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
            self.anim_phase += DT * 2.4;
            self.pos.x = self.home.x + (self.anim_phase * 0.65).sin() * 26.0;
            self.pos.y = self.home.y + self.anim_phase.sin() * 9.0;
            self.facing = if dx >= 0.0 { 1.0 } else { -1.0 };

            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 245.0 {
                if self.attack_windup > 0.0 && self.attack_windup - DT <= 0.0 {
                    let dir = vec2(dx, dy).normalize_or_zero();
                    orbs.push(EnemyOrb {
                        pos: self.pos + self.size * 0.5,
                        vel: dir * 118.0,
                        life: 2.6,
                        radius: 4.5,
                        gravity: 0.0,
                        color: PURPLE,
                    });
                }
                if self.attack_timer <= 0.0 && self.attack_windup <= 0.0 {
                    self.attack_windup = 0.48;
                    self.attack_timer = 2.55;
                }
            }
            return;
        }

        // Cistern Spitter: holds ledge, lobs arcing cyan venom blobs!
        if self.kind == EnemyKind::Spitter {
            self.anim_phase += DT * 3.0;
            if dx.abs() < 260.0 && dy.abs() < 120.0 {
                self.facing = if dx >= 0.0 { 1.0 } else { -1.0 };
                if self.attack_windup > 0.0 && self.attack_windup - DT <= 0.0 {
                    let vx = (dx * 0.95).clamp(-165.0, 165.0);
                    let vy = (-185.0 + (dy * 0.45).clamp(-65.0, 45.0)).min(-115.0);
                    orbs.push(EnemyOrb {
                        pos: vec2(self.pos.x + self.size.x * 0.5 + self.facing * 8.0, self.pos.y + 7.0),
                        vel: vec2(vx, vy),
                        life: 2.6,
                        radius: 5.0,
                        gravity: 340.0,
                        color: CYAN_SOUL,
                    });
                }
                if self.attack_timer <= 0.0 && self.attack_windup <= 0.0 {
                    self.attack_windup = 0.45;
                    self.attack_timer = 2.15;
                }
            } else {
                self.pos.x += self.patrol_dir * 16.0 * DT;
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
            return;
        }

        let (aggro_x, chase_speed, patrol_speed, attack_dist, windup, cooldown) = match self.kind {
            EnemyKind::Sentinel => (150.0, 52.0, 32.0, 34.0, 0.30, 1.05),
            EnemyKind::Stalker => (175.0, 80.0, 44.0, 68.0, 0.24, 1.02),
            EnemyKind::Warden => (175.0, 42.0, 24.0, 42.0, 0.36, 1.22),
            EnemyKind::Lancer => (205.0, 58.0, 34.0, 130.0, 0.38, 1.65),
            EnemyKind::Wisp | EnemyKind::Spitter => (0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        };

        let old_x = self.pos.x;

        if self.lunge_timer > 0.0 {
            let speed = if self.kind == EnemyKind::Lancer { 235.0 } else { 185.0 };
            self.pos.x += self.facing * speed * DT;
            self.pos.x = self.pos.x.clamp(self.min_x, self.max_x.max(self.min_x));
            self.anim_phase += DT * 16.0;
            return;
        }

        if dx.abs() < aggro_x && dy.abs() < 60.0 {
            if self.attack_windup <= 0.0 {
                self.facing = if dx >= 0.0 { 1.0 } else { -1.0 };
            }

            if (self.kind == EnemyKind::Stalker || self.kind == EnemyKind::Lancer)
                && self.attack_windup > 0.0
                && self.attack_windup - DT <= 0.0
            {
                self.lunge_timer = if self.kind == EnemyKind::Lancer { 0.34 } else { 0.16 };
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
        let moved = (self.pos.x - old_x).abs();
        self.anim_phase += DT * (2.5 + moved * 12.0);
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
        self.hurt_timer = 0.22;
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
            EnemyKind::Lancer => {
                self.lunge_timer > 0.0
                    || (self.attack_timer > 1.05 && self.attack_timer < 1.28 && self.attack_windup <= 0.0)
            }
            EnemyKind::Wisp | EnemyKind::Spitter => false,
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
// Screen-space UI & Character Portrait Dialogue System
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
    Rect::new(220.0, y, 200.0, 32.0)
}

fn stage_prev_rect() -> Rect {
    Rect::new(172.0, BTN_STAGE_Y, 40.0, 32.0)
}

fn stage_next_rect() -> Rect {
    Rect::new(428.0, BTN_STAGE_Y, 40.0, 32.0)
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

/// High-resolution gothic character portrait drawn inside the dialogue overlay.
fn draw_character_portrait(
    ui: &Ui,
    speaker: Speaker,
    hero_single: Option<&Texture2D>,
    hero_sheet: Option<&Texture2D>,
    assets: &GameAssets,
    time: f32,
) {
    let p = ui.pt(40.0, 140.0);
    let pw = 118.0 * ui.s;
    let ph = 152.0 * ui.s;

    // Ornate double gothic frame with soft outer glow.
    draw_rectangle(p.x - 4.0 * ui.s, p.y - 4.0 * ui.s, pw + 8.0 * ui.s, ph + 8.0 * ui.s, Color::new(0.01, 0.01, 0.03, 0.90));
    draw_rectangle(p.x, p.y, pw, ph, Color::new(0.05, 0.035, 0.10, 0.96));

    let border_col = match speaker {
        Speaker::Hero => Color::new(0.86, 0.84, 0.96, 1.0),
        Speaker::Mara => CYAN_SOUL,
        Speaker::Vesper => PURPLE,
    };

    let bob = (time * 2.2).sin() * 2.0 * ui.s;
    match speaker {
        Speaker::Mara => {
            if let Some(tex) = &assets.portrait_mara {
                draw_texture_ex(
                    tex,
                    p.x + 3.0 * ui.s,
                    p.y + 3.0 * ui.s,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(pw - 6.0 * ui.s, ph - 6.0 * ui.s)),
                        ..Default::default()
                    },
                );
            }
        }
        Speaker::Vesper => {
            if let Some(tex) = &assets.portrait_vesper {
                draw_texture_ex(
                    tex,
                    p.x + 3.0 * ui.s,
                    p.y + 3.0 * ui.s,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(pw - 6.0 * ui.s, ph - 6.0 * ui.s)),
                        ..Default::default()
                    },
                );
            }
        }
        Speaker::Hero => {
            // Subtle violet aura behind the Vessel portrait.
            let cx = p.x + pw * 0.5;
            let cy = p.y + ph * 0.52;
            draw_circle(cx, cy, pw * 0.44, Color::new(0.45, 0.25, 0.85, 0.22));
            if let Some(sheet) = hero_sheet {
                let sw = HERO_CELL_W;
                let sh = HERO_CELL_H;
                let dw = 152.0 * ui.s;
                let dh = dw * (sh / sw);
                draw_texture_ex(
                    sheet,
                    cx - dw * 0.5,
                    p.y + ph - dh * 0.86 + bob,
                    WHITE,
                    DrawTextureParams {
                        source: Some(Rect::new(0.0, 0.0, sw, sh)),
                        dest_size: Some(vec2(dw, dh)),
                        ..Default::default()
                    },
                );
            } else if let Some(tex) = hero_single {
                draw_texture_ex(
                    tex,
                    p.x + 6.0 * ui.s,
                    p.y + 18.0 * ui.s + bob,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(pw - 12.0 * ui.s, pw - 12.0 * ui.s)),
                        ..Default::default()
                    },
                );
            }
        }
    }

    draw_rectangle_lines(p.x, p.y, pw, ph, ui.line() * 2.0, border_col);
    draw_rectangle_lines(
        p.x + 3.5 * ui.s,
        p.y + 3.5 * ui.s,
        pw - 7.0 * ui.s,
        ph - 7.0 * ui.s,
        ui.line() * 0.9,
        Color::new(border_col.r, border_col.g, border_col.b, 0.45),
    );
}

fn draw_dialogue_overlay(
    ui: &Ui,
    font: Option<&Font>,
    line: &DialogueLine,
    hero_single: Option<&Texture2D>,
    hero_sheet: Option<&Texture2D>,
    assets: &GameAssets,
    time: f32,
) {
    draw_rectangle(0.0, 0.0, ui.sw, ui.sh, Color::new(0.01, 0.006, 0.025, 0.56));

    draw_character_portrait(ui, line.speaker, hero_single, hero_sheet, assets, time);

    let box_p = ui.pt(170.0, 206.0);
    let bw = 424.0 * ui.s;
    let bh = 96.0 * ui.s;
    draw_rectangle(box_p.x, box_p.y, bw, bh, Color::new(0.03, 0.02, 0.06, 0.94));
    draw_rectangle_lines(box_p.x, box_p.y, bw, bh, ui.line() * 1.6, PURPLE);
    draw_rectangle(box_p.x + 5.0 * ui.s, box_p.y + 8.0 * ui.s, 2.5 * ui.s, bh - 16.0 * ui.s, PURPLE);

    ui_text(ui, font, line.name, 184.0, 227.0, 12.5, WHITE, 0.0);
    ui_text(ui, font, line.title, 580.0, 226.0, 8.5, PURPLE, 1.0);
    ui_text(ui, font, line.line1, 184.0, 252.0, 10.0, Color::new(0.92, 0.90, 0.98, 1.0), 0.0);
    ui_text(ui, font, line.line2, 184.0, 270.0, 10.0, ASH, 0.0);

    let pulse = 0.55 + 0.45 * (time * 4.5).sin().abs();
    ui_text(
        ui,
        font,
        "TAP OR PRESS SPACE TO CONTINUE",
        580.0,
        292.0,
        7.8,
        Color::new(0.80, 0.62, 1.0, pulse),
        1.0,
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

fn draw_menu_button_rect(
    ui: &Ui,
    font: Option<&Font>,
    text: &str,
    r: Rect,
    selected: bool,
    enabled: bool,
) {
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
    ui_text_tracked(ui, font, text, r.x + r.w * 0.5, r.y + 21.0, 12.5, 2.2, col);
}

fn draw_menu_button(
    ui: &Ui,
    font: Option<&Font>,
    text: &str,
    y: f32,
    selected: bool,
    enabled: bool,
) {
    draw_menu_button_rect(ui, font, text, menu_rect(y), selected, enabled);
}

fn draw_menu(ui: &Ui, font: Option<&Font>, bg: &Texture2D, time: f32, selected_stage: usize) {
    draw_backdrop(ui, bg, time, 0.70);
    draw_frame(ui);

    let glow = Color::new(0.62, 0.28, 0.95, 0.16);
    for (dx, dy) in [(-1.8f32, 0.0f32), (1.8, 0.0), (0.0, -1.8), (0.0, 1.8)] {
        ui_text_tracked(ui, font, "HOLLOW", 320.0 + dx, 92.0 + dy, 54.0, 12.0, glow);
    }
    ui_text_tracked(
        ui,
        font,
        "HOLLOW",
        320.0,
        92.0,
        54.0,
        12.0,
        Color::new(0.96, 0.94, 1.0, 1.0),
    );
    ui_text_tracked(
        ui,
        font,
        "WORLD 1: SEVEN SEALS OF VESPER",
        320.0,
        118.0,
        9.5,
        2.8,
        PURPLE,
    );
    draw_divider(ui, 320.0, 132.0, 96.0);

    draw_menu_button(ui, font, "PLAY STAGE", BTN_NEW, true, true);

    // Stage selector so the player can jump into any of the 7 stages (1-1 .. 1-7 Boss).
    let (code, name, _, _) = level_meta(selected_stage);
    draw_menu_button_rect(ui, font, "<", stage_prev_rect(), false, true);
    draw_menu_button_rect(ui, font, code, menu_rect(BTN_STAGE_Y), false, true);
    draw_menu_button_rect(ui, font, ">", stage_next_rect(), false, true);
    ui_text(
        ui,
        font,
        name,
        320.0,
        BTN_STAGE_Y + 43.0,
        8.2,
        Color::new(0.76, 0.64, 0.92, 0.92),
        0.5,
    );

    draw_menu_button(ui, font, "CONTROLS", BTN_CTRL, false, true);

    ui_text_tracked(
        ui,
        font,
        "USE < > TO CHOOSE ANY STAGE (1-1 TO 1-7 BOSS)",
        320.0,
        336.0,
        7.8,
        2.2,
        Color::new(0.62, 0.59, 0.70, 0.85),
    );
}

fn draw_controls(ui: &Ui, font: Option<&Font>, bg: &Texture2D, time: f32) {
    draw_backdrop(ui, bg, time, 0.84);
    draw_frame(ui);

    ui_text_tracked(ui, font, "CONTROLS", 320.0, 64.0, 26.0, 8.0, WHITE);
    draw_divider(ui, 320.0, 80.0, 84.0);

    let rows = [
        ("MOVE", "A / D  OR  ARROW KEYS"),
        ("JUMP", "SPACE / Z / UP"),
        ("DASH", "DOUBLE-TAP LEFT / RIGHT"),
        ("FLIP", "DOUBLE-TAP JUMP"),
        ("BLADE", "X / K  (3-HIT COMBO + FULL SOUL WAVE)"),
        ("SHOOT", "C / J / SHOOT BUTTON (SOUL BOLT)"),
        ("POGO", "ATTACK MID-AIR ON FOES OR THORNS"),
        ("PAUSE", "ESC / P  OR  TOP-RIGHT"),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = 108.0 + i as f32 * 21.5;
        ui_text(ui, font, k, 138.0, y, 10.5, PURPLE, 0.0);
        ui_text(ui, font, v, 232.0, y, 10.8, ASH, 0.0);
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

fn draw_level_complete(ui: &Ui, font: Option<&Font>, level: &Level, is_world_victory: bool) {
    draw_rectangle(0.0, 0.0, ui.sw, ui.sh, Color::new(0.015, 0.008, 0.035, 0.88));
    draw_frame(ui);

    let heading = if is_world_victory {
        "WORLD 1 CONQUERED"
    } else {
        "STAGE CLEARED"
    };
    ui_text_tracked(ui, font, heading, 320.0, 76.0, 26.0, 6.0, WHITE);
    ui_text_tracked(
        ui,
        font,
        &format!("{} : {}", level.code, level.name),
        320.0,
        98.0,
        9.8,
        2.8,
        PURPLE,
    );
    draw_divider(ui, 320.0, 112.0, 96.0);

    let mins = (level.clear_time / 60.0).floor() as i32;
    let secs = (level.clear_time % 60.0).floor() as i32;
    let time_str = format!("{:02}:{:02}", mins, secs);
    let shards_str = format!("{} / {}", level.shards_collected, level.shards.len());
    let foes_str = if level.boss.is_some() {
        "VESPER SLAIN".to_string()
    } else {
        format!("{} / {}", level.enemies_slain, level.enemies.len())
    };

    ui_text(ui, font, "CLEAR TIME", 210.0, 142.0, 11.0, PURPLE, 0.0);
    ui_text(ui, font, &time_str, 430.0, 142.0, 12.0, ASH, 1.0);

    ui_text(ui, font, "SOUL SHARDS", 210.0, 166.0, 11.0, PURPLE, 0.0);
    ui_text(ui, font, &shards_str, 430.0, 166.0, 12.0, ASH, 1.0);

    ui_text(ui, font, "FOES VANQUISHED", 210.0, 190.0, 11.0, PURPLE, 0.0);
    ui_text(ui, font, &foes_str, 430.0, 190.0, 12.0, ASH, 1.0);

    if !is_world_victory {
        draw_menu_button(ui, font, "NEXT LEVEL", BTN_NEXT, true, true);
        draw_menu_button(ui, font, "REPLAY", BTN_REPLAY, false, true);
        draw_menu_button(ui, font, "MAIN MENU", BTN_COMPLETE_MENU, false, true);
    } else {
        draw_menu_button(ui, font, "REMATCH VESPER", BTN_REPLAY, true, true);
        draw_menu_button(ui, font, "MAIN MENU", BTN_COMPLETE_MENU, false, true);
    }

    ui_text_tracked(
        ui,
        font,
        level.next_tease,
        320.0,
        344.0,
        7.5,
        1.8,
        Color::new(0.76, 0.68, 0.88, 0.90),
    );
}

fn pause_rect(ui: &Ui) -> Rect {
    let s = (ui.sh * 0.085).max(44.0);
    let m = s * 0.35;
    Rect::new(ui.sw - s - m, m, s, s)
}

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

    // Soul Vessel bar.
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
    } else if player.soul >= 30.0 {
        CYAN_SOUL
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

    // Stage & weapon / objective status.
    let sx = 22.0 * k;
    let sy = 53.0 * k;
    draw_poly(sx, sy, 4, 4.0 * k, 0.0, PURPLE);
    let status = if level.boss.is_some() {
        format!("{}  •  BOSS", level.code)
    } else if full {
        format!("{}  •  WAVE READY", level.code)
    } else if level.gate_unlocked {
        format!("{}  •  GATE OPEN", level.code)
    } else {
        format!("{}  •  RING BELL", level.code)
    };
    let px = (9.2 * k).round().clamp(8.0, 80.0) as u16;
    draw_text_ex(
        &status,
        (sx + 8.5 * k).round(),
        (sy + 3.2 * k).round(),
        TextParams {
            font,
            font_size: px,
            color: Color::new(0.88, 0.84, 0.96, 0.92),
            ..Default::default()
        },
    );

    // Massive Boss Health Bar across top-center in World 1-7!
    if let Some(boss) = &level.boss {
        if boss.alive {
            let bw = 280.0 * ui.s;
            let bh = 9.0 * ui.s;
            let bp = ui.pt(320.0 - 140.0, 22.0);
            let frac = (boss.health as f32 / boss.max_health as f32).clamp(0.0, 1.0);
            draw_rectangle(bp.x - 2.0 * ui.s, bp.y - 2.0 * ui.s, bw + 4.0 * ui.s, bh + 4.0 * ui.s, Color::new(0.02, 0.01, 0.05, 0.86));
            draw_rectangle(bp.x, bp.y, bw * frac, bh, if boss.phase == 3 { VIOLET_BRIGHT } else { PURPLE });
            draw_rectangle_lines(bp.x, bp.y, bw, bh, ui.line(), ASH);
            ui_text_tracked(ui, font, "VESPER, THE HOLLOW BELL-KEEPER", 320.0, 16.0, 8.5, 2.2, WHITE);
        }
    }

    if level.banner_timer > 0.0 && !level.in_dialogue() {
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
            52.0,
            18.0,
            5.0,
            Color::new(0.95, 0.93, 1.0, alpha),
        );
        ui_text_tracked(
            ui,
            font,
            level.banner_sub,
            320.0,
            69.0,
            8.5,
            3.0,
            Color::new(0.72, 0.42, 0.98, alpha),
        );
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

fn button_rects() -> (Rect, Rect, Rect, Rect, Rect) {
    let sh = screen_height();
    let sw = screen_width();
    let s = (sh * 0.23).max(86.0);
    let m = s * 0.32;
    let y = sh - s - m;

    let left = Rect::new(m, y, s, s);
    let right = Rect::new(m * 2.0 + s, y, s, s);
    let jump = Rect::new(sw - s * 1.28 - m, y - s * 0.08, s * 1.28, s * 1.28);
    let attack = Rect::new(sw - s * 2.42 - m, y, s, s);
    let shoot = Rect::new(sw - s * 2.38 - m, y - s * 0.92 - m * 0.35, s * 0.90, s * 0.82);
    (left, right, jump, attack, shoot)
}

fn draw_touch_controls(font: Option<&Font>, player_soul: f32) {
    let (lb, rb, jb, ab, sb) = button_rects();
    let pts = pointers();

    let left = pts.iter().any(|p| lb.contains(p.pos));
    let right = pts.iter().any(|p| rb.contains(p.pos));
    let jump = pts.iter().any(|p| jb.contains(p.pos));
    let attack = pts.iter().any(|p| ab.contains(p.pos));
    let shoot = pts.iter().any(|p| sb.contains(p.pos));

    draw_button(lb, left, Color::new(0.65, 0.35, 0.85, 1.0));
    draw_button(rb, right, Color::new(0.65, 0.35, 0.85, 1.0));
    draw_button(jb, jump, Color::new(0.65, 0.35, 0.85, 1.0));
    draw_button(ab, attack, Color::new(0.65, 0.35, 0.85, 1.0));
    let shoot_tint = if player_soul >= 30.0 {
        CYAN_SOUL
    } else {
        Color::new(0.55, 0.45, 0.88, 1.0)
    };
    draw_button(sb, shoot, shoot_tint);

    let c = Color::new(1.0, 1.0, 1.0, 0.82);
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
    let spx = (sb.w * 0.17).round().max(9.0) as u16;
    draw_label(font, "JUMP", jb.center(), px, c);
    draw_label(font, "BLADE", ab.center(), px, Color::new(0.84, 0.56, 1.0, 0.95));
    draw_label(font, "SHOOT", sb.center(), spx, shoot_tint);
}

fn draw_button(r: Rect, held: bool, tint: Color) {
    let a = if held { 0.42 } else { 0.18 };
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(tint.r, tint.g, tint.b, a));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, Color::new(0.85, 0.78, 0.95, 0.5));
}

// ===========================================================================
// World, Minion, Boss & Weapon Rendering
// ===========================================================================

fn tile_noise(x: i32, y: i32, salt: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(salt.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

fn draw_tile(x: f32, y: f32, tx: i32, ty: i32, exposed_top: bool, theme: &BiomeTheme) {
    let n = tile_noise(tx, ty, 3);
    let shade = 0.85 + n * 0.30;
    let base = Color::new(
        (theme.stone_base.r * shade).min(1.0),
        (theme.stone_base.g * shade).min(1.0),
        (theme.stone_base.b * shade).min(1.0),
        1.0,
    );
    draw_rectangle(x, y, TILE, TILE, base);

    // Carved gothic stonework mortar & inner bevel.
    draw_rectangle(x, y + TILE - 2.0, TILE, 2.0, theme.stone_dark);
    if (tx + ty) % 2 == 0 {
        draw_line(x + 8.0, y, x + 8.0, y + TILE, 1.0, theme.stone_dark);
    } else {
        draw_line(x + 3.0, y + 8.0, x + TILE - 2.0, y + 8.0, 1.0, theme.stone_dark);
    }

    if exposed_top {
        // Distinct biome floor trim (wet cyan moss, antique gold ledge, crimson briars, silver stone, etc.)
        draw_rectangle(x, y, TILE, 3.2, theme.stone_hi);
        draw_rectangle(x, y, TILE, 1.6, theme.trim_color);
        if n > 0.52 {
            draw_triangle(
                vec2(x + 3.0, y + 3.0),
                vec2(x + 8.0, y + 3.0),
                vec2(x + 5.5, y + 6.5),
                Color::new(theme.trim_color.r, theme.trim_color.g, theme.trim_color.b, 0.55),
            );
        }
    }
}

fn draw_pillar_tile(x: f32, y: f32, tx: i32, ty: i32, theme: &BiomeTheme) {
    let n = tile_noise(tx, ty, 19);
    let col = Color::new(
        theme.stone_dark.r * 1.15 + n * 0.02,
        theme.stone_dark.g * 1.15 + n * 0.02,
        theme.stone_dark.b * 1.25 + n * 0.03,
        0.72,
    );
    draw_rectangle(x + 1.0, y, TILE - 2.0, TILE, col);
    draw_line(x + 3.0, y, x + 3.0, y + TILE, 1.2, Color::new(theme.stone_hi.r, theme.stone_hi.g, theme.stone_hi.b, 0.32));
    draw_line(x + TILE - 3.0, y, x + TILE - 3.0, y + TILE, 1.0, Color::new(0.02, 0.01, 0.04, 0.65));
}

fn draw_thorn_tile(x: f32, y: f32, tx: i32, ty: i32, theme: &BiomeTheme) {
    let tip = Color::new(
        (theme.accent_glow.r * 0.6 + 0.35).min(1.0),
        (theme.accent_glow.g * 0.5 + 0.25).min(1.0),
        (theme.accent_glow.b * 0.6 + 0.35).min(1.0),
        0.95,
    );
    let dark = Color::new(0.10, 0.05, 0.12, 1.0);
    let jitter = (tile_noise(tx, ty, 31) - 0.5) * 3.0;
    for i in 0..3 {
        let bx = x + i as f32 * 5.2 + 0.8;
        draw_triangle(
            vec2(bx, y + TILE),
            vec2(bx + 5.2, y + TILE),
            vec2(bx + 2.6 + jitter * 0.35, y + 2.5 + (i % 2) as f32 * 2.5),
            dark,
        );
        draw_line(
            bx + 2.6 + jitter * 0.35,
            y + 2.5 + (i % 2) as f32 * 2.5,
            bx + 3.8,
            y + TILE - 2.0,
            1.1,
            tip,
        );
    }
}

fn draw_water_zone(wz: &WaterZone, cam: Vec2, time: f32, foreground_sheen: bool) {
    let x = wz.rect.x - cam.x;
    let y = wz.rect.y - cam.y;
    let w = wz.rect.w;
    let h = wz.rect.h;

    if wz.toxic {
        if !foreground_sheen {
            draw_rectangle(x, y, w, h, Color::new(0.28, 0.04, 0.14, 0.72));
            draw_rectangle(x, y, w, (h * 0.35).min(14.0), Color::new(0.55, 0.10, 0.26, 0.55));
        } else {
            // Bubbling crimson-violet surface
            let segs = (w / 10.0).ceil().max(2.0) as i32;
            for i in 0..segs {
                let x0 = x + i as f32 * (w / segs as f32);
                let x1 = x + (i + 1) as f32 * (w / segs as f32);
                let w0 = ((x0 + cam.x) * 0.07 + time * 4.2).sin() * 2.2;
                let w1 = ((x1 + cam.x) * 0.07 + time * 4.2).sin() * 2.2;
                draw_line(x0, y + w0, x1, y + w1, 2.2, Color::new(0.98, 0.28, 0.52, 0.92));
            }
            for i in 0..((w / 28.0) as i32).max(2) {
                let bx = x + ((i as f32 * 29.0 + time * 14.0) % w);
                let phase = (time * 2.4 + i as f32 * 1.3) % 1.0;
                let by = y + h * (1.0 - phase);
                draw_circle_lines(bx, by, 1.5 + phase * 2.5, 1.0, Color::new(1.0, 0.48, 0.68, 0.7 * (1.0 - phase)));
            }
        }
        return;
    }

    if !foreground_sheen {
        // Deep subterranean cyan-teal water body
        draw_rectangle(x, y, w, h, Color::new(0.06, 0.28, 0.38, 0.54));
        draw_rectangle(x, y, w, (h * 0.30).min(16.0), Color::new(0.14, 0.52, 0.64, 0.34));
    } else {
        // Translucent foreground shimmer + animated sine wave surface + light caustics
        draw_rectangle(x, y, w, h, Color::new(0.10, 0.45, 0.56, 0.18));
        let segs = (w / 10.0).ceil().max(2.0) as i32;
        for i in 0..segs {
            let x0 = x + i as f32 * (w / segs as f32);
            let x1 = x + (i + 1) as f32 * (w / segs as f32);
            let w0 = ((x0 + cam.x) * 0.06 + time * 3.4).sin() * 1.8;
            let w1 = ((x1 + cam.x) * 0.06 + time * 3.4).sin() * 1.8;
            draw_line(x0, y + w0, x1, y + w1, 2.2, Color::new(0.55, 0.96, 1.0, 0.88));
            draw_line(x0, y + w0 + 2.5, x1, y + w1 + 2.5, 1.2, Color::new(0.25, 0.78, 0.92, 0.45));
        }
        // Gentle rising bubbles
        for i in 0..((w / 36.0) as i32).max(1) {
            let bx = x + ((i as f32 * 37.0 + (time * 9.0 + i as f32).sin() * 6.0).abs() % w);
            let phase = (time * 0.65 + i as f32 * 0.43) % 1.0;
            let by = y + h * (1.0 - phase);
            draw_circle_lines(bx, by, 1.8, 0.9, Color::new(0.70, 0.96, 1.0, 0.55 * (1.0 - phase)));
        }
    }
}

fn draw_moving_platform(mp: &MovingPlatform, cam: Vec2, theme: &BiomeTheme) {
    let x = mp.rect.x - cam.x;
    let y = mp.rect.y - cam.y;
    let w = mp.rect.w;
    let h = mp.rect.h;

    // Iron suspension chains extending upward
    let chain_col = Color::new(0.32, 0.34, 0.42, 0.78);
    draw_line(x + 5.0, y, x + 5.0, y - 140.0, 1.6, chain_col);
    draw_line(x + w - 5.0, y, x + w - 5.0, y - 140.0, 1.6, chain_col);

    // Ornate carved stone/iron lift deck
    draw_rectangle(x, y, w, h, theme.stone_base);
    draw_rectangle(x, y, w, 3.0, theme.trim_color);
    draw_rectangle_lines(x, y, w, h, 1.4, theme.stone_hi);
    // Glowing center rune
    draw_circle(x + w * 0.5, y + h * 0.55, 2.5, theme.accent_glow);
}

fn draw_pendulum(p: &PendulumTrap, cam: Vec2, time: f32) {
    let piv = p.pivot - cam;
    let tip = p.tip() - cam;

    // Ceiling iron anchor
    draw_circle(piv.x, piv.y, 4.5, Color::new(0.28, 0.28, 0.34, 1.0));
    draw_circle_lines(piv.x, piv.y, 5.0, 1.2, ASH);

    // Segmented iron chain links
    let links = 10;
    for i in 0..links {
        let t0 = i as f32 / links as f32;
        let t1 = (i + 1) as f32 / links as f32;
        let a = piv.lerp(tip, t0);
        let b = piv.lerp(tip, t1);
        draw_line(a.x, a.y, b.x, b.y, 2.2, Color::new(0.22, 0.22, 0.28, 0.95));
        draw_circle(a.x, a.y, 1.8, Color::new(0.55, 0.56, 0.64, 0.85));
    }

    // Massive gothic crescent scythe blade perpendicular to the chain
    let dir = (tip - piv).normalize_or_zero();
    let perp = vec2(-dir.y, dir.x);
    let r = p.blade_radius;
    let c_left = tip - perp * (r * 1.45) - dir * (r * 0.2);
    let c_right = tip + perp * (r * 1.45) - dir * (r * 0.2);
    let c_bottom = tip + dir * (r * 1.05);
    let c_top = tip - dir * (r * 0.45);

    draw_triangle(c_left, c_right, c_bottom, Color::new(0.18, 0.18, 0.24, 1.0));
    draw_triangle(c_left, c_right, c_top, Color::new(0.28, 0.28, 0.36, 1.0));
    // Gleaming metallic cutting edge
    let glint = 0.72 + 0.28 * (time * 6.0).sin().abs();
    draw_line(c_left.x, c_left.y, c_bottom.x, c_bottom.y, 2.2, Color::new(0.92, 0.94, 1.0, glint));
    draw_line(c_right.x, c_right.y, c_bottom.x, c_bottom.y, 2.2, Color::new(0.92, 0.94, 1.0, glint));
    draw_circle(tip.x, tip.y, 3.8, Color::new(0.75, 0.58, 0.30, 1.0));
}

fn draw_timed_spike(ts: &TimedSpike, cam: Vec2, time: f32) {
    let x = ts.rect.x - cam.x;
    let y = ts.rect.y - cam.y;
    let w = ts.rect.w;
    let h = ts.rect.h;

    // Iron floor grate plate
    draw_rectangle(x, y + h - 3.0, w, 3.5, Color::new(0.22, 0.20, 0.28, 1.0));

    let count = (w / 10.0).round().max(2.0) as i32;
    let step = w / count as f32;

    if ts.is_active() {
        for i in 0..count {
            let sx = x + i as f32 * step;
            draw_triangle(
                vec2(sx + 1.0, y + h),
                vec2(sx + step - 1.0, y + h),
                vec2(sx + step * 0.5, y),
                Color::new(0.78, 0.80, 0.88, 1.0),
            );
            draw_line(sx + step * 0.5, y, sx + step * 0.5, y + h - 2.0, 1.1, WHITE);
        }
    } else if ts.is_warning() {
        let pulse = 0.5 + 0.5 * (time * 24.0).sin().abs();
        for i in 0..count {
            let sx = x + i as f32 * step;
            draw_triangle(
                vec2(sx + 2.0, y + h),
                vec2(sx + step - 2.0, y + h),
                vec2(sx + step * 0.5, y + h - 5.0),
                Color::new(1.0, 0.35, 0.45, pulse),
            );
        }
    }
}

fn draw_falling_rock(r: &FallingRock, cam: Vec2, time: f32, theme: &BiomeTheme) {
    if r.state == 3 {
        return;
    }
    let shake = if r.state == 1 { (time * 65.0).sin() * 2.2 } else { 0.0 };
    let x = r.x - cam.x + shake;
    let y = r.y - cam.y;
    draw_triangle(
        vec2(x, y),
        vec2(x + r.w, y),
        vec2(x + r.w * 0.5, y + r.h),
        theme.stone_base,
    );
    draw_line(x + 2.0, y + 1.0, x + r.w * 0.5, y + r.h, 1.4, theme.stone_hi);
    if r.state == 1 {
        draw_circle(x + r.w * 0.5, y + r.h, 2.2, theme.accent_glow);
    }
}

fn draw_spore_vent(v: &SporeVent, cam: Vec2, time: f32) {
    let x = v.x - cam.x;
    let y = v.y - cam.y;
    // Floor vent grate
    draw_rectangle(x - 10.0, y - 4.0, 20.0, 4.5, Color::new(0.18, 0.16, 0.24, 1.0));
    draw_rectangle_lines(x - 10.0, y - 4.0, 20.0, 4.5, 1.1, v.color);

    if v.is_active() {
        // Billowing glowing column
        draw_rectangle(x - 8.0, y - v.height, 16.0, v.height, Color::new(v.color.r, v.color.g, v.color.b, 0.38));
        draw_rectangle(x - 4.0, y - v.height, 8.0, v.height, Color::new(1.0, 0.92, 0.98, 0.52));
        for i in 0..7 {
            let phase = (time * 3.8 + i as f32 * 0.17) % 1.0;
            let py = y - phase * v.height;
            let px = x + (time * 10.0 + i as f32 * 2.1).sin() * 6.5;
            draw_circle(px, py, 3.0 + (1.0 - phase) * 3.5, Color::new(v.color.r, v.color.g, v.color.b, 0.85 * (1.0 - phase)));
        }
    } else if v.is_warning() {
        let pulse = 0.4 + 0.6 * (time * 18.0).sin().abs();
        draw_circle(x, y - 6.0, 6.0 * pulse, Color::new(v.color.r, v.color.g, v.color.b, 0.65 * pulse));
    }
}

fn draw_biome_ambient(theme: &BiomeTheme, time: f32, w: f32, h: f32) {
    match theme.ambient_kind {
        // 1-2 Rain droplets falling diagonally
        1 => {
            for i in 0..32 {
                let s = i as f32 * 1.73;
                let x = ((s * 97.0 - time * 55.0).rem_euclid(w + 40.0)) - 20.0;
                let y = (s * 61.0 + time * 260.0).rem_euclid(h + 20.0) - 10.0;
                draw_line(x, y, x - 3.5, y + 12.0, 1.0, Color::new(0.55, 0.90, 1.0, 0.28));
            }
        }
        // 1-3 Golden diagonal sunbeams + dust
        2 => {
            for i in 0..3 {
                let bx = 90.0 + i as f32 * 195.0 + (time * 0.25 + i as f32).sin() * 14.0;
                draw_triangle(
                    vec2(bx, 0.0),
                    vec2(bx + 65.0, 0.0),
                    vec2(bx - 95.0, h),
                    Color::new(1.0, 0.88, 0.55, 0.055),
                );
            }
            for i in 0..22 {
                let s = i as f32 * 2.1;
                let x = (s * 83.0 + (time * 0.4 + s).sin() * 16.0).rem_euclid(w);
                let y = (s * 47.0 + time * 10.0).rem_euclid(h);
                draw_circle(x, y, 1.4, Color::new(1.0, 0.88, 0.55, 0.45));
            }
        }
        // 1-4 Rising crimson-magenta fungal spores
        3 => {
            for i in 0..26 {
                let s = i as f32 * 1.91;
                let x = (s * 79.0 + (time * 0.9 + s).sin() * 18.0).rem_euclid(w);
                let y = h - (s * 53.0 + time * 18.0).rem_euclid(h);
                draw_circle(x, y, 1.8, Color::new(0.98, 0.28, 0.48, 0.48));
            }
        }
        // 1-5 Storm wind streaks across the hanging bridges
        4 => {
            for i in 0..20 {
                let s = i as f32 * 2.31;
                let x = w - (s * 113.0 + time * 240.0).rem_euclid(w + 80.0) + 40.0;
                let y = (s * 59.0).rem_euclid(h);
                draw_line(x, y, x + 28.0, y + 3.0, 1.0, Color::new(0.65, 0.82, 1.0, 0.22));
            }
        }
        // 1-6 Floating warm candle embers
        5 => {
            for i in 0..26 {
                let s = i as f32 * 1.67;
                let x = (s * 89.0 + (time * 0.7 + s).sin() * 14.0).rem_euclid(w);
                let y = h - (s * 43.0 + time * 14.0).rem_euclid(h);
                draw_circle(x, y, 1.5, Color::new(1.0, 0.86, 0.50, 0.52));
            }
        }
        // 1-7 Belfry violet lightning sparks
        6 => {
            let flash = ((time * 1.1).sin()).powf(24.0);
            if flash > 0.15 {
                draw_rectangle(0.0, 0.0, w, h, Color::new(0.75, 0.45, 1.0, flash * 0.16));
            }
            for i in 0..24 {
                let s = i as f32 * 2.03;
                let x = (s * 91.0 + (time * 1.1 + s).sin() * 20.0).rem_euclid(w);
                let y = h - (s * 49.0 + time * 26.0).rem_euclid(h);
                draw_circle(x, y, 1.6, Color::new(0.84, 0.52, 1.0, 0.52));
            }
        }
        // 1-1 Drifting pale ash
        _ => {
            draw_motes(time, w, h, 1.0);
        }
    }
}

fn draw_crumble(c: &CrumblePlatform, cam: Vec2, time: f32) {
    if c.broken {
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

    let jitter = if c.triggered { (time * 55.0).sin() * 1.6 } else { 0.0 };
    let x = c.rect.x - cam.x + jitter;
    let y = c.rect.y - cam.y;
    draw_rectangle(x, y, c.rect.w, c.rect.h, Color::new(0.14, 0.11, 0.19, 1.0));
    draw_rectangle(x, y, c.rect.w, 3.0, Color::new(0.45, 0.36, 0.56, 1.0));
    draw_rectangle_lines(x, y, c.rect.w, c.rect.h, 1.0, Color::new(0.62, 0.48, 0.78, 0.55));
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
    draw_line(x + 3.0, y + 6.0, x + 12.0, y + 18.0, 1.2, DARK);
    draw_line(x + 12.0, y + 18.0, x + 5.0, y + 32.0, 1.2, DARK);
    draw_line(x + 5.0, y + 32.0, x + 11.0, y + 44.0, 1.2, DARK);
    draw_line(x + 4.0, y + 7.0, x + 11.0, y + 18.0, 0.7, Color::new(0.70, 0.40, 0.96, 0.55));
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
        draw_rectangle(x + 4.0, y + 2.0, gate.w - 8.0, gate.h - 2.0, Color::new(0.14, 0.06, 0.24, 0.88));
        draw_ellipse(cx, y + gate.h * 0.5, 10.0 * pulse, 18.0 * pulse, 0.0, Color::new(0.68, 0.34, 0.98, 0.28 * pulse));
        draw_ellipse(cx, y + gate.h * 0.5, 4.5 * pulse, 11.0 * pulse, 0.0, Color::new(0.92, 0.82, 1.0, 0.65 * pulse));
        draw_poly(cx, y - 2.0, 4, 4.0, 0.0, PURPLE);
    } else {
        draw_rectangle(x + 4.0, y + 2.0, gate.w - 8.0, gate.h - 2.0, Color::new(0.05, 0.04, 0.08, 0.92));
        for i in 1..=3 {
            let bx = x + 4.0 + i as f32 * ((gate.w - 8.0) / 4.0);
            draw_line(bx, y + 2.0, bx, y + gate.h, 1.6, Color::new(0.32, 0.28, 0.40, 0.95));
        }
        draw_line(x + 4.0, y + gate.h * 0.45, x + gate.w - 4.0, y + gate.h * 0.55, 1.4, PURPLE);
        draw_line(x + 4.0, y + gate.h * 0.55, x + gate.w - 4.0, y + gate.h * 0.45, 1.4, PURPLE);
    }
}

/// Upgraded high-detail gothic minions with articulated walk cycles, cloak folds, pauldrons, and tassels!
fn draw_enemy(enemy: &Enemy, cam: Vec2, time: f32, assets: &GameAssets) {
    let cx = enemy.pos.x + enemy.size.x * 0.5 - cam.x;
    let foot_y = enemy.pos.y + enemy.size.y - cam.y;
    let f = enemy.facing;

    // Soft ground shadow (for grounded enemies).
    if enemy.kind != EnemyKind::Wisp {
        draw_ellipse(
            cx,
            foot_y + 1.0,
            enemy.size.x * 0.68,
            3.2,
            0.0,
            Color::new(0.0, 0.0, 0.0, 0.46),
        );
    }

    let tex_opt = match enemy.kind {
        EnemyKind::Sentinel => assets.enemy_crawler.as_ref(),
        EnemyKind::Warden => assets.enemy_warden.as_ref(),
        EnemyKind::Stalker => assets.enemy_stalker.as_ref(),
        EnemyKind::Wisp => assets.enemy_wisp.as_ref(),
        EnemyKind::Spitter => assets.enemy_spitter.as_ref(),
        EnemyKind::Lancer => assets.enemy_lancer.as_ref(),
    };

    // Hit flash tint & attack telegraph aura.
    let tint = if enemy.hurt_timer > 0.0 {
        Color::new(1.0, 0.85, 1.0, 1.0)
    } else if enemy.guard_flash > 0.0 {
        Color::new(0.70, 0.95, 1.0, 1.0)
    } else {
        WHITE
    };

    // Telegraph glow rings before attacking.
    if enemy.attack_windup > 0.0 {
        let pulse = 0.5 + 0.5 * (time * 28.0).sin().abs();
        let glow_col = match enemy.kind {
            EnemyKind::Spitter => Color::new(0.25, 0.95, 1.0, 0.42 * pulse),
            EnemyKind::Lancer => Color::new(1.0, 0.84, 0.35, 0.45 * pulse),
            EnemyKind::Stalker => Color::new(1.0, 0.25, 0.38, 0.45 * pulse),
            _ => Color::new(0.82, 0.44, 1.0, 0.42 * pulse),
        };
        draw_circle(cx + f * 6.0, foot_y - enemy.size.y * 0.55, 16.0 + pulse * 6.0, glow_col);
    }

    if let Some(tex) = tex_opt {
        let (target_h, y_offset) = match enemy.kind {
            EnemyKind::Sentinel => (30.0, 2.0),
            EnemyKind::Warden => (50.0, 3.0),
            EnemyKind::Stalker => (38.0, 2.0),
            EnemyKind::Wisp => (42.0, -4.0),
            EnemyKind::Spitter => (36.0, 2.0),
            EnemyKind::Lancer => (48.0, 3.0),
        };

        let aspect = tex.width() / tex.height().max(1.0);
        let walk_bob = if enemy.kind == EnemyKind::Wisp {
            (time * 3.8 + enemy.anim_phase).sin() * 3.0
        } else {
            (enemy.anim_phase * 2.0).sin().abs() * 2.2
        };

        let squash_x = if enemy.lunge_timer > 0.0 {
            1.14
        } else if enemy.attack_windup > 0.0 {
            0.92
        } else {
            1.0
        };
        let squash_y = if enemy.lunge_timer > 0.0 {
            0.90
        } else if enemy.attack_windup > 0.0 {
            1.08
        } else {
            1.0
        };

        let dh = target_h * squash_y;
        let dw = target_h * aspect * squash_x;
        let tilt = if enemy.lunge_timer > 0.0 {
            f * 0.14
        } else if enemy.attack_windup > 0.0 {
            -f * 0.10
        } else {
            (enemy.anim_phase).sin() * 0.045
        };

        // Wisp & Spitter ambient aura behind sprite
        if enemy.kind == EnemyKind::Wisp {
            draw_circle(cx, foot_y - dh * 0.48 + walk_bob, 20.0, Color::new(0.62, 0.28, 0.96, 0.18));
        } else if enemy.kind == EnemyKind::Spitter {
            draw_circle(cx - f * 4.0, foot_y - dh * 0.55, 14.0, Color::new(0.22, 0.88, 1.0, 0.16));
        }

        draw_texture_ex(
            tex,
            cx - dw * 0.5,
            foot_y - dh + y_offset - walk_bob,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(dw, dh)),
                flip_x: f < 0.0,
                rotation: tilt,
                ..Default::default()
            },
        );
    } else {
        // Clean procedural fallback if sprite asset is absent.
        draw_ellipse(cx, foot_y - enemy.size.y * 0.45, enemy.size.x * 0.55, enemy.size.y * 0.52, 0.0, Color::new(0.20, 0.18, 0.28, 1.0));
        draw_circle(cx + f * 3.0, foot_y - enemy.size.y * 0.78, 6.5, Color::new(0.90, 0.88, 0.94, 1.0));
    }

    // Active thrust/charge weapon slash VFX!
    if enemy.is_thrusting() || enemy.lunge_timer > 0.0 {
        let reach = enemy.weapon_reach().max(24.0);
        let slash_col = match enemy.kind {
            EnemyKind::Lancer => Color::new(1.0, 0.86, 0.42, 0.90),
            EnemyKind::Stalker => Color::new(1.0, 0.28, 0.44, 0.90),
            _ => Color::new(0.84, 0.54, 1.0, 0.88),
        };
        draw_line(cx, foot_y - enemy.size.y * 0.52, cx + f * reach, foot_y - enemy.size.y * 0.52, 3.2, slash_col);
        draw_line(cx + f * 6.0, foot_y - enemy.size.y * 0.52, cx + f * reach, foot_y - enemy.size.y * 0.52, 1.4, WHITE);
    }

    // Warden shield block glint arc.
    if enemy.guard_flash > 0.0 {
        draw_line(
            cx + f * 16.0,
            foot_y - 30.0,
            cx + f * 16.0,
            foot_y - 2.0,
            3.0,
            CYAN_SOUL,
        );
    }

    // Compact enemy HP bar when damaged.
    if enemy.health < enemy.max_health {
        let bw = 24.0;
        let bx = cx - bw * 0.5;
        let by = foot_y - enemy.size.y - 16.0;
        let frac = (enemy.health as f32 / enemy.max_health as f32).clamp(0.0, 1.0);
        draw_rectangle(bx, by, bw, 3.0, Color::new(0.05, 0.03, 0.09, 0.88));
        draw_rectangle(bx, by, bw * frac, 3.0, PURPLE);
    }
}

fn draw_boss(boss: &Boss, cam: Vec2, time: f32, assets: &GameAssets) {
    if !boss.alive {
        return;
    }

    let cx = boss.pos.x + boss.size.x * 0.5 - cam.x;
    let foot_y = boss.pos.y + boss.size.y - cam.y;
    let f = boss.facing;

    // Massive dark ground shadow.
    draw_ellipse(cx, foot_y + 2.0, 46.0, 6.5, 0.0, Color::new(0.0, 0.0, 0.0, 0.58));

    // Phase 2/3 crackling violet aura behind Vesper.
    if boss.phase >= 2 {
        let pulse = 0.5 + 0.5 * (time * 9.0).sin().abs();
        draw_circle(
            cx,
            foot_y - 58.0,
            48.0 + pulse * 10.0,
            Color::new(0.62, 0.22, 0.98, 0.16 + pulse * 0.08),
        );
    }

    let tint = if boss.hurt_timer > 0.0 {
        Color::new(1.0, 0.82, 1.0, 1.0)
    } else if boss.phase == 3 {
        Color::new(1.0, 0.92, 1.0, 1.0)
    } else {
        WHITE
    };

    if let Some(tex) = &assets.boss_vesper {
        let breath = (time * 2.8).sin() * 2.5;
        let target_h = 132.0;
        let aspect = tex.width() / tex.height().max(1.0);
        let (sx, sy, rot) = match boss.action {
            BossAction::SweepWindup => (0.93, 1.06, -f * 0.12),
            BossAction::SweepActive => (1.14, 0.94, f * 0.15),
            BossAction::LeapRise => (0.90, 1.12, f * 0.08),
            BossAction::LeapSlam => (1.16, 0.88, f * 0.10),
            BossAction::BellToll => (1.04, 1.05, 0.0),
            _ => (1.0, 1.0, (time * 2.0).sin() * 0.025),
        };
        let dh = target_h * sy;
        let dw = target_h * aspect * sx;
        draw_texture_ex(
            tex,
            cx - dw * 0.5 + f * 6.0,
            foot_y - dh + 7.0 - breath,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(dw, dh)),
                flip_x: f < 0.0,
                rotation: rot,
                ..Default::default()
            },
        );
    } else {
        draw_ellipse(cx, foot_y - 48.0, 34.0, 50.0, 0.0, Color::new(0.14, 0.10, 0.22, 1.0));
        draw_circle(cx, foot_y - 86.0, 16.0, WHITE);
    }

    // Sweeping giant halberd cleave arc VFX!
    if boss.action == BossAction::SweepActive {
        draw_slash_ribbon(
            vec2(cx + f * 26.0, foot_y - 44.0),
            56.0,
            -1.15,
            2.3,
            9.5,
            Color::new(0.75, 0.34, 1.0, 0.86),
            f,
        );
        draw_slash_ribbon(
            vec2(cx + f * 26.0, foot_y - 44.0),
            52.0,
            -1.05,
            2.1,
            3.5,
            WHITE,
            f,
        );
    } else if boss.action == BossAction::SweepWindup {
        let pulse = 0.5 + 0.5 * (time * 26.0).sin().abs();
        draw_circle_lines(cx + f * 28.0, foot_y - 58.0, 18.0 + pulse * 8.0, 2.2, Color::new(1.0, 0.45, 0.95, 0.85));
    } else if boss.action == BossAction::BellToll {
        let ring = 22.0 + ((time * 8.0) % 1.0) * 52.0;
        draw_circle_lines(cx, foot_y - 68.0, ring, 2.2, Color::new(0.84, 0.50, 1.0, 0.72));
    }
}

fn draw_cave_background(cam: Vec2, time: f32, background: &Texture2D, tint: Color, theme: &BiomeTheme, view: &View) {
    clear_background(tint);

    let aspect = background.width() / background.height().max(1.0);
    let mut bh = (view.w + 160.0) / aspect;
    if bh < view.h + 90.0 {
        bh = view.h + 90.0;
    }
    let bw = bh * aspect;

    let max_px = ((bw - view.w) * 0.46).max(0.0);
    let max_py = ((bh - view.h) * 0.46).max(0.0);
    let px = (cam.x * 0.035).clamp(-max_px, max_px);
    let py = (cam.y * 0.020).clamp(-max_py, max_py);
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
    // Light atmospheric tint so the hand-painted biome art stays vivid while foreground pops!
    draw_rectangle(0.0, 0.0, view.w, view.h, Color::new(tint.r, tint.g, tint.b, theme.bg_dim));
    draw_biome_ambient(theme, time, view.w, view.h);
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
        draw_ellipse(feet_x, feet_y - 0.5, 9.0, 2.2, 0.0, Color::new(0.0, 0.0, 0.0, 0.38 * alpha));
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
        draw_ellipse(feet_x, feet_y - 8.0, 6.0, 9.0, 0.0, Color::new(0.30, 0.27, 0.36, alpha));
        draw_circle(feet_x, feet_y - 19.0, 7.0, Color::new(0.88, 0.86, 0.92, alpha));
    }
}

fn draw_world(level: &Level, cam: Vec2, background: &Texture2D, time: f32, view: &View) {
    draw_cave_background(cam, time, background, level.tint, &level.theme, view);

    let map = &level.map;
    let tx0 = (cam.x / TILE).floor().max(0.0) as usize;
    let tx1 = (((cam.x + view.w) / TILE).ceil() as usize + 1).min(map.w);
    let ty0 = (cam.y / TILE).floor().max(0.0) as usize;
    let ty1 = (((cam.y + view.h) / TILE).ceil() as usize + 1).min(map.h);

    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            if map.tiles[ty * map.w + tx] == TILE_PILLAR {
                draw_pillar_tile(tx as f32 * TILE - cam.x, ty as f32 * TILE - cam.y, tx as i32, ty as i32, &level.theme);
            }
        }
    }

    let left = cam.x - 140.0;
    let right = cam.x + view.w + 140.0;

    // Back-layer water body
    for wz in &level.water_zones {
        if wz.rect.x + wz.rect.w >= left && wz.rect.x <= right {
            draw_water_zone(wz, cam, time, false);
        }
    }

    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            let t = map.tiles[ty * map.w + tx];
            if t == TILE_SOLID {
                let exposed_top = !map.solid(tx as i32, ty as i32 - 1);
                draw_tile(tx as f32 * TILE - cam.x, ty as f32 * TILE - cam.y, tx as i32, ty as i32, exposed_top, &level.theme);
            } else if t == TILE_THORNS {
                draw_thorn_tile(tx as f32 * TILE - cam.x, ty as f32 * TILE - cam.y, tx as i32, ty as i32, &level.theme);
            }
        }
    }

    for c in &level.crumbles {
        if c.rect.x + c.rect.w >= left && c.rect.x <= right {
            draw_crumble(c, cam, time);
        }
    }
    for mp in &level.moving_platforms {
        if mp.rect.x + mp.rect.w >= left && mp.rect.x <= right {
            draw_moving_platform(mp, cam, &level.theme);
        }
    }
    for w in &level.walls {
        if w.rect.x + w.rect.w >= left && w.rect.x <= right {
            draw_breakable_wall(w, cam);
        }
    }
    for ts in &level.timed_spikes {
        if ts.rect.x + ts.rect.w >= left && ts.rect.x <= right {
            draw_timed_spike(ts, cam, time);
        }
    }
    for fr in &level.falling_rocks {
        if fr.x + fr.w >= left && fr.x <= right {
            draw_falling_rock(fr, cam, time, &level.theme);
        }
    }
    for v in &level.spore_vents {
        if v.x >= left && v.x <= right {
            draw_spore_vent(v, cam, time);
        }
    }
    for p in &level.pendulums {
        if p.pivot.x >= left - 160.0 && p.pivot.x <= right + 160.0 {
            draw_pendulum(p, cam, time);
        }
    }
    for &b in &level.braziers {
        if b.x >= left && b.x <= right {
            draw_brazier(b, cam, time);
        }
    }
    for cp in &level.checkpoints {
        if cp.pos.x >= left && cp.pos.x <= right {
            draw_checkpoint(cp, cam, time);
        }
    }
    if let Some(bell) = &level.bell {
        if bell.rect.x + bell.rect.w >= left && bell.rect.x <= right {
            draw_iron_bell(bell, cam, time);
        }
    }
    if let Some(gate) = level.exit_gate {
        if gate.x + gate.w >= left && gate.x <= right {
            draw_exit_gate(gate, level.gate_unlocked, cam, time);
        }
    }
    for shard in &level.shards {
        if !shard.collected && shard.pos.x >= left && shard.pos.x <= right {
            draw_shard(shard, cam, time);
        }
    }
}

/// Rendered at full native phone display resolution so hand-painted sprites & VFX are razor-sharp!
fn draw_native_entities(level: &Level, player: &Player, cam: Vec2, time: f32, view: &View, assets: &GameAssets, hero_sheet: Option<&Texture2D>, hero_single: Option<&Texture2D>) {
    let left = cam.x - 140.0;
    let right = cam.x + view.w + 140.0;

    for enemy in &level.enemies {
        if enemy.alive && enemy.pos.x + enemy.size.x >= left && enemy.pos.x <= right {
            draw_enemy(enemy, cam, time, assets);
        }
    }
    if let Some(boss) = &level.boss {
        draw_boss(boss, cam, time, assets);
    }

    draw_player(player, cam, hero_sheet, hero_single);
    draw_sword_effect(player, cam, 0.30, level.has_bell_forged_blade());

    // Foreground water shimmer & animated surface over legs/feet!
    for wz in &level.water_zones {
        if wz.rect.x + wz.rect.w >= left && wz.rect.x <= right {
            draw_water_zone(wz, cam, time, true);
        }
    }

    // Player ranged Soul Bolts / Empowered Dusk Lances.
    for bolt in &level.bolts {
        let bx = bolt.pos.x - cam.x;
        let by = bolt.pos.y - cam.y;
        let dir = if bolt.vel_x >= 0.0 { 1.0 } else { -1.0 };
        if bolt.empowered {
            draw_line(bx - dir * 18.0, by, bx + dir * 6.0, by, 5.5, Color::new(0.55, 0.82, 1.0, 0.35));
            draw_line(bx - dir * 15.0, by, bx + dir * 5.0, by, 2.8, CYAN_SOUL);
            draw_triangle(
                vec2(bx + dir * 9.0, by),
                vec2(bx - dir * 2.0, by - 4.0),
                vec2(bx - dir * 2.0, by + 4.0),
                WHITE,
            );
        } else {
            draw_line(bx - dir * 12.0, by, bx + dir * 4.0, by, 3.0, Color::new(0.75, 0.42, 1.0, 0.55));
            draw_circle(bx + dir * 3.0, by, 2.8, WHITE);
        }
    }

    // Soul Crescent Waves.
    for wv in &level.waves {
        let wx = wv.pos.x - cam.x;
        let wy = wv.pos.y - cam.y;
        let dir = if wv.vel_x >= 0.0 { 1.0 } else { -1.0 };
        draw_slash_ribbon(vec2(wx, wy), 16.0, -1.15, 2.3, 5.0, Color::new(0.72, 0.34, 1.0, 0.85), dir);
        draw_slash_ribbon(vec2(wx, wy), 14.0, -1.05, 2.1, 2.2, Color::new(0.96, 0.90, 1.0, 0.96), dir);
    }

    // Boss ground Shockwaves.
    for sw in &level.shockwaves {
        let sx = sw.pos.x - cam.x;
        let sy = sw.pos.y - cam.y;
        draw_triangle(vec2(sx - 9.0, sy + 8.0), vec2(sx, sy - 14.0), vec2(sx + 9.0, sy + 8.0), PURPLE);
        draw_triangle(vec2(sx - 4.0, sy + 8.0), vec2(sx, sy - 8.0), vec2(sx + 4.0, sy + 8.0), WHITE);
    }

    // Enemy & Boss Orbs (purple soul orbs + cyan arcing venom blobs!).
    for orb in &level.orbs {
        let ox = orb.pos.x - cam.x;
        let oy = orb.pos.y - cam.y;
        draw_circle(ox, oy, orb.radius * 1.75, Color::new(orb.color.r, orb.color.g, orb.color.b, 0.32));
        draw_circle(ox, oy, orb.radius, orb.color);
        draw_circle(ox, oy, orb.radius * 0.45, WHITE);
    }

    // Particles.
    for p in &level.particles {
        let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
        let c = Color::new(p.color.r, p.color.g, p.color.b, p.color.a * alpha);
        draw_circle(p.pos.x - cam.x, p.pos.y - cam.y, p.size * alpha, c);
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
        let q0 = vec2(a0.cos() * (radius - thickness) * facing, a0.sin() * (radius - thickness));
        let q1 = vec2(a1.cos() * (radius - thickness) * facing, a1.sin() * (radius - thickness));
        draw_triangle(center + p0, center + p1, center + q0, color);
        draw_triangle(center + p1, center + q1, center + q0, color);
    }
}

fn draw_sword_effect(player: &Player, cam: Vec2, am: f32, upgraded: bool) {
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
    let bonus_r = if upgraded { 7.0 } else { 0.0 } + if player.combo_step == 3 { 5.0 } else { 0.0 };

    let outer = if player.combo_step == 3 {
        Color::new(0.55, 0.82, 1.0, 0.28 * fade * am)
    } else {
        Color::new(0.62, 0.20, 0.95, 0.22 * fade * am)
    };
    draw_slash_ribbon(center, 35.0 + bonus_r, start_angle, sweep, 9.5, outer, facing);
    draw_slash_ribbon(
        center,
        32.0 + bonus_r,
        start_angle,
        sweep,
        4.8,
        Color::new(0.76, 0.38, 1.0, 0.82 * fade * am),
        facing,
    );
    draw_slash_ribbon(
        center,
        29.0 + bonus_r,
        start_angle,
        sweep,
        2.0,
        Color::new(0.95, 0.90, 1.0, 0.96 * fade * am),
        facing,
    );

    let tip_angle = start_angle + sweep;
    let tip = center + vec2(tip_angle.cos() * (33.0 + bonus_r) * facing, tip_angle.sin() * (33.0 + bonus_r));
    draw_circle(tip.x, tip.y, 2.2 * fade, Color::new(1.0, 1.0, 1.0, am));
}

// ===========================================================================
// Safe Asset Loaders (Preserved Unchanged)
// ===========================================================================

async fn load_ui_font() -> Option<Font> {
    for name in ["cinzel.ttf", "font.ttf"] {
        match load_ttf_font(name).await {
            Ok(f) => return Some(f),
            Err(e) => eprintln!("Hollow: font {} not usable: {:?}", name, e),
        }
    }
    None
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
            r = if r & 0x8000_0000 != 0 { (r << 1) ^ 0x04C1_1DB7 } else { r << 1 };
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

fn snap_camera(player: &Player, map: &Map, view: &View) -> Vec2 {
    let start_cam = player.pos + player.size * 0.5 - vec2(view.w * 0.5, view.h * 0.5);
    vec2(
        start_cam.x.clamp(0.0, (map.w as f32 * TILE - view.w).max(0.0)),
        start_cam.y.clamp(0.0, (map.h as f32 * TILE - view.h).max(0.0)),
    )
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

    let bg_names = [
        "bg_1_ashen.jpg",
        "bg_2_cistern.jpg",
        "bg_3_nave.jpg",
        "bg_4_catacombs.jpg",
        "bg_5_bridges.jpg",
        "bg_6_choir.jpg",
        "bg_7_belfry.jpg",
    ];
    let mut bgs_vec = Vec::with_capacity(7);
    for name in bg_names {
        let t = load_texture_safe(name)
            .await
            .unwrap_or_else(|| cave_background.clone());
        t.set_filter(FilterMode::Linear);
        bgs_vec.push(t);
    }
    let bgs: [Texture2D; 7] = [
        bgs_vec[0].clone(),
        bgs_vec[1].clone(),
        bgs_vec[2].clone(),
        bgs_vec[3].clone(),
        bgs_vec[4].clone(),
        bgs_vec[5].clone(),
        bgs_vec[6].clone(),
    ];

    let load_sprite = |t: Option<Texture2D>| -> Option<Texture2D> {
        if let Some(ref tex) = t {
            tex.set_filter(FilterMode::Linear);
        }
        t
    };
    let assets = GameAssets {
        bgs,
        enemy_crawler: load_sprite(load_texture_safe("enemy_crawler.png").await),
        enemy_warden: load_sprite(load_texture_safe("enemy_warden.png").await),
        enemy_stalker: load_sprite(load_texture_safe("enemy_stalker.png").await),
        enemy_wisp: load_sprite(load_texture_safe("enemy_wisp.png").await),
        enemy_spitter: load_sprite(load_texture_safe("enemy_spitter.png").await),
        enemy_lancer: load_sprite(load_texture_safe("enemy_lancer.png").await),
        boss_vesper: load_sprite(load_texture_safe("boss_vesper.png").await),
        portrait_mara: load_sprite(load_texture_safe("portrait_mara.jpg").await),
        portrait_vesper: load_sprite(load_texture_safe("portrait_vesper.jpg").await),
    };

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

    let mut selected_stage = 0usize;
    let mut level = Level::build(0);
    let mut player = Player::at(level.spawn_pos);

    let mut rt: Option<RenderTarget> = None;
    let mut rt_size = (0u32, 0u32);

    let mut state = GameState::Menu;
    let mut acc = 0.0;
    let mut world_time = 0.0f32;
    let mut cam_pos = Vec2::ZERO;
    let mut jump_pressed = false;
    let mut attack_queued = false;
    let mut shoot_queued = false;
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
            level.dialogue_grace = (level.dialogue_grace - dt).max(0.0);
        }

        let press_screen = pointer_pressed();
        let pressed = press_screen.map(|p| ui.to_logical(p));

        if state == GameState::Menu {
            if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
                selected_stage = (selected_stage + NUM_LEVELS - 1) % NUM_LEVELS;
            }
            if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
                selected_stage = (selected_stage + 1) % NUM_LEVELS;
            }

            let start_stage = is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::Space)
                || pressed.map_or(false, |p| hit(menu_rect(BTN_NEW), p));

            if start_stage {
                level = Level::build(selected_stage);
                player = Player::at(level.spawn_pos);
                world_time = 0.0;
                cam_pos = snap_camera(&player, &level.map, &view);
                state = GameState::Playing;
            } else if let Some(p) = pressed {
                if hit(stage_prev_rect(), p) {
                    selected_stage = (selected_stage + NUM_LEVELS - 1) % NUM_LEVELS;
                } else if hit(stage_next_rect(), p) {
                    selected_stage = (selected_stage + 1) % NUM_LEVELS;
                } else if hit(menu_rect(BTN_CTRL), p) {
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
            if level.in_dialogue() {
                let advance = level.dialogue_grace <= 0.0
                    && (press_screen.is_some()
                        || is_key_pressed(KeyCode::Space)
                        || is_key_pressed(KeyCode::Enter)
                        || is_key_pressed(KeyCode::X));
                if advance {
                    level.dialogue_idx += 1;
                    level.dialogue_grace = 0.22;
                    if !level.in_dialogue() && level.victory_dialogue_played {
                        level.clear_time = world_time;
                        state = GameState::WorldVictory;
                    }
                }
            } else {
                if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) {
                    state = GameState::Paused;
                }
                if let Some(sp) = press_screen {
                    if pause_rect(&ui).contains(sp) {
                        state = GameState::Paused;
                    }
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
        } else if state == GameState::LevelComplete || state == GameState::WorldVictory {
            let is_victory = state == GameState::WorldVictory;
            let go_next = !is_victory
                && (is_key_pressed(KeyCode::Enter)
                    || is_key_pressed(KeyCode::Space)
                    || pressed.map_or(false, |p| hit(menu_rect(BTN_NEXT), p)));
            let do_replay = (is_victory && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space)))
                || pressed.map_or(false, |p| hit(menu_rect(BTN_REPLAY), p));

            if go_next {
                let next_idx = (level.index + 1).min(NUM_LEVELS - 1);
                selected_stage = next_idx;
                level = Level::build(next_idx);
                player = Player::at(level.spawn_pos);
                world_time = 0.0;
                cam_pos = snap_camera(&player, &level.map, &view);
                state = GameState::Playing;
            } else if do_replay {
                let cur = level.index;
                level = Level::build(cur);
                player = Player::at(level.spawn_pos);
                world_time = 0.0;
                cam_pos = snap_camera(&player, &level.map, &view);
                state = GameState::Playing;
            } else if is_key_pressed(KeyCode::Escape)
                || pressed.map_or(false, |p| hit(menu_rect(BTN_COMPLETE_MENU), p))
            {
                state = GameState::Menu;
            }
        }

        if state == GameState::Playing && !level.in_dialogue() {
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

            let (lb, rb, jb, ab, sb) = button_rects();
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

            let shoot_t_start = pts.iter().any(|p| p.started && sb.contains(p.pos));
            if is_key_pressed(KeyCode::C)
                || is_key_pressed(KeyCode::J)
                || is_key_pressed(KeyCode::LeftShift)
                || shoot_t_start
            {
                shoot_queued = true;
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
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.62 },
                    );
                }
                player.facing = dash_request;
                player.vel.x = dash_request * 560.0;
                player.vel.y = 0.0;
                player.dash_timer = 0.20;
                player.dash_cooldown = 0.65;
                player.invuln = player.invuln.max(0.20);
                spawn_burst(&mut level.particles, player.pos + player.size * 0.5, 6, 75.0, PURPLE, world_time);
            }
            if flip_request && player.dash_cooldown <= 0.0 {
                if let Some(sound) = &flip_sound {
                    macroquad::audio::play_sound(
                        sound,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.70 },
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

            let upgraded_blade = level.has_bell_forged_blade();

            acc += dt;
            while acc >= DT {
                if level.hit_stop > 0.0 {
                    level.hit_stop = (level.hit_stop - DT).max(0.0);
                    acc -= DT;
                    continue;
                }

                let was_grounded = player.on_ground;
                let old_attack = player.attack_active;

                // Update moving platforms & carry the hero if standing on one.
                for mp in &mut level.moving_platforms {
                    mp.update();
                    let feet_y = player.pos.y + player.size.y;
                    let on_top = (feet_y - (mp.rect.y - mp.dy)).abs() <= 3.5
                        && player.pos.x + player.size.x > mp.rect.x + 1.0
                        && player.pos.x < mp.rect.x + mp.rect.w - 1.0
                        && player.vel.y >= -5.0;
                    if on_top {
                        player.pos.x += mp.dx;
                        player.pos.y += mp.dy;
                    }
                }

                let (fired_wave, fired_bolt, bolt_empowered, water_splash) = player.update(
                    &level.map,
                    &level.crumbles,
                    &level.walls,
                    &level.moving_platforms,
                    &level.water_zones,
                    level.spawn_pos,
                    dir,
                    jump_pressed,
                    jump_held,
                    attack_queued,
                    shoot_queued,
                );
                if water_splash {
                    spawn_burst(
                        &mut level.particles,
                        vec2(player.pos.x + player.size.x * 0.5, player.pos.y + player.size.y * 0.7),
                        10,
                        95.0,
                        CYAN_SOUL,
                        world_time,
                    );
                }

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
                    spawn_burst(&mut level.particles, player.pos + player.size * 0.5, 10, 110.0, VIOLET_BRIGHT, world_time);
                }

                if fired_bolt {
                    level.bolts.push(PlayerBolt {
                        pos: vec2(
                            player.pos.x + player.size.x * 0.5 + player.facing * 10.0,
                            player.pos.y + 11.0,
                        ),
                        vel_x: player.facing * if bolt_empowered { 440.0 } else { 370.0 },
                        life: 0.85,
                        empowered: bolt_empowered,
                    });
                    if let Some(sound) = &flip_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.48 },
                        );
                    }
                }

                if was_grounded && player.vel.y < -80.0 {
                    if let Some(sound) = &jump_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.72 },
                        );
                    }
                }
                if !was_grounded && player.on_ground {
                    if let Some(sound) = &landing_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.78 },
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
                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.72 },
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
                let feet_probe = Rect::new(player.pos.x + 1.0, player.pos.y + player.size.y, player.size.x - 2.0, 3.0);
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
                                spawn_burst(&mut level.particles, c.rect.center(), 10, 85.0, ASH, world_time);
                            }
                        }
                    }
                }

                let player_box = Rect::new(player.pos.x, player.pos.y, player.size.x, player.size.y);

                // Checkpoints.
                for cp in &mut level.checkpoints {
                    if !cp.lit {
                        let cp_box = Rect::new(cp.pos.x - 10.0, cp.pos.y - 34.0, 20.0, 34.0);
                        if overlaps(player_box, cp_box) {
                            cp.lit = true;
                            level.spawn_pos = cp.spawn_pos;
                            player.health = 5;
                            level.banner_title = "WAYSTONE KINDLED";
                            level.banner_sub = "CHECKPOINT RESTORED";
                            level.banner_timer = 2.4;
                            spawn_burst(&mut level.particles, vec2(cp.pos.x, cp.pos.y - 20.0), 14, 115.0, PURPLE, world_time);
                        }
                    }
                }

                // Soul Shards.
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
                            spawn_burst(&mut level.particles, shard.pos, 10, 95.0, PURPLE, world_time);
                            if let Some(sound) = &flip_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.40 },
                                );
                            }
                        }
                    }
                }

                // Sword hitbox (Bell-Forged Edge from 1-4+ has longer reach!).
                let blade_reach = if upgraded_blade { 38.0 } else { 30.0 };
                let blade_dmg = if player.combo_step == 3 { 2 } else { 1 };
                let sword_box = if player.attack_active > 0.0 {
                    let hit_x = if player.facing > 0.0 {
                        player.pos.x + player.size.x
                    } else {
                        player.pos.x - blade_reach
                    };
                    Some(Rect::new(hit_x, player.pos.y + 1.0, blade_reach, 25.0))
                } else {
                    None
                };

                // Air Pogo off thorns.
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
                            spawn_burst(&mut level.particles, vec2(sb.x + sb.w * 0.5, sb.y + sb.h), 7, 80.0, WHITE, world_time);
                        }
                    }
                }

                // Breakable walls.
                for w in &mut level.walls {
                    w.hit_flash = (w.hit_flash - DT).max(0.0);
                    if !w.broken {
                        if let Some(sb) = sword_box {
                            if w.hit_flash <= 0.0 && overlaps(sb, w.rect) {
                                w.health -= 1;
                                w.hit_flash = 0.22;
                                level.hit_stop = 0.035;
                                level.shake = level.shake.max(3.0);
                                spawn_burst(&mut level.particles, w.rect.center(), 10, 105.0, ASH, world_time);
                                if w.health <= 0 {
                                    w.broken = true;
                                    level.banner_title = "SECRET UNCOVERED";
                                    level.banner_sub = "THE CRACKED STONE GIVES WAY";
                                    level.banner_timer = 2.2;
                                }
                            }
                        }
                    }
                }

                // Iron Bell (can be rung by sword, Soul Wave, OR ranged Soul Bolt!).
                if let Some(bell) = &mut level.bell {
                    bell.sway_timer = (bell.sway_timer - DT).max(0.0);
                    let mut ring = false;
                    if !bell.rung {
                        if let Some(sb) = sword_box {
                            if overlaps(sb, bell.rect) {
                                ring = true;
                            }
                        }
                        for wv in &level.waves {
                            if overlaps(Rect::new(wv.pos.x - 10.0, wv.pos.y - 12.0, 20.0, 24.0), bell.rect) {
                                ring = true;
                            }
                        }
                        for b in &mut level.bolts {
                            if overlaps(Rect::new(b.pos.x - 6.0, b.pos.y - 4.0, 12.0, 8.0), bell.rect) {
                                ring = true;
                                b.life = 0.0;
                            }
                        }
                    }
                    if ring {
                        bell.rung = true;
                        bell.sway_timer = 1.4;
                        level.gate_unlocked = true;
                        level.hit_stop = 0.05;
                        level.shake = 4.5;
                        level.banner_title = "IRON BELL RUNG";
                        level.banner_sub = "THE WAYGATE UNSEALS";
                        level.banner_timer = 2.8;
                        spawn_burst(&mut level.particles, bell.rect.center(), 18, 145.0, PURPLE, world_time);
                        if let Some(sound) = &sword_hit_sound {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams { looped: false, volume: 0.90 },
                            );
                        }
                    }
                }

                // Update Player Ranged Bolts.
                for b in &mut level.bolts {
                    b.pos.x += b.vel_x * DT;
                    b.life -= DT;
                    let tx = (b.pos.x / TILE).floor() as i32;
                    let ty = (b.pos.y / TILE).floor() as i32;
                    if level.map.solid(tx, ty) {
                        b.life = 0.0;
                        spawn_burst(&mut level.particles, b.pos, 6, 75.0, CYAN_SOUL, world_time);
                    }
                }

                // Update Soul Crescent Waves.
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

                // Update Boss Shockwaves.
                for sw in &mut level.shockwaves {
                    sw.pos.x += sw.vel_x * DT;
                    sw.life -= DT;
                    let sw_box = Rect::new(sw.pos.x - 8.0, sw.pos.y - 10.0, 16.0, 18.0);
                    if player.invuln <= 0.0 && overlaps(sw_box, player_box) {
                        player.health -= 1;
                        player.invuln = 0.9;
                        player.vel.y = -240.0;
                        player.vel.x = if sw.vel_x >= 0.0 { 160.0 } else { -160.0 };
                        level.shake = level.shake.max(4.0);
                        if let Some(sound) = &player_damage_sound {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams { looped: false, volume: 0.78 },
                            );
                        }
                        if player.health <= 0 {
                            if let Some(sound) = &death_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.90 },
                                );
                            }
                            player = Player::at(level.spawn_pos);
                        }
                    }
                }
                level.shockwaves.retain(|s| s.life > 0.0);

                // Update Enemy/Boss Orbs (supports both straight violet orbs & arcing cyan venom!).
                for orb in &mut level.orbs {
                    orb.vel.y += orb.gravity * DT;
                    orb.pos += orb.vel * DT;
                    orb.life -= DT;
                    let tx = (orb.pos.x / TILE).floor() as i32;
                    let ty = (orb.pos.y / TILE).floor() as i32;
                    if level.map.solid(tx, ty) {
                        orb.life = 0.0;
                        spawn_burst(&mut level.particles, orb.pos, 6, 70.0, orb.color, world_time);
                        continue;
                    }
                    let o_box = Rect::new(orb.pos.x - orb.radius, orb.pos.y - orb.radius, orb.radius * 2.0, orb.radius * 2.0);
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
                                macroquad::audio::PlaySoundParams { looped: false, volume: 0.78 },
                            );
                        }
                        if player.health <= 0 {
                            if let Some(sound) = &death_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.90 },
                                );
                            }
                            player = Player::at(level.spawn_pos);
                        }
                    }
                }
                level.orbs.retain(|o| o.life > 0.0);

                // Update & check biome traps: Pendulums, Timed Spikes, Falling Rocks, Spore Vents, Toxic Water!
                let mut trap_hit = false;
                let mut trap_knock_x = -player.facing * 120.0;

                for pend in &mut level.pendulums {
                    pend.update();
                    let tip = pend.tip();
                    let p_center = player.pos + player.size * 0.5;
                    if (p_center - tip).length() < pend.blade_radius + 8.0 {
                        trap_hit = true;
                        trap_knock_x = if p_center.x >= tip.x { 150.0 } else { -150.0 };
                    }
                }

                for ts in &mut level.timed_spikes {
                    ts.timer += DT;
                    if ts.is_active() && overlaps(player_box, ts.rect) {
                        trap_hit = true;
                    }
                }

                for v in &mut level.spore_vents {
                    v.timer += DT;
                    if v.is_active() && overlaps(player_box, v.hitbox()) {
                        trap_hit = true;
                    }
                }

                for wz in &level.water_zones {
                    if wz.toxic && overlaps(player_box, wz.rect) {
                        trap_hit = true;
                        if player.invuln <= 0.0 {
                            spawn_burst(&mut level.particles, player.pos + player.size * 0.5, 10, 110.0, Color::new(0.98, 0.28, 0.52, 1.0), world_time);
                        }
                    }
                }

                for fr in &mut level.falling_rocks {
                    match fr.state {
                        0 => {
                            let dx = (player.pos.x + player.size.x * 0.5) - (fr.x + fr.w * 0.5);
                            if dx.abs() < 34.0 && player.pos.y > fr.y {
                                fr.state = 1;
                                fr.timer = 0.42;
                            }
                        }
                        1 => {
                            fr.timer -= DT;
                            if fr.timer <= 0.0 {
                                fr.state = 2;
                                fr.vy = 40.0;
                            }
                        }
                        2 => {
                            fr.vy = (fr.vy + 460.0 * DT).min(340.0);
                            fr.y += fr.vy * DT;
                            let r_box = Rect::new(fr.x, fr.y, fr.w, fr.h);
                            if overlaps(player_box, r_box) {
                                trap_hit = true;
                                fr.state = 3;
                                fr.timer = 4.2;
                                spawn_burst(&mut level.particles, vec2(fr.x + fr.w * 0.5, fr.y + fr.h * 0.5), 10, 110.0, ASH, world_time);
                            } else {
                                let tx = ((fr.x + fr.w * 0.5) / TILE).floor() as i32;
                                let ty = ((fr.y + fr.h) / TILE).floor() as i32;
                                if level.map.solid(tx, ty) || fr.y > level.map.h as f32 * TILE {
                                    fr.state = 3;
                                    fr.timer = 4.2;
                                    level.shake = level.shake.max(2.2);
                                    spawn_burst(&mut level.particles, vec2(fr.x + fr.w * 0.5, fr.y + fr.h), 9, 95.0, ASH, world_time);
                                }
                            }
                        }
                        _ => {
                            fr.timer -= DT;
                            if fr.timer <= 0.0 {
                                fr.y = fr.home_y;
                                fr.vy = 0.0;
                                fr.state = 0;
                            }
                        }
                    }
                }

                // Thorn & Biome Trap hazards.
                if player.invuln <= 0.0 && (player.touches_hazard(&level.map) || trap_hit) {
                    player.health -= 1;
                    level.shake = level.shake.max(3.5);
                    if let Some(sound) = &player_damage_sound {
                        macroquad::audio::play_sound(
                            sound,
                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.78 },
                        );
                    }
                    player.invuln = 0.95;
                    player.vel.y = -290.0;
                    player.vel.x = trap_knock_x;
                    if player.health <= 0 {
                        if let Some(sound) = &death_sound {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams { looped: false, volume: 0.90 },
                            );
                        }
                        player = Player::at(level.spawn_pos);
                    }
                }

                // Enemies update & combat.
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
                                macroquad::audio::PlaySoundParams { looped: false, volume: 0.60 },
                            );
                        }
                    }

                    let enemy_box = Rect::new(enemy.pos.x, enemy.pos.y, enemy.size.x, enemy.size.y);

                    // Ranged Soul Bolts hit enemies!
                    for b in &mut level.bolts {
                        if b.life <= 0.0 {
                            continue;
                        }
                        let b_box = Rect::new(b.pos.x - 7.0, b.pos.y - 5.0, 14.0, 10.0);
                        if enemy.hurt_timer <= 0.0 && overlaps(b_box, enemy_box) {
                            let dir_b = if b.vel_x >= 0.0 { 1.0 } else { -1.0 };
                            let hit_front = (b.pos.x - enemy.pos.x) * enemy.facing > 0.0;
                            if enemy.is_guarding() && hit_front && !b.empowered {
                                b.life = 0.0;
                                enemy.guard_flash = 0.2;
                                spawn_burst(&mut level.particles, b.pos, 6, 85.0, WHITE, world_time);
                            } else {
                                let dmg = if b.empowered { 2 } else { 1 };
                                enemy.damage(dmg, dir_b);
                                if !b.empowered {
                                    b.life = 0.0;
                                }
                                level.shake = level.shake.max(2.0);
                                spawn_burst(&mut level.particles, enemy_box.center(), 8, 100.0, CYAN_SOUL, world_time);
                                if !enemy.alive {
                                    level.enemies_slain += 1;
                                }
                                if let Some(sound) = &sword_hit_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.72 },
                                    );
                                }
                            }
                        }
                    }

                    if !enemy.alive {
                        continue;
                    }

                    // Soul Crescent Waves hit enemies.
                    for wv in &level.waves {
                        let w_box = Rect::new(wv.pos.x - 12.0, wv.pos.y - 14.0, 24.0, 28.0);
                        if enemy.hurt_timer <= 0.0 && overlaps(w_box, enemy_box) {
                            let dir_w = if wv.vel_x >= 0.0 { 1.0 } else { -1.0 };
                            enemy.damage(2, dir_w);
                            level.hit_stop = 0.04;
                            level.shake = level.shake.max(3.0);
                            spawn_burst(&mut level.particles, enemy_box.center(), 10, 120.0, PURPLE, world_time);
                            if !enemy.alive {
                                level.enemies_slain += 1;
                            }
                            if let Some(sound) = &sword_hit_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.85 },
                                );
                            }
                        }
                    }

                    if !enemy.alive {
                        continue;
                    }

                    // Melee Blade hit.
                    if let Some(sb) = sword_box {
                        if enemy.hurt_timer <= 0.0 && overlaps(sb, enemy_box) {
                            let hit_from_front = (player.pos.x - enemy.pos.x) * enemy.facing > 0.0;
                            if enemy.is_guarding() && hit_from_front {
                                enemy.guard_flash = 0.22;
                                enemy.hurt_timer = 0.18;
                                player.vel.x = -player.facing * 130.0;
                                level.shake = level.shake.max(2.0);
                                spawn_burst(
                                    &mut level.particles,
                                    vec2(enemy.pos.x + enemy.size.x * 0.5 + enemy.facing * 10.0, enemy.pos.y + 14.0),
                                    7,
                                    95.0,
                                    WHITE,
                                    world_time,
                                );
                            } else {
                                enemy.damage(blade_dmg, player.facing);
                                player.soul = (player.soul + 25.0).min(100.0);
                                level.hit_stop = 0.04;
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
                                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.82 },
                                    );
                                }
                            }
                        }
                    }

                    if !enemy.alive {
                        continue;
                    }

                    let p_box = Rect::new(player.pos.x, player.pos.y, player.size.x, player.size.y);
                    if enemy.is_thrusting() && player.invuln <= 0.0 {
                        let reach = enemy.weapon_reach();
                        let weapon_box = Rect::new(
                            if enemy.facing > 0.0 { enemy.pos.x + enemy.size.x } else { enemy.pos.x - reach },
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
                                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.78 },
                                );
                            }
                            player.invuln = 0.85;
                            player.vel.x = enemy.facing * 210.0;
                            player.vel.y = -210.0;
                            if player.health <= 0 {
                                if let Some(sound) = &death_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.90 },
                                    );
                                }
                                player = Player::at(level.spawn_pos);
                            }
                        }
                    }

                    if player.invuln <= 0.0 && overlaps(p_box, enemy_box) {
                        player.health -= 1;
                        level.shake = level.shake.max(3.5);
                        if let Some(sound) = &player_damage_sound {
                            macroquad::audio::play_sound(
                                sound,
                                macroquad::audio::PlaySoundParams { looped: false, volume: 0.78 },
                            );
                        }
                        player.invuln = 0.85;
                        player.vel.x = if player.pos.x < enemy.pos.x { -190.0 } else { 190.0 };
                        player.vel.y = -190.0;
                        if player.health <= 0 {
                            if let Some(sound) = &death_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.90 },
                                );
                            }
                            player = Player::at(level.spawn_pos);
                        }
                    }
                }

                // Massive Boss Update & Combat (World 1-7).
                let mut trigger_phase2_dialogue = false;
                let mut trigger_victory_dialogue = false;
                let mut reset_boss_fight = false;
                if let Some(boss) = &mut level.boss {
                    if boss.alive {
                        let sfx = boss.update(
                            &player,
                            &mut level.orbs,
                            &mut level.shockwaves,
                            &mut level.particles,
                            &mut level.shake,
                            world_time,
                        );
                        if sfx {
                            if let Some(sound) = &enemy_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.80 },
                                );
                            }
                        }

                        if boss.phase >= 2 && !boss.phase2_spoken {
                            boss.phase2_spoken = true;
                            trigger_phase2_dialogue = true;
                        }

                        let boss_box = Rect::new(boss.pos.x + 8.0, boss.pos.y + 8.0, boss.size.x - 16.0, boss.size.y - 8.0);

                        // Bolts vs Boss.
                        for b in &mut level.bolts {
                            if b.life <= 0.0 {
                                continue;
                            }
                            let b_box = Rect::new(b.pos.x - 7.0, b.pos.y - 5.0, 14.0, 10.0);
                            if boss.hurt_timer <= 0.0 && overlaps(b_box, boss_box) {
                                boss.damage(if b.empowered { 2 } else { 1 });
                                b.life = 0.0;
                                level.shake = level.shake.max(2.4);
                                spawn_burst(&mut level.particles, b.pos, 9, 110.0, CYAN_SOUL, world_time);
                                if let Some(sound) = &sword_hit_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.78 },
                                    );
                                }
                            }
                        }

                        // Soul Waves vs Boss.
                        for wv in &level.waves {
                            let w_box = Rect::new(wv.pos.x - 12.0, wv.pos.y - 14.0, 24.0, 28.0);
                            if boss.hurt_timer <= 0.0 && overlaps(w_box, boss_box) {
                                boss.damage(3);
                                level.hit_stop = 0.045;
                                level.shake = level.shake.max(3.8);
                                spawn_burst(&mut level.particles, wv.pos, 12, 130.0, VIOLET_BRIGHT, world_time);
                            }
                        }

                        // Blade vs Boss.
                        if let Some(sb) = sword_box {
                            if boss.hurt_timer <= 0.0 && overlaps(sb, boss_box) {
                                boss.damage(blade_dmg);
                                player.soul = (player.soul + 20.0).min(100.0);
                                level.hit_stop = 0.04;
                                level.shake = level.shake.max(3.0);
                                if !player.on_ground && !player.pogo_used && player.pos.y < boss.pos.y + 32.0 {
                                    player.vel.y = -340.0;
                                    player.pogo_used = true;
                                }
                                spawn_burst(&mut level.particles, boss_box.center(), 10, 115.0, PURPLE, world_time);
                                if let Some(sound) = &sword_hit_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.86 },
                                    );
                                }
                            }
                        }

                        if !boss.alive {
                            level.shake = 7.5;
                            spawn_burst(&mut level.particles, boss_box.center(), 30, 190.0, VIOLET_BRIGHT, world_time);
                            if let Some(sound) = &death_sound {
                                macroquad::audio::play_sound(
                                    sound,
                                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.95 },
                                );
                            }
                            trigger_victory_dialogue = true;
                        } else {
                            let p_box = Rect::new(player.pos.x, player.pos.y, player.size.x, player.size.y);
                            let hit_by_sweep = boss.sweep_hitbox().map_or(false, |hb| overlaps(hb, p_box));
                            if player.invuln <= 0.0 && (hit_by_sweep || overlaps(boss_box, p_box)) {
                                player.health -= 1;
                                player.invuln = 0.95;
                                player.vel.x = if player.pos.x < boss.pos.x + boss.size.x * 0.5 { -230.0 } else { 230.0 };
                                player.vel.y = -220.0;
                                level.shake = level.shake.max(4.5);
                                if let Some(sound) = &player_damage_sound {
                                    macroquad::audio::play_sound(
                                        sound,
                                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.80 },
                                    );
                                }
                                if player.health <= 0 {
                                    if let Some(sound) = &death_sound {
                                        macroquad::audio::play_sound(
                                            sound,
                                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.90 },
                                        );
                                    }
                                    reset_boss_fight = true;
                                }
                            }
                        }
                    }
                }

                if reset_boss_fight {
                    level = Level::build_boss_level();
                    level.dialogue.clear();
                    player = Player::at(level.spawn_pos);
                    acc = 0.0;
                    break;
                }

                level.bolts.retain(|b| b.life > 0.0);
                level.waves.retain(|w| w.life > 0.0);

                if trigger_phase2_dialogue {
                    level.dialogue = vec![DialogueLine {
                        speaker: Speaker::Vesper,
                        name: "VESPER",
                        title: "THE HOLLOW BELL-KEEPER",
                        line1: "ENOUGH! HEAR THE GREAT BELFRY TOLL!",
                        line2: "LET THE VIOLET EMBERS FALL UPON YOUR ASH!",
                    }];
                    level.dialogue_idx = 0;
                    level.dialogue_grace = 0.35;
                    acc = 0.0;
                    break;
                }

                if trigger_victory_dialogue && !level.victory_dialogue_played {
                    level.victory_dialogue_played = true;
                    level.dialogue = vec![
                        DialogueLine {
                            speaker: Speaker::Vesper,
                            name: "VESPER",
                            title: "THE HOLLOW BELL-KEEPER",
                            line1: "My halberd... grows light. The silence... finally breaks.",
                            line2: "Carry the flame deeper, little Vessel... where I could not.",
                        },
                        DialogueLine {
                            speaker: Speaker::Mara,
                            name: "ELDER MARA",
                            title: "LANTERN-KEEPER",
                            line1: "You did it! The Belfry rings true once more across World 1.",
                            line2: "Rest a moment—the deeper kingdoms await your next journey.",
                        },
                    ];
                    level.dialogue_idx = 0;
                    level.dialogue_grace = 0.4;
                    acc = 0.0;
                    break;
                }

                // Exit Waygate check for Levels 1-1 .. 1-6.
                if let Some(gate) = level.exit_gate {
                    let final_box = Rect::new(player.pos.x, player.pos.y, player.size.x, player.size.y);
                    if overlaps(final_box, gate) {
                        if level.gate_unlocked {
                            level.clear_time = world_time;
                            state = GameState::LevelComplete;
                            acc = 0.0;
                            break;
                        } else if level.banner_timer <= 0.0 {
                            level.banner_title = "WAYGATE SEALED";
                            level.banner_sub = "STRIKE OR SHOOT THE IRON BELL ABOVE";
                            level.banner_timer = 2.4;
                        }
                    }
                }

                jump_pressed = false;
                attack_queued = false;
                shoot_queued = false;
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
                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.58 },
                        );
                    }
                    footstep_index = (footstep_index + 1) % footstep_sounds.len();
                }
            } else {
                footstep_clock = 0.12;
            }

            let target = player.pos + player.size / 2.0 - vec2(view.w / 2.0, view.h / 2.0);
            cam_pos += (target - cam_pos) * 0.12;
            cam_pos.x = cam_pos.x.clamp(0.0, (level.map.w as f32 * TILE - view.w).max(0.0));
            cam_pos.y = cam_pos.y.clamp(0.0, (level.map.h as f32 * TILE - view.h).max(0.0));
        } else {
            acc = 0.0;
            jump_pressed = false;
            attack_queued = false;
            shoot_queued = false;
        }

        if state == GameState::Playing
            || state == GameState::Paused
            || state == GameState::LevelComplete
            || state == GameState::WorldVictory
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
            GameState::Menu => draw_menu(&ui, font.as_ref(), &assets.bgs[selected_stage], menu_time, selected_stage),
            GameState::Controls => draw_controls(&ui, font.as_ref(), &assets.bgs[selected_stage], menu_time),
            GameState::Playing
            | GameState::Paused
            | GameState::LevelComplete
            | GameState::WorldVictory => {
                let shake_off = if level.shake > 0.05 && state == GameState::Playing && !level.in_dialogue() {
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
                    draw_world(&level, cam, &assets.bgs[level.index], world_time, &view);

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
                    draw_native_entities(
                        &level,
                        &player,
                        cam,
                        world_time,
                        &view,
                        &assets,
                        hero_sheet.as_ref(),
                        hero_single.as_ref(),
                    );
                    set_default_camera();
                }

                if state == GameState::Playing {
                    draw_hud(&ui, font.as_ref(), &player, &level, world_time, !level.in_dialogue());
                    if level.in_dialogue() {
                        if let Some(line) = level.dialogue.get(level.dialogue_idx) {
                            draw_dialogue_overlay(
                                &ui,
                                font.as_ref(),
                                line,
                                hero_single.as_ref(),
                                hero_sheet.as_ref(),
                                &assets,
                                menu_time,
                            );
                        }
                    } else {
                        draw_touch_controls(font.as_ref(), player.soul);
                    }
                } else if state == GameState::Paused {
                    draw_hud(&ui, font.as_ref(), &player, &level, world_time, false);
                    draw_pause(&ui, font.as_ref());
                } else {
                    draw_level_complete(&ui, font.as_ref(), &level, state == GameState::WorldVictory);
                }
            }
        }

        next_frame().await;
    }
}