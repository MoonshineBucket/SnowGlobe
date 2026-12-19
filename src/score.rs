//! Snow at the Window: an original 6/8 celesta, bell and soft-key piece.
//! Events and delay tails wrap on the same 24-second clock as the scene.
use std::f32::consts::TAU;

pub const RATE: usize = 44_100;
pub const FRAMES: usize = RATE * 24;
const BEAT: f32 = 1. / 3.;
const CHORDS: [[i32; 5]; 12] = [
    [43, 55, 59, 62, 69],
    [42, 54, 57, 62, 66],
    [40, 55, 59, 62, 67],
    [36, 55, 59, 64, 67],
    [47, 55, 62, 67, 71],
    [45, 57, 60, 64, 67],
    [38, 57, 62, 66, 69],
    [43, 55, 59, 62, 67],
    [40, 55, 59, 62, 67],
    [36, 55, 59, 64, 67],
    [38, 54, 57, 60, 69],
    [43, 55, 59, 62, 67],
];
const MELODY: [&[(i32, f32)]; 12] = [
    &[(79, 0.), (74, 1.15), (76, 2.1), (83, 3.8)],
    &[(81, 0.55), (78, 2.65), (74, 4.35)],
    &[(71, 0.), (76, 0.96), (79, 2.53), (78, 4.6)],
    &[(76, 0.48), (72, 2.87)],
    &[(74, 0.), (79, 1.2), (83, 2.80), (86, 4.30)],
    &[(84, 0.45), (81, 2.65), (76, 4.40)],
    &[(74, 0.), (76, 1.7), (78, 2.92), (81, 4.47)],
    &[(79, 0.16), (74, 3.25)],
    &[(83, 0.05), (79, 1.4), (76, 2.97), (74, 4.68)],
    &[(76, 0.5), (79, 2.17), (84, 4.45)],
    &[(81, 0.), (78, 2.0), (74, 3.74), (69, 5.02)],
    &[(71, 0.05), (74, 1.86), (67, 4.32)],
];
enum Voice {
    Celesta,
    Keys,
    Pad,
    Bell,
}
fn add(b: &mut [[f32; 2]], at: f32, midi: i32, voice: Voice, volume: f32, pan: f32, length: f32) {
    let pitch = 440. * 2f32.powf((midi as f32 - 69.) / 12.);
    let speed = pitch * TAU / RATE as f32;
    let mut pos = ((at * RATE as f32).round() as usize) % FRAMES;
    let n = (length * RATE as f32).round() as usize;
    let stereo = [
        ((1. - pan) * 0.5).sqrt() * volume,
        ((1. + pan) * 0.5).sqrt() * volume,
    ];
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let p = i as f32 * speed;
        let attack = 1. - (-t * 143.).exp();
        let decay = ((length - t) / 0.094).clamp(0., 1.);
        let y = match voice {
            Voice::Celesta => {
                attack
                    * ((-t * 2.00).exp() * p.sin()
                        + 0.44 * (-t * 4.4).exp() * (p * 2.004).sin()
                        + 0.17 * (-t * 7.0).exp() * (p * 4.017).sin()
                        + 0.062 * (-t * 13.0).exp() * (p * 6.084).sin())
            }
            Voice::Keys => {
                (1. - (-t * 54.0).exp())
                    * (-t * 2.0).exp()
                    * (p.sin() + 0.24 * (p * 2.).sin() + 0.12 * (p * 3.).sin())
            }
            Voice::Pad => {
                let a = (t / 0.55).clamp(0., 1.) * ((length - t) / 0.679).clamp(0., 1.);
                let vib = 0.13 * (t * TAU * 1.35).sin();
                a * (0.62 * p.sin() + 0.22 * (p * 1.0022 + vib).sin() + 0.18 * (2. * p + vib).sin())
            }
            Voice::Bell => {
                attack
                    * ((-t * 2.42).exp() * p.sin()
                        + 0.43 * (-t * 5.9).exp() * (p * 2.739).sin()
                        + 0.22 * (-t * 8.6).exp() * (p * 4.051).sin())
            }
        } * decay
            * decay;
        b[pos][0] += stereo[0] * y;
        b[pos][1] += stereo[1] * y;
        pos += 1;
        if pos == FRAMES {
            pos = 0;
        }
    }
}

pub fn render() -> Vec<i16> {
    let mut b = vec![[0.; 2]; FRAMES];
    for (bar, ch) in CHORDS.iter().enumerate() {
        let start = bar as f32 * 2.;
        add(&mut b, start, ch[0], Voice::Keys, 0.148, -0.05, 1.87);
        for (i, &n) in ch[1..4].iter().enumerate() {
            add(
                &mut b,
                start + 0.080 * i as f32,
                n,
                Voice::Pad,
                0.027 + 0.009 * i as f32,
                [-0.50, 0.08, 0.44][i],
                2.73,
            );
        }
        for (i, &n) in [ch[1], ch[2], ch[3], ch[4], ch[2], ch[3]]
            .iter()
            .enumerate()
        {
            let when = [0.35, 1.18, 2.08, 3.31, 4.15, 5.12][i];
            add(
                &mut b,
                start + when * BEAT,
                n + if i == 3 { 12 } else { 0 },
                Voice::Celesta,
                if i == 3 { 0.067 } else { 0.055 },
                [-0.35, 0.46, -0.28, 0.35, 0.18, -0.20][i],
                1.22,
            );
        }
        for (i, &(note, when)) in MELODY[bar].iter().enumerate() {
            let gain = if i == 0 { 0.219 } else { 0.180 };
            add(
                &mut b,
                start + when * BEAT,
                note,
                Voice::Celesta,
                gain,
                0.03 + 0.28 * (bar as f32 * 0.49).sin(),
                1.86,
            );
        }
        if matches!(bar, 0 | 3 | 5 | 8 | 11) {
            add(
                &mut b,
                start + 1.79,
                ch[4] + 24,
                Voice::Bell,
                0.028,
                -0.46,
                2.22,
            );
        }
    }
    let echoes = [
        ((0.187 * RATE as f32) as usize, 0.156),
        ((0.365 * RATE as f32) as usize, 0.073),
        ((0.535 * RATE as f32) as usize, 0.048),
    ];
    let mut out = Vec::with_capacity(FRAMES * 2);
    for f in 0..FRAMES {
        for s in 0..2 {
            let a = b[f][s]
                + b[(f + FRAMES - echoes[0].0) % FRAMES][1 - s] * echoes[0].1
                + b[(f + FRAMES - echoes[1].0) % FRAMES][s] * echoes[1].1
                + b[(f + FRAMES - echoes[2].0) % FRAMES][1 - s] * echoes[2].1;
            out.push((30120. * (a * 1.52).tanh()) as i16);
        }
    }
    out
}
