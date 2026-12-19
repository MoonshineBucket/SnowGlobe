#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod font;
mod mesh;
mod scene;
mod score;
#[cfg(windows)]
mod winaudio;
#[cfg(windows)]
mod windows;

use std::{
    io::{self, BufWriter, Write},
    path::Path,
};
fn frame(t: f32, path: &Path) -> io::Result<()> {
    let mut scene = scene::Scene::new();
    let mut b = vec![0; scene::W * scene::H];
    scene.render(t, false, false, &mut b);
    let mut out = BufWriter::new(std::fs::File::create(path)?);
    write!(out, "P6\n{} {}\n255\n", scene::W, scene::H)?;
    for v in b {
        out.write_all(&[(v >> 16) as u8, (v >> 8) as u8, v as u8])?;
    }
    out.flush()
}
fn wave(path: &Path) -> io::Result<()> {
    let pcm = score::render();
    let n = pcm.len() as u32 * 2;
    let rate = score::RATE as u32;
    let mut out = BufWriter::new(std::fs::File::create(path)?);
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + n).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&2u16.to_le_bytes())?;
    out.write_all(&rate.to_le_bytes())?;
    out.write_all(&(rate * 4).to_le_bytes())?;
    out.write_all(&4u16.to_le_bytes())?;
    out.write_all(&16u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&n.to_le_bytes())?;
    for s in pcm {
        out.write_all(&s.to_le_bytes())?;
    }
    out.flush()
}
fn stream(fps: u32) -> io::Result<()> {
    let mut scene = scene::Scene::new();
    let mut b = vec![0; scene::W * scene::H];
    let mut bytes = vec![0; b.len() * 4];
    let stdout = std::io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    for idx in 0..(scene::PERIOD as u32 * fps) {
        scene.render(idx as f32 / fps as f32, false, false, &mut b);
        for (i, &p) in b.iter().enumerate() {
            bytes[4 * i..4 * i + 4].copy_from_slice(&p.to_le_bytes());
        }
        out.write_all(&bytes)?;
    }
    out.flush()
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 3 && args[0] == "--frame" {
        if let Ok(t) = args[1].to_string_lossy().parse::<f32>() {
            if t.is_finite() && frame(t, Path::new(&args[2])).is_ok() {
                return;
            }
        }
        std::process::exit(2);
    }
    if args.len() == 2 && args[0] == "--wav" {
        if wave(Path::new(&args[1])).is_err() {
            std::process::exit(2);
        }
        return;
    }
    if args.len() == 2 && args[0] == "--stream" {
        if let Ok(fps) = args[1].to_string_lossy().parse::<u32>() {
            if (1..=60).contains(&fps) && stream(fps).is_ok() {
                return;
            }
        }
        std::process::exit(2);
    }
    #[cfg(windows)]
    {
        let smoke = if args.len() == 2 && args[0] == "--smoke" {
            Some(args[1].clone().into())
        } else {
            None
        };
        if !windows::run(smoke) {
            std::process::exit(2);
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("SnowGlobe has a native GUI on Windows. Use --frame, --wav or --stream here.");
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        scene::{Scene, H, PERIOD, W},
        score,
    };
    #[test]
    fn deterministic_loop_and_rotation() {
        let mut s = Scene::new();
        let mut first = vec![0; W * H];
        let mut repeat = first.clone();
        s.render(0., false, false, &mut first);
        s.render(PERIOD, false, false, &mut repeat);
        assert_eq!(first, repeat);
        s.render(17., false, false, &mut first);
        s.render(17. + PERIOD, false, false, &mut repeat);
        assert_eq!(first, repeat);
        s.render(18., false, false, &mut repeat);
        assert_ne!(&first[H / 4 * W..H / 2 * W], &repeat[H / 4 * W..H / 2 * W]);
    }
    #[test]
    fn wall_and_trees_reveal_over_time() {
        let mut s = Scene::new();
        let mut b = vec![0; W * H];
        let green = |rgb: &[u32]| {
            rgb[32 * 9 * W..58 * 9 * W]
                .iter()
                .filter(|&&c| {
                    let r = (c >> 16) & 255;
                    let g = (c >> 8) & 255;
                    let b = c & 255;
                    g >= 80 && g > r * 3 / 2 && g > b
                })
                .count()
        };
        s.render(2., false, false, &mut b);
        assert_eq!(green(&b), 0);
        s.render(6., false, false, &mut b);
        assert_eq!(green(&b), 0);
        s.render(13., false, false, &mut b);
        assert!(green(&b) > 200);
        s.render(23.95, false, false, &mut b);
        assert_eq!(green(&b), 0);
    }
    #[test]
    fn final_title_and_padding() {
        let mut s = Scene::new();
        let mut b = vec![0; W * H];
        let mut old = b.clone();
        s.render(4., false, false, &mut old);
        s.render(18., false, false, &mut b);
        let y = 78 * 9;
        let count = |p: &[u32]| {
            p[y * W..(y + 7) * W]
                .iter()
                .filter(|c| (*c >> 16) > 200 || ((*c >> 8) & 255) > 200)
                .count()
        };
        assert_eq!(count(&old), 0);
        assert!(count(&b) > 50);
    }
    #[test]
    fn music_is_stereo_nonclipping_and_wraps_smoothly() {
        let b = score::render();
        assert_eq!(b.len(), score::FRAMES * 2);
        let peak = b.iter().map(|&v| (v as i32).abs()).max().unwrap();
        assert!((5_000..27_000).contains(&peak));
        assert!(b
            .chunks_exact(2)
            .any(|p| (p[0] as i32 - p[1] as i32).abs() > 100));
        for i in [0, 1] {
            assert!((b[i] as i32 - b[b.len() - 2 + i] as i32).abs() < 2_200);
        }
    }
    #[test]
    fn mute_updates_only_the_hud() {
        let mut s = Scene::new();
        let mut a = vec![0; W * H];
        let mut b = a.clone();
        s.render(18., false, false, &mut a);
        s.render(18., true, false, &mut b);
        assert_eq!(a[..(H - 20) * W], b[..(H - 20) * W]);
        assert_ne!(a, b);
    }
}
