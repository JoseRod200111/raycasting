use macroquad::audio::{load_sound, play_sound, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use std::collections::HashMap;

// --------------------- Configuración principal ---------------------
const SCREEN_W: f32 = 1024.0;
const SCREEN_H: f32 = 720.0;
const FOV: f32 = std::f32::consts::FRAC_PI_3; // ~60°
const MOVE_SPEED: f32 = 3.2;   // unidades/seg
const ROT_SPEED: f32 = 2.6;    // rad/seg (teclado)
const MINIMAP_SCALE: f32 = 6.0;
const RAY_STEP: i32 = 256;
const MOUSE_SENS: f32 = 0.012; // sensibilidad mouse
const PLAYER_RADIUS: f32 = 0.20; // radio de colisión del jugador

// Celdas del mapa:
// '0' = vacío, '1','2','3','4' = paredes, 'E' = salida/victoria
const MAPS: [&[&str]; 2] = [
    &[
        "1111111111111111",
        "1E00000000000001",
        "1020000000002001",
        "1000011111000001",
        "1000030000300001",
        "1000030000300001",
        "1000011111000001",
        "1000000000000001",
        "1002000000000201",
        "1000000000000001",
        "1030000000000301",
        "1000000000000001",
        "1000000000000001",
        "1000000000000001",
        "1000000000000001",
        "1111111111111111",
    ],
    &[
        "1111111111111111",
        "1E00000000000001",
        "1000000000000001",
        "1000111111110001",
        "1000100000010001",
        "1000103333010001",
        "1000100000010001",
        "1000111111110001",
        "1000000000000001",
        "1002200000002201",
        "1000000000000001",
        "1000000000000001",
        "1400000000000041",
        "1000000000000001",
        "1000000000000001",
        "1111111111111111",
    ],
];

// ---------------------- Utilidades de cursor -----------------------
fn grab_mouse(grab: bool) {
    set_cursor_grab(grab);
    show_mouse(!grab);
}

// ------------------------- Estado del juego ------------------------
#[derive(Clone, Copy, PartialEq, Eq)]
enum GameState {
    Menu,
    Playing { level: usize },
    Victory,
}

struct Player {
    pos: Vec2, // en celdas
    ang: f32,  // radianes
}

impl Player {
    fn new(start: Vec2, ang: f32) -> Self {
        Self { pos: start, ang }
    }
}

// Spawns seguros por nivel (evitan paredes/puerta)
fn player_start(level: usize) -> Player {
    match level {
        0 => Player::new(vec2(2.5, 1.5), 0.0), // nivel 1
        1 => Player::new(vec2(2.5, 2.5), 0.0), // nivel 2
        _ => Player::new(vec2(2.5, 2.5), 0.0),
    }
}

struct Assets {
    textures: HashMap<char, Texture2D>,
    music: Option<Sound>,
    sfx: Option<Sound>,
}

async fn load_assets() -> Assets {
    let mut textures = HashMap::new();

    for (ch, file) in [
        ('1', "assets/wall1.png"),
        ('2', "assets/wall2.png"),
        ('3', "assets/wall3.png"),
        ('4', "assets/wall4.png"),
    ] {
        if let Ok(tex) = load_texture(file).await {
            tex.set_filter(FilterMode::Nearest);
            textures.insert(ch, tex);
        }
    }

    let music = load_sound("assets/music.ogg").await.ok();
    let sfx = load_sound("assets/sfx.wav").await.ok();

    Assets { textures, music, sfx }
}

// -------------------------- Utilidades mapa ------------------------
fn map_size(level: usize) -> (i32, i32) {
    let h = MAPS[level].len() as i32;
    let w = MAPS[level][0].len() as i32;
    (w, h)
}

fn map_at(level: usize, x: i32, y: i32) -> char {
    let (w, h) = map_size(level);
    if x < 0 || y < 0 || x >= w || y >= h {
        '1'
    } else {
        MAPS[level][y as usize].as_bytes()[x as usize] as char
    }
}

fn is_blocking(cell: char) -> bool {
    matches!(cell, '1' | '2' | '3' | '4')
}

// ----------- Colisión con radio (chequea 4 esquinas del círculo) -----------
fn can_walk(level: usize, x: f32, y: f32) -> bool {
    let r = PLAYER_RADIUS;
    let checks = [
        ((x - r).floor() as i32, (y - r).floor() as i32),
        ((x + r).floor() as i32, (y - r).floor() as i32),
        ((x - r).floor() as i32, (y + r).floor() as i32),
        ((x + r).floor() as i32, (y + r).floor() as i32),
    ];
    for (cx, cy) in checks {
        if is_blocking(map_at(level, cx, cy)) {
            return false;
        }
    }
    true
}

// -------------------------- Movimiento + input ----------------------
fn handle_input(dt: f32, p: &mut Player, level: usize) {
    // Rotación con teclado (←/→) y Q/E
    if is_key_down(KeyCode::Left)  || is_key_down(KeyCode::Q) { p.ang -= ROT_SPEED * dt; }
    if is_key_down(KeyCode::Right) || is_key_down(KeyCode::E) { p.ang += ROT_SPEED * dt; }

    // Rotación con mouse (delta desde el último frame)
    let md = mouse_delta_position();
    p.ang += md.x * MOUSE_SENS;

    // Normaliza ángulo
    if p.ang > std::f32::consts::TAU { p.ang -= std::f32::consts::TAU; }
    if p.ang < -std::f32::consts::TAU { p.ang += std::f32::consts::TAU; }

    // Movimiento WASD + ↑/↓
    let mut dir = Vec2::ZERO;
    if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
        dir += vec2(p.ang.cos(), p.ang.sin());
    }
    if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
        dir -= vec2(p.ang.cos(), p.ang.sin());
    }
    if is_key_down(KeyCode::A) {
        let left = vec2((p.ang - std::f32::consts::FRAC_PI_2).cos(),
                        (p.ang - std::f32::consts::FRAC_PI_2).sin());
        dir += left;
    }
    if is_key_down(KeyCode::D) {
        let right = vec2((p.ang + std::f32::consts::FRAC_PI_2).cos(),
                         (p.ang + std::f32::consts::FRAC_PI_2).sin());
        dir += right;
    }

    if dir.length() > 0.0 {
        dir = dir.normalize();
        let step = dir * MOVE_SPEED * dt;

        // Movimiento por eje con radio (slide suave)
        let nx = p.pos.x + step.x;
        if can_walk(level, nx, p.pos.y) {
            p.pos.x = nx;
        }
        let ny = p.pos.y + step.y;
        if can_walk(level, p.pos.x, ny) {
            p.pos.y = ny;
        }
    }
}

