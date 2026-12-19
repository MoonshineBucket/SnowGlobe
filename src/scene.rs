//! Fixed-resolution ASCII rasterizer. Rotation, moving particles and lighting share one loop clock.
use crate::{
    font,
    mesh::{self, smooth, v, Dot, Kind, Rng, Tone, ICE, LAMP, LANTERNS, V},
};
use std::f32::consts::{PI, TAU};

pub const COLS: usize = 108;
pub const ROWS: usize = 89;
pub const W: usize = 6 * COLS;
pub const H: usize = 9 * ROWS;
pub const PERIOD: f32 = 24.0;
const CX: f32 = 53.46;
const CY: f32 = 36.1;
const R: f32 = 230.;
const BLUE: Tone = Tone(152., 188., 219.);

#[derive(Clone, Copy)]
struct Cell {
    z: f32,
    tone: Tone,
    ch: u8,
    glow: f32,
}
const EMPTY: Cell = Cell {
    z: -20.,
    tone: Tone(0., 0., 0.),
    ch: 0,
    glow: 0.,
};

struct View {
    s: f32,
    c: f32,
}
impl View {
    fn project(&self, p: V) -> (f32, f32, f32) {
        let x = self.c * p.x + self.s * p.z;
        let z = -self.s * p.x + self.c * p.z;
        let y = p.y - 0.98;
        (
            CX + x * R / 6.,
            CY + (0.260 * z - 0.966 * y) * R / 9.,
            0.966 * z + 0.260 * y,
        )
    }
    fn light(&self, n: V) -> f32 {
        let x = self.c * n.x + self.s * n.z;
        let z = -self.s * n.x + self.c * n.z;
        (-0.53 * x + 0.71 * n.y + 0.43 * z).clamp(0., 1.)
    }
}
fn set(grid: &mut [Cell], x: i32, y: i32, z: f32, tone: Tone, ch: u8, glow: f32) {
    if (0..COLS as i32).contains(&x) && (0..ROWS as i32).contains(&y) {
        let p = &mut grid[y as usize * COLS + x as usize];
        if z >= p.z {
            *p = Cell { z, tone, ch, glow };
        }
    }
}
fn lens(x: f32, y: f32) -> (f32, f32, f32) {
    let a = (x - CX) * 6. / R;
    let b = (y - CY) * 9. / R;
    (a, b, a * a + b * b)
}

struct Star {
    x: f32,
    y: f32,
    phase: f32,
    speed: f32,
    size: f32,
    ch: u8,
}
struct Flake {
    x: f32,
    z: f32,
    p: f32,
    speed: f32,
    luma: f32,
}
struct Ground {
    x: i32,
    y: i32,
    c: f32,
    ch: u8,
}

