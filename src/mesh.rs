//! Geometry and surface materials for the miniature scene. All models are procedural.
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
pub fn v(x: f32, y: f32, z: f32) -> V {
    V { x, y, z }
}

#[derive(Clone, Copy, Default)]
pub struct Tone(pub f32, pub f32, pub f32);
impl Tone {
    pub fn scale(self, a: f32) -> Self {
        Self(self.0 * a, self.1 * a, self.2 * a)
    }
    pub fn mix(self, b: Self, a: f32) -> Self {
        Self(
            self.0 + (b.0 - self.0) * a,
            self.1 + (b.1 - self.1) * a,
            self.2 + (b.2 - self.2) * a,
        )
    }
    pub fn pack(self) -> u32 {
        ((self.0.clamp(0., 255.) as u32) << 16)
            | ((self.1.clamp(0., 255.) as u32) << 8)
            | self.2.clamp(0., 255.) as u32
    }
}
pub const ICE: Tone = Tone(206., 229., 245.);
pub const LAMP: Tone = Tone(255., 210., 119.);
pub const LANTERNS: [Tone; 6] = [
    Tone(255., 115., 92.),
    Tone(255., 207., 130.),
    Tone(96., 217., 157.),
    Tone(114., 161., 254.),
    Tone(248., 186., 84.),
    Tone(255., 108., 121.),
];