// ---------------------------- Ray casting ---------------------------
struct Hit {
    dist: f32,
    cell: char,
    side: i32,    // 0: X, 1: Y (para sombreado)
    wall_x: f32,  // 0..1
}

fn cast_single_ray(level: usize, origin: Vec2, ray_dir: Vec2) -> Hit {
    let mut map_x = origin.x.floor() as i32;
    let mut map_y = origin.y.floor() as i32;

    let delta_dist_x = if ray_dir.x.abs() < 1e-6 { 1e30 } else { (1.0 / ray_dir.x).abs() };
    let delta_dist_y = if ray_dir.y.abs() < 1e-6 { 1e30 } else { (1.0 / ray_dir.y).abs() };

    let (step_x, mut side_dist_x) = if ray_dir.x < 0.0 {
        (-1, (origin.x - map_x as f32) * delta_dist_x)
    } else {
        (1, ((map_x as f32 + 1.0) - origin.x) * delta_dist_x)
    };

    let (step_y, mut side_dist_y) = if ray_dir.y < 0.0 {
        (-1, (origin.y - map_y as f32) * delta_dist_y)
    } else {
        (1, ((map_y as f32 + 1.0) - origin.y) * delta_dist_y)
    };

    let mut side = 0;
    let mut cell = '0';

    for _ in 0..1024 {
        if side_dist_x < side_dist_y {
            side_dist_x += delta_dist_x;
            map_x += step_x;
            side = 0;
        } else {
            side_dist_y += delta_dist_y;
            map_y += step_y;
            side = 1;
        }
        cell = map_at(level, map_x, map_y);
        if is_blocking(cell) || cell == 'E' { break; }
    }

    let perp_dist = if side == 0 {
        ((map_x as f32 - origin.x) + (1 - step_x) as f32 / 2.0) / ray_dir.x
    } else {
        ((map_y as f32 - origin.y) + (1 - step_y) as f32 / 2.0) / ray_dir.y
    }
    .abs()
    .max(0.0001);

    let mut wall_x = if side == 0 {
        origin.y + perp_dist * ray_dir.y
    } else {
        origin.x + perp_dist * ray_dir.x
    };
    wall_x -= wall_x.floor();

    Hit { dist: perp_dist, cell, side, wall_x }
}