pub struct Scene {
    grid: Vec<Cell>,
    plate: Vec<u32>,
    lens_shade: Vec<(usize, Tone)>,
    stars: Vec<Star>,
    flakes: Vec<Flake>,
    smoke: Vec<Flake>,
    floor: Vec<Ground>,
    dots: Vec<Dot>,
}
impl Scene {
    pub fn new() -> Self {
        let mut rng = Rng(0xa61e_32c5);
        let mut stars = Vec::new();
        let mut flakes = Vec::new();
        let mut smoke = Vec::new();
        let mut floor = Vec::new();
        for j in 0..458 {
            stars.push(Star {
                x: rng.f() * COLS as f32,
                y: rng.f() * ROWS as f32,
                phase: rng.f() * TAU,
                speed: if j < 256 {
                    0.
                } else {
                    1. + (rng.f() * 3.).floor()
                },
                size: rng.f(),
                ch: rng.ch(b"....,.:++*"),
            });
        }
        for _ in 0..515 {
            let a = rng.f() * TAU;
            let r = 0.885 * rng.f().sqrt();
            flakes.push(Flake {
                x: a.cos() * r,
                z: a.sin() * r,
                p: rng.f(),
                speed: 1. + (rng.f() * 4.).floor(),
                luma: rng.f(),
            });
        }
        for _ in 0..81 {
            smoke.push(Flake {
                x: rng.f() - 0.5,
                z: rng.f() - 0.5,
                p: rng.f(),
                speed: 3. + (rng.f() * 2.).floor(),
                luma: rng.f(),
            });
        }
        for y in 46..86 {
            let u = (y - 46) as f32 / 40.;
            for x in 0..COLS as i32 {
                if rng.f() > 0.55 + u * 0.21 {
                    continue;
                }
                floor.push(Ground {
                    x,
                    y,
                    c: (0.36 + 0.64 * rng.f()) * (0.39 + 0.55 * u),
                    ch: rng.ch(b"...,,.-~:"),
                });
            }
        }
        let mut plate = vec![0; W * H];
        let mut lens_shade = Vec::new();
        for y in 0..H {
            for x in 0..W {
                let i = y * W + x;
                let a = x as f32 / W as f32 - 0.51;
                let b = y as f32 / H as f32 - 0.51;
                let vignette = (1. - 2.24 * a * a - 1.09 * b * b).clamp(0., 1.);
                let horizon = (-10. * (b - 0.208).abs()).exp();
                let grain = ((x * 29 + y * 17 + (x * y) % 37) % 27) as f32 * 0.028;
                plate[i] = Tone(
                    2. + 2.8 * vignette + grain,
                    5. + 4.0 * vignette + 1.4 * horizon + grain,
                    10. + 6.2 * vignette + 3.1 * horizon + grain,
                )
                .pack();
                let (g, h, d) = lens(x as f32 / 6., y as f32 / 9.);
                if d < 1.005 {
                    let fall = (1. - d).clamp(0., 1.);
                    let edge = (1. - fall).powi(10);
                    let highlight = (-7.4 * ((g + 0.55).powi(2) + (h + 0.52).powi(2))).exp();
                    let bottom = smooth(0.61, 1., h);
                    lens_shade.push((
                        i,
                        Tone(
                            1.7 * fall + 4.4 * highlight + 3.3 * edge + bottom,
                            3.6 * fall + 8. * highlight + 6.6 * edge + 2. * bottom,
                            6. * fall + 12.6 * highlight + 10. * edge + 4.6 * bottom,
                        ),
                    ));
                }
            }
        }
        Self {
            grid: vec![EMPTY; COLS * ROWS],
            plate,
            lens_shade,
            stars,
            flakes,
            smoke,
            floor,
            dots: mesh::build(),
        }
    }

