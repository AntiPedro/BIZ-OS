//! Host-only adapter. The included layout and motion functions come directly
//! from the supplied shell. The kernel never executes floating point code.
use std::cell::Cell;
#[derive(Clone, Copy)]
struct State {
    tile: f32,
    margem_pt: f32,
    raio_pct: f32,
    espaco: f32,
}
thread_local! { static TILE: Cell<f32> = const { Cell::new(48.0) }; }
fn d() -> State {
    State {
        tile: TILE.get(),
        margem_pt: -1.,
        raio_pct: -1.,
        espaco: 0.,
    }
}
mod liquid {
    pub fn on() -> bool {
        true
    }
    pub fn leopard() -> bool {
        false
    }
    pub fn system1() -> bool {
        false
    }
}
use liquid::{leopard as leo, on as tahoe, system1 as s1};
fn bar_extra() -> f32 {
    0.
}
mod anim {
    pub fn rapidez() -> f32 {
        1.
    }
    pub fn reduce_motion() -> bool {
        false
    }
}
mod comum {
    pub mod liquido {
        pub fn em_tudo() -> bool {
            true
        }
        pub struct Tuning {
            pub damping: f32,
        }
        impl Tuning {
            pub const BOUNCY: Self = Self { damping: 0.68 };
        }
    }
}
struct Layout {
    w: f32,
}
struct RectF {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}
fn rf(left: f32, top: f32, right: f32, bottom: f32) -> RectF {
    RectF {
        left,
        top,
        right,
        bottom,
    }
}
fn liquid() -> bool {
    liquid::on()
}
include!("../third_party/GoldenGate/golden_source.inc");

mod desktop;
mod motion;
fn main() {
    desktop::emit();
    motion::emit();
    println!("pub const TOOLBAR:i32={};", BARRA);
    let mut fields = Vec::new();
    for width in 0..=2048 {
        let w = width.max(424) as f32;
        let r = campo(Layout { w }, rf(0., 0., w, BARRA), 122., w - 72.);
        fields.push([
            r.left.round() as u16,
            r.top as u16,
            (r.right - r.left).round() as u16,
            (r.bottom - r.top) as u16,
        ]);
    }
    println!("pub static FIELD:[[u16;4];2049]={fields:?};");
    println!("pub const PAD:i32={};", pad());
    let mut rim = [[0u8; 4]; 2];
    for (i, dark) in [false, true].into_iter().enumerate() {
        let (span, gain, a) = glass(100., 100., dark, true, contorno_de("100"));
        assert!((span - 68.).abs() < 0.01);
        rim[i] = [a, 0.42 * gain, 0.20 * gain, if dark { 0.10 } else { 0.42 }]
            .map(|v| (v * 255.).round() as u8);
    }
    println!("pub const RIM:[[u8;4];2]={rim:?};");
    let falloff: Vec<_> = (0..=100)
        .map(|i| {
            let t = i as f32 / 100.;
            let a = if t <= 0.45 {
                1. - 0.72 * t / 0.45
            } else {
                0.28 * (1. - t) / 0.55
            };
            (a * 255.).round() as u8
        })
        .collect();
    println!("pub const FALLOFF:[u8;101]={falloff:?};");
    let default = slot().round() as usize;
    println!("pub const STEP:i32={default};");
    println!("pub const BAR:i32={};", bar_pt().round());
    let geometry: Vec<_> = (0..=160)
        .map(|step| {
            TILE.set(step as f32 * 48. / default as f32);
            [
                d().tile,
                pad_top(),
                pad_bottom(),
                pad_x(),
                margin(),
                sep_w(),
                dock_radius(),
            ]
            .map(|v| v.round() as u8)
        })
        .collect();
    println!("pub const METRICS:[[u8;7];161]={geometry:?};");
    let jump: Vec<_> = (0..=62)
        .map(|tick| (bounce_hop(tick as f64 * 10., hop_ms()) * 256.).round() as i32)
        .collect();
    println!("pub const HOP:[i32;63]={jump:?};");
    let weights: Vec<_> = (0..=256)
        .map(|i| {
            let range = 3. * 48. / default as f32;
            let shift_of = |rx: f32| range * mag_integral((rx - i as f32 / 64.) / range);
            ((shift_of(0.5) - shift_of(-0.5)) * 256.).round() as i32
        })
        .collect();
    assert!(weights[0] > 240 && weights[256] == 0 && jump[0] == 0 && jump[62] == 0);
    println!("pub const ZOOM:[i32;257]={weights:?};");
}