pub struct Rng(pub u32);
impl Rng {
    pub fn f(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / 16_777_216.
    }
    pub fn ch(&mut self, choices: &[u8]) -> u8 {
        choices[(self.f() * choices.len() as f32) as usize]
    }
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Snow,
    Wall,
    Roof,
    Fir,
    Lit,
    Detail,
}
pub struct Dot {
    pub p: V,
    pub n: V,
    pub color: Tone,
    pub ch: u8,
    pub from: f32,
    pub fleck: f32,
    pub kind: Kind,
}
struct Model {
    dots: Vec<Dot>,
    rng: Rng,
}
impl Model {
    fn add(&mut self, p: V, n: V, color: Tone, chars: &[u8], from: f32, kind: Kind) {
        let ch = self.rng.ch(chars);
        self.dots.push(Dot {
            p,
            n,
            color,
            ch,
            from,
            fleck: self.rng.f(),
            kind,
        });
    }
    fn platform(&mut self) {
        // Snow lies in the lower spherical cap. Blue glyphs on the exposed curved lip.
        for _ in 0..10_900 {
            let a = TAU * self.rng.f();
            let r = 0.805 * self.rng.f().sqrt();
            let x = a.cos() * r;
            let z = a.sin() * r;
            let y = 0.347 + 0.012 * (8.4 * x + 5.2 * z).cos() + 0.009 * self.rng.f();
            let path = (-0.09..0.084).contains(&x) && z > 0.27;
            let mut hue = if path {
                Tone(176., 165., 144.)
            } else {
                Tone(126., 156., 184.)
            };
            if x * x + (z - 0.29).powi(2) < 0.14 {
                hue = hue.mix(Tone(173., 170., 157.), 0.45);
            }
            let color = hue.mix(ICE, self.rng.f() * 0.48);
            self.add(
                v(x, y, z),
                v(0., 1., 0.),
                color,
                if path { b":.-~" } else { b"..:,~*" },
                3.25 + 1.16 * r,
                Kind::Snow,
            );
        }
        for ring in 0..15 {
            let u = ring as f32 / 14.;
            let y = 0.105 + u * 0.25;
            let r = (1. - (y - 0.98).powi(2)).max(0.).sqrt() * 0.98;
            for k in 0..260 {
                let a = TAU * k as f32 / 260.;
                let color =
                    Tone(57., 84., 116.).mix(Tone(135., 164., 186.), u * 0.7 + self.rng.f() * 0.25);
                self.add(
                    v(a.cos() * r, y, a.sin() * r),
                    v(a.cos(), -0.4, a.sin()),
                    color,
                    b".:,.-*",
                    3.05 + 0.93 * u,
                    Kind::Snow,
                );
            }
        }
    }
    fn cabin(&mut self) {
        let start = self.dots.len();
        let (xmin, xmax, zmin, zmax) = (-0.442, 0.442, -0.309, 0.309);
        for side in 0..4 {
            let len = if side % 2 == 0 { 92 } else { 70 };
            for row in 0..49 {
                for col in 0..len {
                    let u = col as f32 / (len - 1) as f32;
                    let h = row as f32 / 48.;
                    let y = 0.353 + h * 0.400;
                    let x = xmin + (xmax - xmin) * u;
                    let z = zmin + (zmax - zmin) * u;
                    let (p, n) = match side {
                        0 => (v(x, y, zmax), v(0., 0., 1.)),
                        1 => (v(xmax, y, z), v(1., 0., 0.)),
                        2 => (v(x, y, zmin), v(0., 0., -1.)),
                        _ => (v(xmin, y, z), v(-1., 0., 0.)),
                    };
                    let log = (h * 9.).fract();
                    let gr = 0.50 + 0.29 * (log * std::f32::consts::PI).sin() + 0.16 * self.rng.f();
                    let mut color = Tone(169., 108., 59.).scale(gr);
                    let mut glyphs: &[u8] = if log < 0.16 { b"-=_" } else { b".::#=-+%" };
                    let mut lit = false;
                    if u < 0.05 || u > 0.95 {
                        color = Tone(223., 179., 119.).scale(0.66 + 0.31 * gr);
                        glyphs = b"#=@";
                    }
                    let near = if side == 0 || side == 2 {
                        (u - 0.235).abs().min((u - 0.761).abs())
                    } else {
                        (u - 0.50).abs() * 0.76
                    };
                    if near < 0.113 && (0.32..0.83).contains(&h) {
                        if !(0.365..0.782).contains(&h) || near > 0.091 {
                            color = Tone(213., 167., 106.);
                            glyphs = b"#=[]";
                        } else if ((near < 0.013) || (h - 0.58).abs() < 0.031)
                            && self.rng.f() < 0.95
                        {
                            color = Tone(98., 63., 30.);
                            glyphs = b"+=|";
                        } else {
                            color = LAMP.mix(Tone(255., 143., 56.), self.rng.f() * 0.58);
                            glyphs = b".*:;+";
                            lit = true;
                        }
                    }
                    if side == 0 && (0.402..0.601).contains(&u) && h < 0.703 {
                        let frame = (u - 0.50).abs() > 0.079 || h > 0.649;
                        color = if frame {
                            Tone(181., 123., 58.)
                        } else {
                            Tone(107., 67., 42.).scale(0.71 + 0.29 * self.rng.f())
                        };
                        glyphs = if frame { b"=|#" } else { b":|." };
                        if (u - 0.547).abs() < 0.022 && (h - 0.36).abs() < 0.049 {
                            color = LAMP;
                            glyphs = b"*o";
                            lit = true;
                        }
                    }
                    self.add(
                        p,
                        n,
                        color,
                        glyphs,
                        5.05 + 2.6 * h + 0.20 * u,
                        if lit { Kind::Lit } else { Kind::Wall },
                    );
                }
            }
        }
        // Gable walls beneath the ridge, and staggered roof tiles on two sloped planes.
        for side in [-1., 1.] {
            for j in 0..40 {
                for k in 0..71 {
                    let u = j as f32 / 39.;
                    let z = (k as f32 / 70. - 0.5) * 0.622;
                    let ymax = 0.753 + 0.26 * (1. - (z / 0.331).abs());
                    let y = 0.751 + u * (ymax - 0.751);
                    let color = Tone(163., 102., 60.).scale(0.58 + 0.35 * ((y * 80.).fract()));
                    self.add(
                        v(side * 0.442, y, z),
                        v(side, 0., 0.),
                        color,
                        b"-:==+",
                        7.24 + u * 0.88,
                        Kind::Wall,
                    );
                }
            }
            for j in 0..50 {
                for k in 0..104 {
                    let u = j as f32 / 49.;
                    let x = (k as f32 / 103. - 0.5) * 1.012;
                    let z = side * 0.364 * u;
                    let y = 1.018 - 0.264 * u + 0.006 * ((u * 12.).fract() - 0.45);
                    let row = (u * 12.).fract();
                    let k2 = self.rng.f();
                    let color = Tone(158., 80., 57.)
                        .mix(Tone(235., 134., 85.), if row < 0.17 { 0.29 } else { 0.0 })
                        .scale(0.61 + 0.39 * k2);
                    self.add(
                        v(x, y, z),
                        v(0., 0.76, side * 0.64),
                        color,
                        if row < 0.18 { b"=~+" } else { b"^:.=-" },
                        7.79 + (1. - u) * 1.38 + 0.14 * k2,
                        Kind::Roof,
                    );
                }
            }
        }
        self.cuboid(
            v(0.22, 0.88, -0.192),
            v(0.343, 1.151, -0.082),
            Tone(151., 137., 131.),
            9.08,
            b"oO#:%",
            Kind::Wall,
        );
        self.cuboid(
            v(0.202, 1.123, -0.209),
            v(0.36, 1.158, -0.066),
            Tone(172., 156., 148.),
            9.24,
            b"#=:",
            Kind::Wall,
        );
        // Wooden doorstep.
        self.cuboid(
            v(-0.15, 0.342, 0.296),
            v(0.15, 0.403, 0.446),
            Tone(153., 118., 83.),
            6.65,
            b"=o:",
            Kind::Wall,
        );
        for side in 0..4 {
            let span = if side % 2 == 0 { 0.932 } else { 0.645 };
            for k in 0..125 {
                let t = k as f32 / 124.;
                let h = 0.740 - 0.070 * (1. - (2. * t - 1.).powi(2));
                let xz = (t - 0.5) * span;
                let (p, n) = match side {
                    0 => (v(xz, h, 0.338), v(0., 0., 1.)),
                    1 => (v(0.465, h, xz), v(1., 0., 0.)),
                    2 => (v(xz, h, -0.338), v(0., 0., -1.)),
                    _ => (v(-0.465, h, xz), v(-1., 0., 0.)),
                };
                if k % 13 < 3 {
                    let c = LANTERNS[(k / 13 + side * 2) % LANTERNS.len()];
                    self.add(p, n, c, b"*+o", 10.35 + t * 1.03, Kind::Lit);
                    self.add(
                        v(p.x, p.y - 0.012, p.z),
                        n,
                        c,
                        b"o*",
                        10.35 + t * 1.03,
                        Kind::Lit,
                    );
                } else {
                    self.add(
                        p,
                        n,
                        Tone(108., 85., 60.),
                        b".--",
                        10.25 + t * 1.03,
                        Kind::Detail,
                    );
                }
            }
        }
        // The end grain and little amber lanterns outline the front corners.
        for x in [-0.437, 0.437] {
            for z in [-0.304, 0.304] {
                for j in 0..50 {
                    let h = j as f32 / 49.;
                    let y = 0.354 + h * 0.398;
                    for k in 0..44 {
                        let a = k as f32 / 44. * TAU;
                        let warm = Tone(231., 174., 110.).scale(0.66 + 0.32 * ((h * 9.).fract()));
                        self.add(
                            v(x + 0.039 * a.cos(), y, z + 0.039 * a.sin()),
                            v(a.cos(), 0., a.sin()),
                            warm,
                            if j % 5 == 0 { b"=-#" } else { b"o#%+" },
                            5.06 + 2.55 * h,
                            Kind::Wall,
                        );
                    }
                }
            }
        }
        for x in [-0.369, 0.369] {
            self.cuboid(
                v(x - 0.017, 0.616, 0.320),
                v(x + 0.017, 0.664, 0.355),
                LAMP,
                10.36,
                b"*o+",
                Kind::Lit,
            );
        }
        for d in &mut self.dots[start..] {
            d.p.x *= 1.105;
            d.p.z *= 1.105;
            d.p.y = 0.353 + (d.p.y - 0.353) * 1.105;
        }
    }

