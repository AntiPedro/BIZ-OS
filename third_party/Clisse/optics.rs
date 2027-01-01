//! Optical formulas ported from Glisse's `src/internal/lens.ts` and
//! `refraction.ts`. Compiled both for the host (tests, CPU) and for SPIR-V.
//! Original work Copyright (c) 2026 Kelvin Zhang, MIT.
#![cfg_attr(target_arch = "spirv", no_std)]

#[cfg(target_arch = "spirv")]
use spirv_std::num_traits::Float;

/// Where a point stands against a shape's edge.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Edge {
    /// How far outside the edge it is; negative inside.
    pub distance: f32,
    /// The way the nearest edge faces, each from 0 to 1.
    pub x: f32,
    pub y: f32,
}

/// `Math.sign`: unlike `f32::signum`, zero stays zero.
pub fn sign(v: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

pub fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    v.max(lo).min(hi)
}

pub fn hypot(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// The error function, as `lens.ts` approximates it.
pub fn erf(x: f32) -> f32 {
    let t = 1.772_453_9 * x;
    let e = t.exp();
    let n = (-t).exp();
    if t > 20.0 {
        1.0
    } else if t < -20.0 {
        -1.0
    } else {
        (e - n) / (e + n)
    }
}

fn pow0(x: f32, y: f32) -> f32 {
    if x <= 0.0 {
        0.0
    } else {
        x.powf(y)
    }
}

fn squarer(x: f32, y: f32, radius: f32, exponent: f32) -> Edge {
    let most = x.max(y);
    let across = x / most;
    let down = y / most;
    let level = most
        * pow0(
            pow0(across, exponent) + pow0(down, exponent),
            1.0 / exponent,
        );
    let nx = pow0(across, exponent - 1.0);
    let ny = pow0(down, exponent - 1.0);
    let length = hypot(nx, ny);
    let slope = length / pow0(level / most, exponent - 1.0);
    let depth = radius - level;
    let eased = if depth > 0.0 {
        slope + ((1.0 - slope) * depth) / radius
    } else {
        slope
    };
    Edge {
        distance: -radius.min(depth / eased),
        x: nx / length,
        y: ny / length,
    }
}

/// Where a point stands against the edge of a rounded rectangle centred on the
/// origin, whose corners are of `radius` and curve by `exponent`.
pub fn edge_of(
    x: f32,
    y: f32,
    half_width: f32,
    half_height: f32,
    radius: f32,
    exponent: f32,
) -> Edge {
    let qx = x.abs() - half_width + radius;
    let qy = y.abs() - half_height + radius;
    if qx > 0.0 && qy > 0.0 {
        if exponent == 2.0 || radius <= 0.0 {
            let length = hypot(qx, qy);
            Edge {
                distance: length - radius,
                x: qx / length,
                y: qy / length,
            }
        } else {
            squarer(qx, qy, radius, exponent)
        }
    } else if qx > qy {
        Edge {
            distance: qx - radius,
            x: 1.0,
            y: 0.0,
        }
    } else {
        Edge {
            distance: qy - radius,
            x: 0.0,
            y: 1.0,
        }
    }
}

pub fn distance(
    x: f32,
    y: f32,
    half_width: f32,
    half_height: f32,
    radius: f32,
    exponent: f32,
) -> f32 {
    if exponent != 2.0 {
        return edge_of(x, y, half_width, half_height, radius, exponent).distance;
    }
    let qx = x.abs() - half_width + radius;
    let qy = y.abs() - half_height + radius;
    hypot(qx.max(0.0), qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

// --- Bezel: light through a squircle bezel by Snell's law (n = 1.5) --------

pub const BEZEL_SAMPLES: usize = 256;

/// One un-normalised sample of `BEZEL`.
pub fn bezel_sample(i: usize) -> f32 {
    let t = (i as f32 / (BEZEL_SAMPLES - 1) as f32).max(0.004);
    let u = 1.0 - t;
    let surface = pow0(1.0 - u * u * u * u, 0.25);
    let incident = ((u * u * u) / (surface * surface * surface)).atan();
    let s = incident.sin() / 1.5;
    // asin by atan, which every target has.
    let refracted = (s / (1.0 - s * s).sqrt()).atan();
    let d = incident - refracted;
    (d.sin() / d.cos()) * (0.6 + surface)
}

/// The largest sample, which the table is normalised by (checked by a test).
pub fn bezel_most() -> f32 {
    let mut most = 0.0f32;
    let mut i = 0;
    while i < BEZEL_SAMPLES {
        most = most.max(bezel_sample(i));
        i += 1;
    }
    most
}

/// How hard the bezel bends `t` of the way in from the rim, from 0 to 1.
pub fn bezel(t: f32, most: f32) -> f32 {
    let at = clamp(t, 0.0, 1.0) * (BEZEL_SAMPLES - 1) as f32;
    let lower = at as usize;
    let a = bezel_sample(lower) / most;
    let next = if lower + 1 < BEZEL_SAMPLES {
        lower + 1
    } else {
        BEZEL_SAMPLES - 1
    };
    a + (bezel_sample(next) / most - a) * (at - lower as f32)
}

// --- Pull ------------------------------------------------------------------

/// The circular arc whose slope bends a dome lens.
#[derive(Clone, Copy, Default, Debug)]
pub struct Arc {
    pub radius: f32,
    pub scale: f32,
}

#[cfg(not(target_arch = "spirv"))]
pub fn arc(sag: f32, half: f32) -> Arc {
    let radius = (half * half + sag * sag) / (2.0 * sag);
    let mut sum = 0.0f64;
    for i in 0..=200 {
        let x = (i as f64 / 200.0) * half as f64;
        let r = radius as f64;
        let slope = x / (r * r - x * x).sqrt();
        sum += if i == 0 || i == 200 {
            slope / 2.0
        } else {
            slope
        };
    }
    let mean = (sum / 200.0) as f32;
    Arc {
        radius,
        scale: if mean > 0.0 { 0.5 / mean } else { 1.0 },
    }
}

pub fn slope(x: f32, a: Arc) -> f32 {
    let inside = x.min(0.999 * a.radius);
    (inside / (a.radius * a.radius - inside * inside).sqrt()) * a.scale
}

/// How a lens pulls at a point: where to (each -1..1) and how much (0..1).
#[derive(Clone, Copy, Default, Debug)]
pub struct Pull {
    pub edge: f32,
    pub x: f32,
    pub y: f32,
    pub amount: f32,
}

/// The bezel puller: straight in from the rim, most at the very edge.
#[allow(clippy::too_many_arguments)]
pub fn pull_bezel(
    x: f32,
    y: f32,
    half_width: f32,
    half_height: f32,
    radius: f32,
    exponent: f32,
    depth: f32,
    most: f32,
) -> Pull {
    let mut pull = Pull {
        edge: distance(x, y, half_width, half_height, radius, exponent),
        ..Pull {
            edge: 0.0,
            x: 0.0,
            y: 0.0,
            amount: 0.0,
        }
    };
    if pull.edge >= 0.0 || depth <= 0.0 || -pull.edge >= depth {
        return pull;
    }
    let round = clamp(radius.max(depth), 0.0, half_width.min(half_height));
    let qx = x.abs() - half_width + round;
    let qy = y.abs() - half_height + round;
    if qx > 0.0 && qy > 0.0 {
        let big = qx.max(qy);
        let tx = if exponent == 2.0 {
            qx
        } else {
            pow0(qx / big, exponent - 1.0)
        };
        let ty = if exponent == 2.0 {
            qy
        } else {
            pow0(qy / big, exponent - 1.0)
        };
        let length = hypot(tx, ty);
        pull.x = (sign(x) * tx) / length;
        pull.y = (sign(y) * ty) / length;
    } else if qx > qy {
        pull.x = sign(x);
    } else {
        pull.y = sign(y);
    }
    pull.amount = bezel(-pull.edge / depth, most);
    pull
}

/// The shape and dome a switch's or slider's lens bends by.
#[derive(Clone, Copy, Default, Debug)]
pub struct Dome {
    pub half_width: f32,
    pub half_height: f32,
    pub radius: f32,
    pub depth: f32,
    pub splay: f32,
    /// Arcs across and down; a radius of 0 means no dome.
    pub across: Arc,
    pub down: Arc,
}

impl Dome {
    /// `depth`, `dome` and `splay` as `LensOptions` has them (not relative).
    #[cfg(not(target_arch = "spirv"))]
    pub fn new(width: f32, height: f32, radius: f32, depth: f32, dome: f32, splay: f32) -> Self {
        let half_width = width / 2.0;
        let half_height = height / 2.0;
        let sag = dome.min(half_width.min(half_height) - 1.0).max(0.01);
        let (across, down) = if dome > 0.0 {
            (arc(sag, half_width), arc(sag, half_height))
        } else {
            Default::default()
        };
        Dome {
            half_width,
            half_height,
            radius: clamp(radius, 0.0, half_width.min(half_height)),
            depth,
            splay,
            across,
            down,
        }
    }

    pub fn pull(&self, x: f32, y: f32, exponent: f32) -> Pull {
        let (hw, hh) = (self.half_width, self.half_height);
        let edge = distance(x, y, hw, hh, self.radius, exponent);
        if edge >= 0.0 {
            return Pull {
                edge,
                x: 0.0,
                y: 0.0,
                amount: 0.0,
            };
        }
        let ax = x.abs();
        let ay = y.abs();
        let mut dx = if self.across.radius > 0.0 {
            sign(x) * slope(ax, self.across)
        } else {
            clamp(x / hw, -1.0, 1.0)
        };
        let mut dy = if self.down.radius > 0.0 {
            sign(y) * slope(ay, self.down)
        } else {
            clamp(y / hh, -1.0, 1.0)
        };
        let reach = 0.5 * hw.min(hh);
        if self.splay < 1.0 && reach > 0.0 {
            let keep_x = (1.0 - (hh - ay) / reach).max(0.0) * (1.0 - self.splay);
            let keep_y = (1.0 - (hw - ax) / reach).max(0.0) * (1.0 - self.splay);
            if keep_x > 0.001 || keep_y > 0.001 {
                let before = hypot(dx, dy);
                dx *= 1.0 - keep_x;
                dy *= 1.0 - keep_y;
                let after = hypot(dx, dy);
                if after > 0.001 {
                    dx *= before / after;
                    dy *= before / after;
                }
            }
        }
        let inner_width = (hw - self.depth).max(0.0);
        let inner_height = (hh - self.depth).max(0.0);
        let inner_radius = clamp(self.radius, 0.0, inner_width.min(inner_height));
        let ramp = if self.depth > 0.0 {
            1.0 / (self.depth * core::f32::consts::SQRT_2)
        } else {
            1e6
        };
        let amount = 0.5
            * (1.0 + erf(distance(x, y, inner_width, inner_height, inner_radius, exponent) * ramp));
        Pull {
            edge,
            x: dx,
            y: dy,
            amount,
        }
    }
}

// --- Light -----------------------------------------------------------------

/// Where the light catches a lifted lens.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    /// Degrees.
    pub angle: f32,
    pub glow: f32,
    pub spread: f32,
    pub glow_power: f32,
    pub edge: f32,
    pub edge_width: f32,
    pub edge_power: f32,
}

pub const LIGHT_DARK_PAGE: Light = Light {
    angle: 45.0,
    glow: 0.4,
    spread: 0.5,
    glow_power: 1.5,
    edge: 0.5,
    edge_width: 2.0,
    edge_power: 1.5,
};
pub const LIGHT_LIGHT_PAGE: Light = Light {
    angle: 30.0,
    glow: 0.4,
    spread: 0.5,
    glow_power: 2.0,
    edge: 0.5,
    edge_width: 1.5,
    edge_power: 1.0,
};

/// The light a lens catches at a point, 0..1 (the blue of `lensMap`'s `caught`).
pub fn caught(x: f32, y: f32, half_width: f32, half_height: f32, pull: Pull, light: Light) -> f32 {
    if pull.edge >= 0.0 {
        return 0.0;
    }
    let angle = light.angle * core::f32::consts::PI / 180.0;
    let facing = (clamp(x / half_width, -1.0, 1.0) * angle.cos()
        + clamp(y / half_height, -1.0, 1.0) * angle.sin())
    .abs();
    let glow_start = (1.0 - light.spread) * core::f32::consts::SQRT_2;
    let glow_range = light.spread * core::f32::consts::SQRT_2;
    let glow = if glow_range > 0.001 {
        light.glow
            * pow0(
                clamp((facing - glow_start) / glow_range, 0.0, 1.0),
                light.glow_power,
            )
            * pull.amount
    } else {
        0.0
    };
    let rim =
        light.edge * (1.0 + pull.edge / light.edge_width).max(0.0) * pow0(facing, light.edge_power);
    (glow + rim).min(1.0)
}

pub const RIM_WIDTH: f32 = 1.22;
pub const EDGE_WIDTH: f32 = 0.5;
pub const GLOW: f32 = 0.31;
pub const GLOW_FALL: f32 = 2.1;
pub const GLOW_REACH: f32 = 7.0;

/// The white light and the edge line of one pixel of `rimMap`.
/// Returns `(light, line)` alphas; `edge_alpha` is the edge colour's alpha.
#[allow(clippy::too_many_arguments)]
pub fn rim(
    x: f32,
    y: f32,
    half_width: f32,
    half_height: f32,
    radius: f32,
    exponent: f32,
    shine: f32,
    density: f32,
    edge_alpha: f32,
) -> (f32, f32) {
    let corner = clamp(radius, 0.0, half_width.min(half_height));
    let half = 0.5 / density;
    let at = edge_of(x, y, half_width, half_height, corner, exponent);
    let depth = -at.distance;
    if depth < -half || depth > 2.0 * RIM_WIDTH {
        return (0.0, 0.0);
    }
    let facing = (sign(x) * at.x + sign(y) * at.y).abs();
    let along = depth.max(0.0) / (RIM_WIDTH * facing.max(1.0).sqrt());
    let cover = clamp((depth + half) * density, 0.0, 1.0);
    let lined = clamp(
        (EDGE_WIDTH.min(depth + half) - (depth - half).max(0.0)) * density,
        0.0,
        1.0,
    );
    let light = if along < 1.0 {
        shine * pow0(facing.min(1.0), 1.5) * (1.0 - pow0(along, 1.5)) * cover
    } else {
        0.0
    };
    (light, edge_alpha * lined * (1.0 - light))
}

/// The alpha of one pixel of `alongRimMap`: a field's rim, lit top and bottom.
#[allow(clippy::too_many_arguments)]
pub fn along_rim(
    x: f32,
    y: f32,
    half_width: f32,
    half_height: f32,
    radius: f32,
    exponent: f32,
    shine: f32,
    density: f32,
) -> f32 {
    let corner = clamp(radius, 0.0, half_width.min(half_height));
    let half = 0.5 / density;
    let at = edge_of(x, y, half_width, half_height, corner, exponent);
    let depth = -at.distance;
    if depth < -half || depth > GLOW_REACH || at.y <= 0.0 {
        return 0.0;
    }
    let inside = depth.max(0.0);
    let along = inside / RIM_WIDTH;
    let line = if along < 1.0 {
        1.0 - pow0(along, 1.5)
    } else {
        0.0
    };
    let glow = GLOW * (-inside / GLOW_FALL).exp() * (1.0 - inside / GLOW_REACH);
    shine * at.y * at.y * at.y * line.max(glow) * clamp((depth + half) * density, 0.0, 1.0)
}

/// `quarter` in `lens.ts`: a quarter circle's fall from 1 to 0.
pub fn quarter(t: f32) -> f32 {
    1.0 - ((2.0 - t) * t).sqrt()
}

/// A lens of one `curves` entry, as a segmented control's is: straight in from
/// the rim along a quarter circle `deep` px in.
#[allow(clippy::too_many_arguments)]
pub fn pull_curve(
    x: f32,
    y: f32,
    half_width: f32,
    half_height: f32,
    radius: f32,
    exponent: f32,
    deep: f32,
) -> Pull {
    let edge = distance(x, y, half_width, half_height, radius, exponent);
    let mut pull = Pull {
        edge,
        x: 0.0,
        y: 0.0,
        amount: 0.0,
    };
    if edge >= 0.0 || deep <= 0.0 || -edge >= deep {
        return pull;
    }
    let round = clamp(radius, 0.0, half_width.min(half_height));
    let qx = x.abs() - half_width + round;
    let qy = y.abs() - half_height + round;
    if qx > 0.0 && qy > 0.0 {
        let big = qx.max(qy);
        let tx = if exponent == 2.0 {
            qx
        } else {
            pow0(qx / big, exponent - 1.0)
        };
        let ty = if exponent == 2.0 {
            qy
        } else {
            pow0(qy / big, exponent - 1.0)
        };
        let length = hypot(tx, ty);
        pull.x = (sign(x) * tx) / length;
        pull.y = (sign(y) * ty) / length;
    } else if qx > qy {
        pull.x = sign(x);
    } else {
        pull.y = sign(y);
    }
    pull.amount = quarter(-edge / deep);
    pull
}

/// `SPECTRUM` in `lens.ts`: what each of a fringe's seven rays gives red,
/// green and blue, from step -3 to 3.
pub fn spectrum(step: i32) -> [f32; 3] {
    match step {
        -3 => [0.0, 0.0, 0.37],
        -2 => [0.0, 0.08, 0.24],
        -1 => [0.0, 0.16, 0.12],
        0 => [0.27, 0.52, 0.27],
        1 => [0.12, 0.16, 0.0],
        2 => [0.24, 0.08, 0.0],
        _ => [0.37, 0.0, 0.0],
    }
}

/// `fringeAt`: which way colours split `inside` px from the rim, whose
/// outward normal is `(nx, ny)`, and how far, as a share of the most.
pub fn fringe(nx: f32, ny: f32, inside: f32, depth: f32) -> (f32, f32) {
    if inside <= 0.0 || inside >= depth {
        return (0.0, 0.0);
    }
    let amount = 1.0 - inside / depth;
    let way = core::f32::consts::FRAC_PI_2 - ny.atan2(nx) + core::f32::consts::PI / 12.0;
    (way.cos() * amount, way.sin() * amount)
}

/// `selectionRims`: the light round a held selection, `(grey, alpha)`,
/// `distance` px inside it. `bright` is the one a light page uses.
pub fn selection_rim(distance: f32, nx: f32, ny: f32, bright: bool) -> (f32, f32) {
    if distance < 0.0 {
        return (1.0, 0.0);
    }
    let light = -(nx + ny) * core::f32::consts::FRAC_1_SQRT_2;
    let glint = pow0(light.max(0.0), 3.0);
    let reflected = pow0((-light).max(0.0), 3.0);
    let (centres, width) = if bright {
        ([0.4, 0.5, 0.6], 0.4)
    } else {
        ([0.18, 0.42, 0.66], 0.22)
    };
    let mut peak = 0.0f32;
    let mut i = 0;
    while i < 3 {
        let d = (distance - centres[i]) / width;
        peak = peak.max((-d * d).exp());
        i += 1;
    }
    if bright {
        (
            1.0,
            clamp(peak * (0.55 + 0.3 * glint + 0.15 * reflected), 0.0, 1.0),
        )
    } else {
        (
            1.0,
            clamp(
                peak * (0.06 + 0.8 * glint + 0.35 * reflected) * 0.85,
                0.0,
                1.0,
            ),
        )
    }
}
