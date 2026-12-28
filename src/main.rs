use macroquad::prelude::*;
use std::collections::VecDeque;

// # wall, P player, M watcher, K key, H wardrobe, E exit
const MAP: [&str; 11] = [
    "###########",
    "#P..#....K#",
    "#...#.###.#",
    "#.###...#.#",
    "#.....#.#.#",
    "###.###...#",
    "#H..#...###",
    "#.#...#..H#",
    "#.#####.#.#",
    "#.....M.#E#",
    "###########",
];

type Cell = (i32, i32);

fn at(c: Cell) -> u8 { MAP[c.1 as usize].as_bytes()[c.0 as usize] }
fn cell(p: Vec2) -> Cell { (p.x.floor() as i32, p.y.floor() as i32) }
fn center(c: Cell) -> Vec2 { vec2(c.0 as f32 + 0.5, c.1 as f32 + 0.5) }
fn v3(p: Vec2, y: f32) -> Vec3 { vec3(p.x, y, p.y) }

fn find(ch: u8) -> Cell {
    for y in 0..11 { for x in 0..11 { if at((x, y)) == ch { return (x, y); } } }
    (1, 1)
}

fn free(p: Vec2) -> bool {
    let r = 0.2;
    [vec2(-r, -r), vec2(r, -r), vec2(-r, r), vec2(r, r)]
        .iter().all(|o| at(cell(p + *o)) != b'#')
}

// First step of the shortest path (BFS from the goal)
fn step_to(from: Cell, to: Cell) -> Cell {
    let mut seen = [[false; 11]; 11];
    let mut q = VecDeque::from([to]);
    seen[to.1 as usize][to.0 as usize] = true;
    while let Some(c) = q.pop_front() {
        for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (c.0 + d.0, c.1 + d.1);
            if n == from { return c; }
            if at(n) != b'#' && !seen[n.1 as usize][n.0 as usize] {
                seen[n.1 as usize][n.0 as usize] = true;
                q.push_back(n);
            }
        }
    }
    from
}

struct Game { pos: Vec2, yaw: f32, enemy: Vec2, goal: Cell, key: bool, hidden: bool, night: u32 }

impl Game {
    fn new(night: u32, key: bool) -> Self {
        Game { pos: center(find(b'P')), yaw: 0.6, enemy: center(find(b'M')),
               goal: find(b'P'), key, hidden: false, night }
    }
}