    pub fn render(&mut self, time: f32, muted: bool, paused: bool, buf: &mut [u32]) {
        let t = time.rem_euclid(PERIOD);
        let phase = t / PERIOD;
        let spin = phase * TAU;
        let outro = 1. - smooth(21.54, 23.89, t);
        let (s, c) = (2. * spin + 3.64).sin_cos();
        let camera = View { s, c };
        self.grid.fill(EMPTY);
        let g = &mut self.grid;
        for i in &self.floor {
            let w = 0.92 + 0.08 * (2. * spin + 0.2 * i.y as f32).sin();
            set(
                g,
                i.x,
                i.y,
                -9.,
                Tone(81., 115., 154.).scale(w * i.c * 0.91),
                i.ch,
                0.,
            );
        }
        for p in &self.stars {
            let y = (p.y + phase * p.speed * ROWS as f32).rem_euclid(ROWS as f32);
            let x = (p.x + 1.22 * (spin * (1. + p.speed) + p.phase).sin()).rem_euclid(COLS as f32);
            let tw = 0.80 + 0.20 * (spin * 2. + p.phase).cos();
            let (_, _, d) = lens(x, y);
            let glass = if d < 1. {
                1. - 0.39 * smooth(1.2, 3.8, t) * outro
            } else {
                1.
            };
            let fade = 1. - smooth(74., 89., y) * 0.63;
            set(
                g,
                x as i32,
                y as i32,
                -8.,
                ICE.scale((0.22 + 0.81 * p.size) * tw * glass * fade),
                p.ch,
                if p.ch == b'*' || p.ch == b'+' {
                    0.21 * p.size
                } else {
                    0.
                },
            );
        }
        pedestal(g, t, spin, outro);
        for d in &self.dots {
            if t < d.from || outro < 0.003 {
                continue;
            }
            let (x, y, z) = camera.project(d.p);
            if lens(x, y).2 >= 0.996 {
                continue;
            }
            let from = smooth(d.from, d.from + 0.51, t);
            let light = camera.light(d.n);
            let edge = (1. - smooth(d.from, d.from + 0.23, t)) * 0.37;
            let n = (d.fleck - 0.5).abs();
            let mut k = 0.68 + 0.39 * light - 0.16 * n;
            let mut hue = d.color;
            let mut ch = d.ch;
            let mut glow = 0.;
            match d.kind {
                Kind::Snow => {
                    k = 0.74 + 0.21 * light;
                }
                Kind::Wall => {
                    k = 0.86 + 0.45 * light;
                }
                Kind::Roof => {
                    let frost = smooth(11.9, 15.3, t) * 0.91;
                    let snow = smooth(d.fleck - 0.05, d.fleck + 0.08, frost);
                    let color = ICE.mix(Tone(188., 208., 226.), d.fleck * 0.68);
                    hue = hue.mix(color, snow);
                    if snow > 0.57 {
                        ch = if d.fleck < 0.26 {
                            b'*'
                        } else if d.fleck < 0.51 {
                            b'+'
                        } else {
                            b'~'
                        };
                    }
                    k = 0.72 + 0.42 * light;
                }
                Kind::Fir => {
                    let frost = smooth(12.7, 16.3, t);
                    if d.fleck > 0.93 - 0.05 * frost {
                        hue = hue.mix(ICE, 0.66 * frost);
                    }
                    k = 0.58 + 0.42 * light;
                }
                Kind::Lit => {
                    let tw =
                        0.92 + 0.12 * (spin * 8. + 5. * d.p.x + 4. * d.p.z + 2.0 * d.fleck).cos();
                    k = tw * 1.09;
                    glow = 0.39 + 0.27 * d.fleck;
                }
                Kind::Detail => {}
            }
            if d.kind != Kind::Lit {
                hue = hue.mix(LAMP, edge);
            }
            set(
                g,
                x.round() as i32,
                y.round() as i32,
                z,
                hue.scale(k * from * outro),
                ch,
                (glow + 0.17 * edge) * from * outro,
            );
        }
        let plume = smooth(10.49, 13.25, t) * outro;
        if plume > 0.01 {
            for p in &self.smoke {
                let q = (p.p + phase * p.speed).fract();
                let spread = 0.10 + q * 0.30;
                let x =
                    0.31 + p.x * spread - 0.23 * q * q + 0.061 * q * (spin * 2. + q * 10.).sin();
                let z = -0.151 + p.z * spread + 0.04 * q;
                let y = 1.237 + 0.440 * q;
                let (px, py, dep) = camera.project(v(x, y, z));
                if lens(px, py).2 > 0.83 {
                    continue;
                }
                let a = plume
                    * smooth(0., 0.14, q)
                    * (1. - smooth(0.58, 1., q))
                    * (0.53 + 0.47 * p.luma);
                set(
                    g,
                    px.round() as i32,
                    py.round() as i32,
                    dep,
                    BLUE.scale(a * 0.57),
                    if p.luma > 0.63 {
                        b'o'
                    } else if p.luma > 0.4 {
                        b':'
                    } else {
                        b'.'
                    },
                    0.075 * a,
                );
            }
        }
        let flurry = smooth(10.5, 13.75, t) * outro;
        if flurry > 0.01 {
            for p in &self.flakes {
                let u = (p.p + phase * p.speed).fract();
                let wind = 0.055 + 0.066 * (spin - 0.6).cos().abs();
                let x = p.x + (spin * 2. + p.z * 8.0 + u * 7.0).sin() * wind;
                let z = p.z + (spin * 3. + p.x * 5.0 + u * 6.0).cos() * wind * 0.62;
                let r = x * x + z * z;
                if r > 0.917 {
                    continue;
                }
                let half = (0.957 - r).sqrt();
                let high = 0.98 + half;
                let low = (0.98 - half).max(0.372);
                let y = high + (low - high) * u;
                let (px, py, dep) = camera.project(v(x, y, z));
                if lens(px, py).2 > 0.973 {
                    continue;
                }
                let born = smooth(0.01, 0.12, u) * (1. - smooth(0.85, 1., u));
                let bright = flurry * born * (0.27 + 0.70 * p.luma) * (0.71 + 0.29 * dep);
                let (ch, glow) = if p.luma > 0.91 {
                    (b'*', 0.205)
                } else if p.luma > 0.76 {
                    (b'+', 0.105)
                } else {
                    (b'.', 0.)
                };
                set(
                    g,
                    px.round() as i32,
                    py.round() as i32,
                    dep,
                    ICE.scale(bright),
                    ch,
                    glow * bright,
                );
            }
        }
        let glass = smooth(0.89, 3.82, t) * outro;
        rim(g, t, spin, outro);
        buf.copy_from_slice(&self.plate);
        if glass > 0.01 {
            for &(i, c) in &self.lens_shade {
                add(buf, i, c, glass);
            }
        }
        for (i, p) in g.iter().enumerate() {
            if p.ch == 0 {
                continue;
            }
            let x = (i % COLS * 6) as i32;
            let y = (i / COLS * 9) as i32;
            if p.glow > 0.061 {
                bloom(buf, x + 2, y + 3, p.tone, p.glow);
            }
            glyph(buf, x, y, p.ch, p.tone);
        }
        let title = b"LET IT SNOW";
        let spacing = 18;
        for (i, &ch) in title.iter().enumerate() {
            let show = smooth(14.55 + i as f32 * 0.168, 15.05 + i as f32 * 0.168, t) * outro;
            if show > 0. {
                let x =
                    (W as i32 - ((title.len() - 1) as i32 * spacing + 5)) / 2 + i as i32 * spacing;
                let c = LANTERNS[i % LANTERNS.len()]
                    .scale(show * (0.93 + 0.07 * (spin * 2. + i as f32).cos()));
                glyph(buf, x, 78 * 9, ch, c);
                if ch != b' ' {
                    bloom(buf, x + 2, 78 * 9 + 3, c, 0.56 * show);
                }
            }
        }
        let clock = format!("T {:05.2}s", t);
        line(
            buf,
            W as i32 - 12 - clock.len() as i32 * 6,
            10,
            clock.as_bytes(),
            Tone(149., 172., 191.),
        );
        line(
            buf,
            12,
            H as i32 - 20,
            b"WINTER / ASCII",
            Tone(105., 132., 154.),
        );
        let status = if paused {
            b"SPACE: RESUME".as_slice()
        } else if muted {
            b"M: SOUND OFF".as_slice()
        } else {
            b"M: SOUND ON".as_slice()
        };
        line(
            buf,
            W as i32 - 12 - status.len() as i32 * 6,
            H as i32 - 20,
            status,
            Tone(124., 147., 167.),
        );
    }
}