    fn cuboid(&mut self, lo: V, hi: V, color: Tone, from: f32, chars: &[u8], kind: Kind) {
        let size = [hi.x - lo.x, hi.y - lo.y, hi.z - lo.z];
        let base = [lo.x, lo.y, lo.z];
        for normal in 0..3 {
            let a = (normal + 1) % 3;
            let b = (normal + 2) % 3;
            let na = (size[a] / 0.008).ceil() as usize + 1;
            let nb = (size[b] / 0.008).ceil() as usize + 1;
            for f in [0., 1.] {
                for ia in 0..na {
                    for ib in 0..nb {
                        let mut p = base;
                        let mut n = [0.; 3];
                        n[normal] = 2. * f - 1.;
                        p[normal] += size[normal] * f;
                        p[a] += size[a] * ia as f32 / (na - 1) as f32;
                        p[b] += size[b] * ib as f32 / (nb - 1) as f32;
                        let tint = color.scale(0.73 + 0.27 * self.rng.f());
                        self.add(
                            v(p[0], p[1], p[2]),
                            v(n[0], n[1], n[2]),
                            tint,
                            chars,
                            from,
                            kind,
                        );
                    }
                }
            }
        }
    }
    fn tree(&mut self, x: f32, z: f32, h: f32, radius: f32, born: f32) {
        self.cuboid(
            v(x - 0.025, 0.336, z - 0.022),
            v(x + 0.025, 0.474, z + 0.022),
            Tone(107., 76., 45.),
            born,
            b"#||",
            Kind::Detail,
        );
        for j in 0..76 {
            let u = j as f32 / 76.;
            for k in 0..95 {
                let a = TAU * (k as f32 + 0.61 * self.rng.f()) / 95.;
                let wave = (u * 5.2 + 0.077 * (a * 5.).cos()).rem_euclid(1.);
                let r = radius
                    * (1. - u).powf(0.85)
                    * (0.71 + 0.28 * (1. - wave).powi(3))
                    * (0.78 + 0.25 * self.rng.f());
                let p = v(x + a.cos() * r, 0.395 + h * u, z + a.sin() * r);
                let n = v(a.cos(), 0.22, a.sin());
                let tint = Tone(45., 137., 90.).mix(Tone(100., 217., 141.), self.rng.f() * 0.97);
                self.add(
                    p,
                    n,
                    tint,
                    if wave < 0.19 { b"*xv%" } else { b"/xv+wo" },
                    born + 0.615 * u,
                    Kind::Fir,
                );
            }
        }
    }
    fn ball(&mut self, c: V, radius: f32, color: Tone, from: f32, chars: &[u8], kind: Kind) {
        let count = (radius * radius * 240_000.) as usize + 32;
        for i in 0..count {
            let y = 1. - 2. * (i as f32 + 0.5) / (count as f32);
            let a = i as f32 * 2.3999631;
            let r = (1. - y * y).sqrt();
            let n = v(a.cos() * r, y, a.sin() * r);
            let p = v(c.x + radius * n.x, c.y + radius * n.y, c.z + radius * n.z);
            self.add(p, n, color, chars, from, kind);
        }
    }
    fn snowman(&mut self) {
        let x = -0.353;
        let z = 0.559;
        for (y, r, t) in [
            (0.427, 0.091, 10.48),
            (0.553, 0.069, 10.83),
            (0.644, 0.054, 11.1),
        ] {
            self.ball(
                v(x, y, z),
                r,
                Tone(221., 237., 249.),
                t,
                b"oO#%+",
                Kind::Snow,
            );
        }
        for (dx, y, dz, r) in [
            (-0.018, 0.654, 0.051, 0.010),
            (0.019, 0.654, 0.051, 0.010),
            (0., 0.565, 0.068, 0.009),
            (0., 0.527, 0.066, 0.009),
        ] {
            self.ball(
                v(x + dx, y, z + dz),
                r,
                Tone(30., 27., 28.),
                11.12,
                b"o+",
                Kind::Detail,
            );
        }
        self.ball(
            v(x + 0.003, 0.637, z + 0.061),
            0.015,
            Tone(244., 145., 55.),
            11.1,
            b"o*",
            Kind::Lit,
        );
        for j in 0..22 {
            for k in 0..110 {
                let u = j as f32 / 21.;
                let a = TAU * k as f32 / 110.;
                let r = if u < 0.33 { 0.075 } else { 0.047 };
                let y = 0.689 + 0.055 * u;
                self.add(
                    v(x + r * a.cos(), y, z + r * a.sin()),
                    v(a.cos(), 0., a.sin()),
                    if u < 0.44 {
                        Tone(149., 63., 64.)
                    } else {
                        Tone(102., 109., 128.)
                    },
                    b"o#=",
                    11.20 + 0.12 * u,
                    Kind::Detail,
                );
            }
        }
        for k in 0..270 {
            let af = TAU * k as f32 / 270.;
            let r = 0.058;
            let shift = self.rng.f();
            self.add(
                v(x + r * af.cos(), 0.606 + 0.015 * shift, z + r * af.sin()),
                v(af.cos(), 0., af.sin()),
                Tone(225., 68., 75.),
                b"#=+",
                11.13,
                Kind::Detail,
            );
        }
        for side in [-1., 1.] {
            for k in 0..75 {
                let u = k as f32 / 74.;
                let arm = v(
                    x + side * (0.05 + u * 0.097),
                    0.554 + 0.047 * u,
                    z + 0.024 * u,
                );
                self.add(
                    arm,
                    v(0., 0., 1.),
                    Tone(129., 90., 64.),
                    b"/-\\",
                    11.16,
                    Kind::Detail,
                );
            }
        }
    }
}

pub fn build() -> Vec<Dot> {
    let mut m = Model {
        dots: Vec::new(),
        rng: Rng(0x1af6_a8b9),
    };
    m.platform();
    m.cabin();
    m.tree(-0.660, 0.019, 0.449, 0.176, 8.95);
    m.tree(0.637, 0.092, 0.438, 0.173, 9.37);
    m.tree(0.557, -0.332, 0.336, 0.127, 9.19);
    m.snowman();
    m.dots
}
