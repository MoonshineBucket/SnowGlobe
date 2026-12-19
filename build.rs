use std::{env, fs, path::PathBuf, process::Command};
fn w(v: &mut Vec<u8>, n: u16) {
    v.extend(n.to_le_bytes());
}
fn d(v: &mut Vec<u8>, n: u32) {
    v.extend(n.to_le_bytes());
}
fn align(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}
fn entry(out: &mut Vec<u8>, ty: u16, id: u16, buf: &[u8]) {
    d(out, buf.len() as u32);
    d(out, 32);
    w(out, 0xffff);
    w(out, ty);
    w(out, 0xffff);
    w(out, id);
    d(out, 0);
    w(out, if ty == 0 { 0 } else { 0x1030 });
    w(out, 0);
    d(out, 0);
    d(out, 0);
    out.extend(buf);
    align(out);
}
fn icon_image(n: usize) -> Vec<u8> {
    let mut b = Vec::new();
    d(&mut b, 40);
    d(&mut b, n as u32);
    d(&mut b, 2 * n as u32);
    w(&mut b, 1);
    w(&mut b, 32);
    d(&mut b, 0);
    d(&mut b, (n * n * 4) as u32);
    for _ in 0..4 {
        d(&mut b, 0);
    }
    let mut mask = vec![0u8; n * ((n + 31) / 32) * 4];
    for jy in 0..n {
        for ix in 0..n {
            let x = (ix as f32 + 0.5) / n as f32 * 2. - 1.;
            let y = (n as f32 - jy as f32 - 0.5) / n as f32;
            let edge = x.abs() > 0.83
                && (y - 0.5).abs() > 0.415
                && ((x.abs() - 0.83) / 0.17).powi(2) + (((y - 0.5).abs() - 0.415) / 0.085).powi(2)
                    > 1.;
            let dx = x * 0.5;
            let r2 = dx * dx + (y - 0.44).powi(2);
            let mut col = [9, 18, 28];
            if r2 < 0.121 {
                col = [20, 39, 58];
            }
            if r2 < 0.115 && y > 0.63 {
                col = [83, 113, 139];
            }
            if y > 0.725 && y < 0.864 && dx.abs() < 0.255 - (y - 0.78).abs() * 0.5 {
                col = if y < 0.753 {
                    [206, 159, 83]
                } else {
                    [124, 78, 56]
                };
            }
            if y > 0.42 && y < 0.647 && dx.abs() < 0.172 {
                col = [146, 90, 54];
            }
            if (0.332..0.48).contains(&y) && dx.abs() < (y - 0.332) * 1.47 {
                col = [186, 214, 228];
            }
            if (0.485..0.57).contains(&y) && (0.067..0.135).contains(&dx.abs()) {
                col = [255, 207, 120];
            }
            if y > 0.520 && y < 0.65 && dx.abs() < 0.035 {
                col = [103, 63, 47];
            }
            if (0.107..0.122).contains(&r2) {
                col = if dx < 0. {
                    [195, 222, 239]
                } else {
                    [126, 174, 203]
                };
            }
            for (u, v) in [
                (-0.15, 0.27),
                (0.14, 0.34),
                (-0.249, 0.43),
                (0.253, 0.505),
                (0.205, 0.236),
            ] {
                if (dx - u).powi(2) + (y - v).powi(2) < 0.00052 {
                    col = [220, 239, 250];
                }
            }
            if edge {
                mask[jy * ((n + 31) / 32) * 4 + ix / 8] |= 0x80 >> (ix % 8);
            }
            b.extend([
                col[2] as u8,
                col[1] as u8,
                col[0] as u8,
                if edge { 0 } else { 255 },
            ]);
        }
    }
    b.extend(mask);
    b
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = env::var("TARGET").unwrap();
    if !target.contains("windows") {
        return;
    }
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut r = Vec::new();
    entry(&mut r, 0, 0, &[]);
    let mut group = Vec::new();
    w(&mut group, 0);
    w(&mut group, 1);
    w(&mut group, 3);
    for (i, n) in [16usize, 32, 64].into_iter().enumerate() {
        let img = icon_image(n);
        group.extend([n as u8, n as u8, 0, 0]);
        w(&mut group, 1);
        w(&mut group, 32);
        d(&mut group, img.len() as u32);
        w(&mut group, (i + 1) as u16);
        entry(&mut r, 3, (i + 1) as u16, &img);
    }
    entry(&mut r, 14, 101, &group);
    let file = path.join("snow-globe-icon.res");
    fs::write(&file, r).unwrap();
    if target.ends_with("msvc") {
        println!("cargo:rustc-link-arg={}", file.display());
        return;
    }
    let obj = path.join("snow-globe-icon.o");
    let selected = env::var("WINDRES").ok();
    for t in selected
        .into_iter()
        .chain(["x86_64-w64-mingw32-windres".into(), "windres".into()])
    {
        if Command::new(t)
            .args(["-J", "res", "-O", "coff", "-i"])
            .arg(&file)
            .arg("-o")
            .arg(&obj)
            .status()
            .is_ok_and(|s| s.success())
        {
            println!("cargo:rustc-link-arg={}", obj.display());
            return;
        }
    }
    println!("cargo:warning=windres not installed; building with the default Windows icon.");
}
