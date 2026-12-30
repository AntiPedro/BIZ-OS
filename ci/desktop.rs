//! Golden Gate adapters for the CI renderer. Unit cell at the origin gives
//! the signed grid offsets independently of the guest's viewport.
use super::{rf, RectF};
use std::f64::consts::PI;
struct Metrics {
    cell_w: f32,
    cell_h: f32,
}
struct Mesa {
    m: Metrics,
}
fn s() -> Mesa {
    Mesa {
        m: Metrics {
            cell_w: 1.,
            cell_h: 1.,
        },
    }
}
fn work() -> RectF {
    rf(0., 0., 0., 0.)
}
fn sc() -> f32 {
    1.
}
fn col(r: f32, g: f32, b: f32, _: f32) -> u32 {
    let byte = |v: f32| (v * 255.).round() as u32;
    byte(r) << 16 | byte(g) << 8 | byte(b)
}
#[allow(non_snake_case)]
struct Time {
    wHour: u8,
    wMinute: u8,
    wSecond: u8,
}
struct Point {
    x: f32,
    y: f32,
}
fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}
fn xy(p: Point) -> (i32, i32) {
    (p.x.round() as i32, p.y.round() as i32)
}
include!("../third_party/GoldenGate/desktop_source.inc");

mod sq {
    include!("../third_party/GoldenGate/golden_sq.inc");
}
pub fn emit() {
    println!(
        "pub const TERM:(u32,u32,i32,i32)={:?};",
        (DEF_BG, DEF_FG, PAD_X as i32, PAD_Y as i32)
    );
    for (radius, name) in [(12., "OUTER"), (11., "INNER")] {
        let profile = sq::perfil_sq(sq::sq_raio(radius, 50., 50.));
        assert_eq!(profile.r, radius);
        assert!(profile.dist(0., 0.) > 0.);
        let mask: [[u8; 20]; 20] = std::array::from_fn(|y| {
            std::array::from_fn(|x| {
                let mut sum = 0.;
                for sample in 0..16 {
                    let edge = profile.y_at(x as f32 + (sample as f32 + 0.5) / 16.);
                    sum += (y as f32 + 1. - edge).clamp(0., 1.);
                }
                (sum * 255. / 16.).round() as u8
            })
        });
        assert_eq!((mask[0][0], mask[19][19]), (0, 255));
        println!("pub static {name}:[[u8;20];20]={mask:?};");
    }
    let shadow: Vec<_> = (0..=128)
        .map(|i| (88. * (1. - erf(i as f32 / 64.))).round() as u8)
        .collect();
    assert!(shadow.windows(2).all(|p| p[0] >= p[1]));
    println!("pub static PENUMBRA:[u8;129]={shadow:?};");
    let origin = cell_rect(0, 0);
    assert_eq!(cell_rect(1, 1).left, origin.left - 1.);
    println!(
        "pub const GRID:(i32,i32,i32)={:?};",
        (origin.right as i32, origin.top as i32, LABEL_GAP as i32)
    );
    println!(
        "pub const LIST:(i32,i32)={:?};",
        (ROW_H as i32, ICON as i32)
    );
    println!("pub const LIGHTS:[u32;3]={:?};", lights());
    let dial: Vec<_> = (1..=12).map(|i| xy(numeral(i))).collect();
    assert_eq!(dial[2], (43, 0));
    println!("pub const DIAL:[(i32,i32);12]={dial:?};");
    for (idx, len, name) in [
        (0, 720, "HOUR"),
        (1, 3600, "MINUTE"),
        (2, 60, "SECOND"),
        (3, 60, "TAIL"),
    ] {
        let points: Vec<_> = (0..len)
            .map(|i| {
                let [h, m, s] = match idx {
                    0 => [i / 60, i % 60, 0],
                    1 => [0, i / 60, i % 60],
                    _ => [0, 0, i],
                };
                xy(hands(Time {
                    wHour: h as u8,
                    wMinute: m as u8,
                    wSecond: s as u8,
                })
                .into_iter()
                .nth(idx)
                .unwrap())
            })
            .collect();
        println!("pub static {name}:[(i32,i32);{len}]={points:?};");
    }
}