fn color_for_cell(c: char, shade: f32) -> Color {
    let base = match c {
        '1' => ORANGE, '2' => GREEN, '3' => BLUE, '4' => PURPLE, 'E' => YELLOW, _ => LIGHTGRAY,
    };
    Color { r: base.r * shade, g: base.g * shade, b: base.b * shade, a: 1.0 }
}

fn draw_world(level: usize, p: &Player, assets: &Assets) {
    let sky = Color::from_rgba(80, 120, 200, 255);
    let floorc = Color::from_rgba(45, 45, 45, 255);
    draw_rectangle(0.0, 0.0, SCREEN_W, SCREEN_H / 2.0, sky);
    draw_rectangle(0.0, SCREEN_H / 2.0, SCREEN_W, SCREEN_H / 2.0, floorc);

    let origin = p.pos;

    for x in 0..RAY_STEP {
        let camera_x = 2.0 * (x as f32) / (RAY_STEP as f32) - 1.0; // -1..1
        let ray_ang = p.ang + camera_x * (FOV / 2.0);
        let ray_dir = vec2(ray_ang.cos(), ray_ang.sin());

        let hit = cast_single_ray(level, origin, ray_dir);

        let line_h = (SCREEN_H / hit.dist).min(SCREEN_H);
        let draw_start = (-line_h / 2.0 + SCREEN_H / 2.0).max(0.0);
        let draw_end = (line_h / 2.0 + SCREEN_H / 2.0).min(SCREEN_H);

        let shade = if hit.side == 1 { 0.7 } else { 1.0 };
        let col = color_for_cell(hit.cell, shade);

        let column_x = (x as f32) * (SCREEN_W / RAY_STEP as f32);
        let column_w = (SCREEN_W / RAY_STEP as f32).ceil().max(1.0);

        if let Some(tex) = assets.textures.get(&hit.cell) {
            let tex_w = tex.width();
            let src_x = (hit.wall_x * tex_w as f32).clamp(0.0, tex_w - 1.0);
            let src = Rect::new(src_x, 0.0, 1.0, tex.height());
            let params = DrawTextureParams {
                dest_size: Some(Vec2::new(column_w, draw_end - draw_start)),
                source: Some(src),
                rotation: 0.0,
                flip_x: false,
                flip_y: false,
                pivot: None,
            };
            draw_texture_ex(*tex, column_x, draw_start, col, params);
        } else {
            draw_rectangle(column_x, draw_start, column_w, draw_end - draw_start, col);
        }
    }
}

// ------------------------ Minimap + HUD + UI ------------------------
fn draw_minimap(level: usize, p: &Player) {
    let (w, h) = map_size(level);
    let ox = 10.0;
    let oy = 10.0;

    draw_rectangle(
        ox - 2.0, oy - 2.0,
        (w as f32) * MINIMAP_SCALE + 4.0,
        (h as f32) * MINIMAP_SCALE + 4.0,
        Color::from_rgba(0, 0, 0, 180),
    );

    for my in 0..h {
        for mx in 0..w {
            let cell = map_at(level, mx, my);
            let c = if is_blocking(cell) {
                Color::from_rgba(200, 200, 200, 255)
            } else if cell == 'E' {
                Color::from_rgba(255, 210, 0, 255)
            } else {
                Color::from_rgba(40, 40, 40, 255)
            };
            draw_rectangle(
                ox + mx as f32 * MINIMAP_SCALE,
                oy + my as f32 * MINIMAP_SCALE,
                MINIMAP_SCALE,
                MINIMAP_SCALE,
                c,
            );
        }
    }

    draw_circle(ox + p.pos.x * MINIMAP_SCALE, oy + p.pos.y * MINIMAP_SCALE, 2.5, RED);
    let dir = vec2(p.ang.cos(), p.ang.sin());
    draw_line(
        ox + p.pos.x * MINIMAP_SCALE, oy + p.pos.y * MINIMAP_SCALE,
        ox + (p.pos.x + dir.x * 0.8) * MINIMAP_SCALE,
        oy + (p.pos.y + dir.y * 0.8) * MINIMAP_SCALE, 1.5, YELLOW);
}