#[macroquad::main("Quiet House")]
async fn main() {
    simulate_mouse_with_touch(false);
    let mut g = Game::new(1, false);
    let mut stick: Option<(u64, Vec2)> = None;
    let mut look: Option<(u64, f32)> = None;
    let mut over: Option<&str> = None;

    loop {
        let dt = get_frame_time().min(0.05);
        let (w, h) = (screen_width(), screen_height());
        let button = Rect::new(w - h * 0.3, h * 0.65, h * 0.25, h * 0.2);
        let mut input = Vec2::ZERO;
        let mut tap_button = is_key_pressed(KeyCode::E);
        let mut tapped = is_key_pressed(KeyCode::Enter);

        for t in touches() {
            let done = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
            if t.phase == TouchPhase::Started {
                tapped = true;
                if button.contains(t.position) { tap_button = true; }
                else if t.position.x < w / 2.0 { stick = Some((t.id, t.position)); }
                else { look = Some((t.id, t.position.x)); }
            }
            if let Some((id, start)) = stick {
                if id == t.id {
                    input = ((t.position - start) / (h * 0.15)).clamp_length_max(1.0);
                    input.y = -input.y;
                    if done { stick = None; input = Vec2::ZERO; }
                }
            }
            if let Some((id, x)) = look {
                if id == t.id {
                    g.yaw += (t.position.x - x) / w * 5.0;
                    look = if done { None } else { Some((id, t.position.x)) };
                }
            }
        }

        // Keyboard for testing on a computer
        let axis = |a, b| (is_key_down(a) as i32 - is_key_down(b) as i32) as f32;
        let run = if is_key_down(KeyCode::LeftShift) { 1.0 } else { 0.7 };
        let keys = vec2(axis(KeyCode::D, KeyCode::A), axis(KeyCode::W, KeyCode::S));
        if keys != Vec2::ZERO { input = keys.normalize() * run; }
        g.yaw += axis(KeyCode::Right, KeyCode::Left) * 2.0 * dt;

        let fwd = vec2(g.yaw.cos(), g.yaw.sin());
        let right = vec2(-fwd.y, fwd.x);
        let near_wardrobe = at(cell(g.pos)) == b'H';

        if over.is_none() {
            if tap_button && near_wardrobe { g.hidden = !g.hidden; }
            if !g.hidden {
                let m = (fwd * input.y + right * input.x) * 2.2 * dt;
                if free(g.pos + vec2(m.x, 0.0)) { g.pos.x += m.x; }
                if free(g.pos + vec2(0.0, m.y)) { g.pos.y += m.y; }
                // Running is loud
                if input.length() > 0.85 { g.goal = cell(g.pos); }
            }
            let dist = g.enemy.distance(g.pos);
            // Walking is heard only up close
            if !g.hidden && input.length() > 0.1 && dist < 2.5 { g.goal = cell(g.pos); }

            let here = cell(g.enemy);
            if here == g.goal && g.enemy.distance(center(here)) < 0.1 {
                // Nothing here: wander to a random free cell
                let n = (rand::gen_range(1, 10), rand::gen_range(1, 10));
                if at(n) != b'#' { g.goal = n; }
            }
            let mut next = center(step_to(here, g.goal));
            // Re-center before turning so he does not cut corners
            let off = g.enemy - center(here);
            let dir = next - center(here);
            if off.perp_dot(dir).abs() > 0.02 { next = center(here); }
            let speed = 1.1 + g.night as f32 * 0.1;
            g.enemy += (next - g.enemy).clamp_length_max(speed * dt);

            if at(cell(g.pos)) == b'K' { g.key = true; }
            if at(cell(g.pos)) == b'E' && g.key { over = Some("YOU ESCAPED! Tap to restart"); }
            if !g.hidden && g.enemy.distance(g.pos) < 0.5 {
                if g.night >= 5 { over = Some("GAME OVER. Tap to restart"); }
                else { g = Game::new(g.night + 1, g.key); }
            }
        } else if tapped {
            g = Game::new(1, false);
            over = None;
        }

        clear_background(BLACK);
        let eye = v3(g.pos, 0.6);
        set_camera(&Camera3D {
            position: eye,
            target: eye + v3(vec2(g.yaw.cos(), g.yaw.sin()), 0.0),
            up: Vec3::Y,
            ..Default::default()
        });
        // Darkness: brightness falls with distance
        let shade = |p: Vec2, r: f32, gr: f32, b: f32| {
            let k = (1.0 - p.distance(g.pos) / 6.0).clamp(0.04, 1.0);
            Color::new(r * k, gr * k, b * k, 1.0)
        };
        for y in 0..11 {
            for x in 0..11 {
                let p = center((x, y));
                draw_plane(v3(p, 0.0), vec2(0.48, 0.48), None, shade(p, 0.35, 0.25, 0.18));
                match at((x, y)) {
                    b'#' => {
                        draw_cube(v3(p, 0.6), vec3(1.0, 1.2, 1.0), None, shade(p, 0.5, 0.45, 0.4));
                        draw_cube_wires(v3(p, 0.6), vec3(1.0, 1.2, 1.0), BLACK);
                    }
                    b'H' => draw_cube_wires(v3(p, 0.5), vec3(0.8, 1.0, 0.8), BROWN),
                    b'K' if !g.key => draw_cube(v3(p, 0.3), vec3(0.2, 0.08, 0.08), None, GOLD),
                    b'E' => draw_cube(v3(p, 0.02), vec3(0.8, 0.02, 0.8), None,
                                      if g.key { GREEN } else { MAROON }),
                    _ => {}
                }
            }
        }
        let e = g.enemy;
        draw_cube(v3(e, 0.4), vec3(0.3, 0.8, 0.3), None, shade(e, 0.25, 0.35, 0.3));
        draw_cube(v3(e, 0.95), vec3(0.28, 0.28, 0.28), None, shade(e, 0.8, 0.8, 0.7));

        set_default_camera();
        let size = h * 0.06;
        let status = format!("Night {}/5   Key: {}", g.night, if g.key { "yes" } else { "no" });
        draw_text(&status, 20.0, size, size, WHITE);
        if g.hidden { draw_text("Hidden...", 20.0, size * 2.0, size, GRAY); }
        if near_wardrobe {
            draw_rectangle(button.x, button.y, button.w, button.h, Color::new(1.0, 1.0, 1.0, 0.25));
            draw_text(if g.hidden { "EXIT" } else { "HIDE" },
                      button.x + button.w * 0.2, button.y + button.h * 0.65, size, WHITE);
        }
        if let Some(msg) = over {
            draw_text(msg, w * 0.1, h * 0.5, size * 1.3, RED);
        }
        next_frame().await
    }
}
