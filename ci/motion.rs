// Evaluate the supplied floating-point curves on the Actions runner.
// Moving both slab edges by one unit isolates the lateral interpolation.
struct BoxY {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}
struct Geo {
    left: f32,
    top: f32,
    step: f32,
    row_step: f32,
}
type Ponto = (f32, f32);
fn pt(x: f32, y: f32) -> Ponto {
    (x, y)
}
include!("../third_party/GoldenGate/motion_source.inc");
struct KeyDef {
    col: usize,
    row: usize,
}
fn button(k: KeyDef) -> (i32, i32) {
    let x0 = 0.;
    let top = 132.;
    let d = 47.5;
    let cx = x0 + 34.5 + 53.5 * k.col as f32;
    let cy = top + d / 2.0 + 53.1 * k.row as f32;

    (cx.round() as i32, cy.round() as i32)
}
struct Style {
    tint_k: f32,
    reduce: bool,
    liquid: bool,
    tinted: bool,
}
#[derive(Clone, Copy, Default)]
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
#[derive(Clone)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
include!("../third_party/GoldenGate/overview.inc");
include!("../third_party/GoldenGate/shell.inc");
include!("../third_party/GoldenGate/fotos.inc");
pub fn emit() {
    let grids: Vec<_> = (0..=4096)
        .map(|width| [grid(width, false), grid(width, true)])
        .collect();
    println!("pub static PHOTO_GRID:[[(i32,i32);2];4097]={grids:?};");
    let springs: Vec<_> = (0..=40)
        .map(|i| (spring_cru(i as f32 / 100., 0.18, 1.) * 4096.).round() as i32)
        .collect();
    assert_eq!(springs[40], 4096);
    println!("pub const SPRING:[i32;41]={springs:?};");
    let crest: Vec<_> = (0..=256)
        .map(|i| (mag_falloff(i as f32 / 256.) * 256.).round() as i32)
        .collect();
    println!("pub const CREST:[i32;257]={crest:?};");
    let mut cards = Vec::new();
    for count in 1..=32 {
        let frames = vec![
            RECT {
                left: 0,
                top: 0,
                right: 960,
                bottom: 620
            };
            count
        ];
        let targets = overview_targets(&frames, rf(28., 108., 1892., 1040.), 28.);
        assert_eq!(targets.len(), count);
        for a in targets {
            assert!(a.left >= 27. && a.right <= 1893. && a.bottom <= 1041.);
            cards.push(
                [a.left, a.top, a.right - a.left, a.bottom - a.top].map(|v| v.round() as i32),
            );
        }
    }
    println!("pub static OVERVIEW:[[i32;4];528]={cards:?};");
    println!(
        "pub const MONITOR:(i32,i32,i32)={:?};",
        (ROW_H as i32, NAME_X as i32, ICON_X as i32)
    );
    println!(
        "pub const EDIT:(i32,i32,i32,i32)={:?};",
        (
            G_TITLE as i32,
            TBAR as i32,
            G_RULER0 as i32,
            G_RULER1 as i32
        )
    );
    println!(
        "pub const SETTINGS:(i32,i32,i32,i32)={:?};",
        (
            GROUP_R as i32,
            SIDE_GAP as i32,
            PAD as i32,
            GROUP_GAP as i32
        )
    );
    println!("pub const PHOTO_HEADER:i32={};", HEADH as i32);

    let menu: Vec<_> = (0..=255)
        .map(|n| {
            (menu_alpha(
                0.72,
                Style {
                    tint_k: n as f32 / 255.,
                    reduce: false,
                    liquid: true,
                    tinted: false,
                },
            ) * 255.)
                .round() as u8
        })
        .collect();
    println!("pub static MENU_ALPHA:[u8;256]={menu:?};");
    println!(
        "pub const GLASS_TILE:[u8;2]={:?};",
        [true, false].map(|d| (tile_alpha(d, 1.) * 255.).round() as u8)
    );
    let keys: Vec<_> = (0..20)
        .map(|i| {
            button(KeyDef {
                col: i % 4,
                row: i / 4,
            })
        })
        .collect();
    println!("pub static KEYS:[(i32,i32);20]={keys:?};");
    let geo = Geo {
        left: 312.,
        top: 178.,
        step: 216.,
        row_step: 166.,
    };
    let cells: Vec<_> = (0..35)
        .map(|i| {
            let (x, y) = cell_center(&geo, i);
            (x as i32, y as i32)
        })
        .collect();
    println!("pub static CELLS:[(i32,i32);35]={cells:?};");
    println!(
        "pub const WIDGET:(i32,i32,i32,i32)={:?};",
        (SMALL as i32, GAP as i32, MARGIN as i32, RADIUS_SEQ as i32)
    );
    let mut rows = Vec::new();
    let mut alpha = Vec::new();
    for i in 0..=32 {
        let p = i as f32 / 32.;
        alpha.push((255. * genie_fade(p)).round() as u8);
        for j in 0..32 {
            let (k, _, _, _) = strip(
                p,
                j as f32 / 32.,
                (j + 1) as f32 / 32.,
                BoxY {
                    left: 0,
                    right: 640,
                    top: 0,
                    bottom: 420,
                },
                BoxY {
                    left: 1,
                    right: 49,
                    top: 680,
                    bottom: 728,
                },
            );
            let (_, _, y, z) = strip(
                p,
                j as f32 / 32.,
                (j + 1) as f32 / 32.,
                BoxY {
                    left: 0,
                    right: 640,
                    top: 0,
                    bottom: 0,
                },
                BoxY {
                    left: 1,
                    right: 49,
                    top: 1024,
                    bottom: 1024,
                },
            );
            rows.push((
                (k * 1024.).round() as i32,
                y.round() as i32,
                z.round() as i32,
            ));
        }
    }
    assert_eq!(rows[0].0, 0);
    assert_eq!(alpha[32], 0);
    println!("pub static STRIPS:[(i32,i32,i32);1056]={rows:?};");
    println!("pub static FADE:[u8;33]={alpha:?};");
}