fn pedestal(grid: &mut [Cell], t: f32, spin: f32, outro: f32) {
    // Polished walnut, oval upper face, crown and engraved brass band.
    let ready = smooth(0.04, 2.52, t);
    let detail = smooth(0.71, 2.60, t);
    if ready < 0.001 || outro < 0.001 {
        return;
    }
    let rx = 29.6 + 0.39 * (spin * 2.).cos();
    for j in 57..80 {
        for i in 20..89 {
            let x = (i as f32 - CX) / rx;
            let y = j as f32;
            let fold = (1. - x * x).max(0.).sqrt();
            let top = 62.9 - 4.9 * fold;
            let end = 73.0 + 4.7 * fold;
            let outer = 1. - 0.080 * smooth(72.0, 77.5, y) + 0.029 * smooth(64.5, 68.3, y);
            if x.abs() > outer || y < top || y > end {
                continue;
            }
            let front = 62.9 + 4.9 * fold;
            let hatch = (i * 17 + j * 31 + i * j * 7) % 41;
            let wave = ((i as f32 * 0.29) + (j as f32 * 1.52).sin() * 0.76).cos();
            let light =
                (0.49 + 0.45 * fold - 0.19 * x + 0.10 * (hatch as f32 / 41.) + 0.081 * wave)
                    .clamp(0.31, 1.3);
            let wood = Tone(164., 111., 76.).mix(Tone(194., 114., 69.), 0.5 + 0.5 * wave);
            let edge = (y - front).abs();
            let band = y - (front + 2.1);
            let from_bottom = (end - y) / 20.2;
            let enable = smooth(from_bottom - 0.07, from_bottom + 0.21, ready) * outro;
            let mut hue = wood.scale(light);
            let mut ch = if j % 3 == 0 {
                b'='
            } else if hatch < 10 {
                b'%'
            } else if hatch < 21 {
                b':'
            } else {
                b'#'
            };
            if y <= front {
                hue = wood.scale((0.52 + 0.40 * detail) * light);
                ch = if hatch < 20 { b'.' } else { b'-' };
                if x * x + ((y - 62.8) / 4.85).powi(2) > 0.78 {
                    hue = wood.mix(Tone(208., 145., 81.), detail * 0.61).scale(light);
                    ch = b'=';
                }
            }
            if edge < 0.44 || band.abs() < 0.65 {
                hue = LAMP
                    .mix(Tone(184., 129., 72.), 0.25 + 0.46 * (1. - fold))
                    .scale((0.7 + 0.24 * light) * detail);
                ch = if hatch < 15 { b'*' } else { b'=' };
            } else if (band - 1.14).abs() < 0.44 || (end - y) < 0.66 {
                hue = Tone(200., 141., 84.).scale(light * 0.70);
                ch = b'-';
            }
            if enable > 0.015 {
                set(
                    grid,
                    i,
                    j,
                    -6.,
                    hue.scale(enable),
                    ch,
                    if band.abs() < 0.65 { 0.2 * enable } else { 0. },
                );
            }
        }
    }
    let open = smooth(0.03, 0.98, t) * (1. - smooth(0.91, 2.50, t)) * outro;
    if open > 0.01 {
        for k in 0..256 {
            let a = TAU * k as f32 / 256.;
            let x = (CX + 29.5 * a.cos()).round() as i32;
            let y = (63.8 + (4.5 + 1.4 * ready) * a.sin()).round() as i32;
            set(
                grid,
                x,
                y,
                -4.,
                BLUE.mix(LAMP, ready).scale(open * (0.73 + 0.24 * a.sin())),
                b'+',
                0.21 * open,
            );
        }
    }
}
fn rim(grid: &mut [Cell], t: f32, spin: f32, outro: f32) {
    let reveal = smooth(0.77, 3.98, t);
    if outro < 0.004 {
        return;
    }
    for y in 8..65 {
        for x in 12..96 {
            let (u, w, d) = lens(x as f32, y as f32);
            let r = d.sqrt();
            let p = (1. - w) * 0.5;
            let show = smooth(p - 0.085, p + 0.065, reveal) * outro;
            if show <= 0.01 {
                continue;
            }
            if (r - 1.).abs() < 0.012 {
                let hi = ((-4.1 * ((u + 0.70).powi(2) + (w + 0.65).powi(2))).exp()).clamp(0., 1.);
                let flash = (1. - smooth(p, p + 0.14, reveal)) * (1. - smooth(0.93, 1., reveal));
                let intensity = 0.56
                    + 0.37 * hi
                    + 0.22 * (w + 1.) * 0.34
                    + (0.067 * (spin * 2. + 4. * u + 3. * w).cos());
                let col = BLUE
                    .mix(ICE, hi * 0.60 + 0.18 * flash)
                    .scale((intensity + 0.24 * flash) * show);
                let ch = if w.abs() < 0.28 {
                    b'|'
                } else if u.abs() < 0.27 {
                    if w > 0. {
                        b'_'
                    } else {
                        b'-'
                    }
                } else if (u * w) > 0. {
                    b'/'
                } else {
                    b'\\'
                };
                set(grid, x, y, 1.5, col, ch, show * (0.11 + 0.21 * hi));
            }
            if r > 0.923
                && r < 0.959
                && u < -0.44
                && (-0.80..-0.25).contains(&w)
                && (x + y) % 3 != 0
            {
                let glint = smooth(-0.88, -0.62, w) * (1. - smooth(-0.49, -0.22, w));
                set(
                    grid,
                    x,
                    y,
                    1.6,
                    ICE.scale((0.29 + 0.1 * (spin * 2. + 5. * w).cos()) * show * glint),
                    if (y % 7) == 0 { b'+' } else { b'.' },
                    0.1 * show * glint,
                );
            }
            if r > 0.957 && r < 0.981 && u > 0.19 && w > 0.35 && (x + y) % 5 > 1 {
                set(grid, x, y, 1.5, BLUE.scale(0.43 * show), b'.', 0.);
            }
        }
    }
    let edge_y = CY + R / 9.;
    let rimline = smooth(2.42, 3.97, t) * outro;
    if rimline > 0.003 {
        for k in 0..162 {
            let q = (k as f32 / 161. - 0.5) * 2.;
            let x = (CX + q * 15.).round() as i32;
            let y = (edge_y + 1.4 * (1. - q * q) + 0.3).round() as i32;
            let col = BLUE
                .mix(Tone(238., 191., 109.), 0.15)
                .scale(rimline * (0.55 + 0.15 * (PI * q).cos()));
            set(
                grid,
                x,
                y,
                1.72,
                col,
                if k % 17 < 4 { b'+' } else { b'_' },
                0.12 * rimline,
            );
        }
    }
}
fn glyph(buf: &mut [u32], x: i32, y: i32, ch: u8, c: Tone) {
    let rgb = c.pack();
    let bits = font::pattern(ch);
    for (dy, row) in bits.iter().enumerate() {
        let yy = y + dy as i32;
        if !(0..H as i32).contains(&yy) {
            continue;
        }
        for dx in 0..5 {
            let xx = x + dx;
            if row >> (4 - dx) & 1 != 0 && (0..W as i32).contains(&xx) {
                buf[yy as usize * W + xx as usize] = rgb;
            }
        }
    }
}
fn line(buf: &mut [u32], x: i32, y: i32, text: &[u8], c: Tone) {
    for (i, &ch) in text.iter().enumerate() {
        glyph(buf, x + i as i32 * 6, y, ch, c);
    }
}
fn add(buf: &mut [u32], i: usize, c: Tone, a: f32) {
    let px = buf[i];
    let r = (((px >> 16) & 255) as f32 + c.0 * a).min(255.) as u32;
    let g = (((px >> 8) & 255) as f32 + c.1 * a).min(255.) as u32;
    let b = ((px & 255) as f32 + c.2 * a).min(255.) as u32;
    buf[i] = (r << 16) | (g << 8) | b;
}
fn bloom(buf: &mut [u32], x: i32, y: i32, c: Tone, a: f32) {
    for dy in -5..=5 {
        for dx in -5..=5 {
            let r = dx * dx + dy * dy;
            let px = x + dx;
            let py = y + dy;
            if r <= 27 && (0..W as i32).contains(&px) && (0..H as i32).contains(&py) {
                add(
                    buf,
                    py as usize * W + px as usize,
                    c,
                    a * 0.16 * (1. - r as f32 / 28.),
                );
            }
        }
    }
}