fn draw_fps() {
    let fps = get_fps();
    let col = if fps < 15 { RED } else { WHITE };
    draw_text(&format!("FPS: {}", fps), 20.0, SCREEN_H - 20.0, 24.0, col);
}

// Animación simple HUD
fn draw_hud_anim(time: f32) {
    let t = ((time * 4.0) as i32) % 2;
    let size = if t == 0 { 14.0 } else { 18.0 };
    draw_text("★", SCREEN_W - 40.0, 40.0, 40.0, GOLD);
    draw_text("Torch", SCREEN_W - 120.0, 70.0, size, WHITE);
}

// --------------------------- Lógica victoria ------------------------
fn player_reached_exit(level: usize, p: &Player) -> bool {
    let cx = p.pos.x.floor() as i32;
    let cy = p.pos.y.floor() as i32;
    map_at(level, cx, cy) == 'E'
}

// ------------------------------- MAIN -------------------------------
#[macroquad::main("Rust Ray Caster")]
async fn main() {
    request_new_screen_size(SCREEN_W, SCREEN_H);
    next_frame().await;

    let mut state = GameState::Menu;
    let mut level_idx = 0usize;
    let mut player = player_start(0); // default
    let assets = load_assets().await;

    let mut time: f32 = 0.0;
    let mut music_playing = false;

    loop {
        let dt = get_frame_time();
        time += dt;

        clear_background(BLACK);

        match state {
            GameState::Menu => {
                grab_mouse(false); // liberar mouse

                let title = "PROYECTO: RAY CASTER (Rust + macroquad)";
                let sub = "Selecciona nivel: [1] o [2]\nWASD/↑↓ moverse | Mouse/←→/Q/E rotar | ESC menú";
                let x = SCREEN_W * 0.5 - measure_text(title, None, 36, 1.0).width / 2.0;
                draw_text(title, x, 160.0, 36.0, WHITE);
                let w = measure_text(sub, None, 24, 1.0).width;
                draw_text(sub, SCREEN_W * 0.5 - w / 2.0, 220.0, 24.0, GRAY);

                if is_key_pressed(KeyCode::Key1) {
                    level_idx = 0;
                    player = player_start(level_idx);
                    state = GameState::Playing { level: level_idx };
                }
                if is_key_pressed(KeyCode::Key2) {
                    level_idx = 1;
                    player = player_start(level_idx);
                    state = GameState::Playing { level: level_idx };
                }
                if music_playing {
                    if let Some(m) = &assets.music { stop_sound(*m); }
                    music_playing = false;
                }
            }

            GameState::Playing { level } => {
                grab_mouse(true); // capturar mouse

                if !music_playing {
                    if let Some(m) = &assets.music {
                        play_sound(*m, PlaySoundParams { looped: true, volume: 0.25 });
                        music_playing = true;
                    }
                }

                handle_input(dt, &mut player, level);
                draw_world(level, &player, &assets);
                draw_minimap(level, &player);
                draw_fps();
                draw_hud_anim(time);

                if player_reached_exit(level, &player) {
                    if let Some(s) = &assets.sfx {
                        play_sound(*s, PlaySoundParams { looped: false, volume: 0.8 });
                    }
                    state = GameState::Victory;
                }

                if is_key_pressed(KeyCode::Escape) {
                    state = GameState::Menu;
                }
            }

            GameState::Victory => {
                grab_mouse(false); // liberar mouse

                let msg = "¡Nivel completado!";
                let sub = "Presiona [ENTER] para volver al menú";
                let w1 = measure_text(msg, None, 42, 1.0).width;
                draw_text(msg, SCREEN_W * 0.5 - w1 / 2.0, SCREEN_H * 0.5 - 20.0, 42.0, YELLOW);
                let w2 = measure_text(sub, None, 26, 1.0).width;
                draw_text(sub, SCREEN_W * 0.5 - w2 / 2.0, SCREEN_H * 0.5 + 20.0, 26.0, WHITE);

                if is_key_pressed(KeyCode::Enter) {
                    state = GameState::Menu;
                }
                if music_playing {
                    if let Some(m) = &assets.music { stop_sound(*m); }
                    music_playing = false;
                }
            }
        }

        next_frame().await;
    }
}
