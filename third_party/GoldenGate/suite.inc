use std::f64::consts::PI;
// apps/textedit/src/main.rs
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum TextEncoding {
    Utf8,
    #[default]
    Utf8Bom,
    Utf16Le,
}
impl TextEncoding {
    fn detect(prefix: &[u8]) -> Self {
        if prefix.starts_with(&[0xff, 0xfe]) {
            Self::Utf16Le
        } else if prefix.starts_with(&[0xef, 0xbb, 0xbf]) {
            Self::Utf8Bom
        } else {
            Self::Utf8
        }
    }
    fn bom(self) -> &'static [u8] {
        match self {
            Self::Utf8 => &[],
            Self::Utf8Bom => &[0xef, 0xbb, 0xbf],
            Self::Utf16Le => &[0xff, 0xfe],
        }
    }
}
// apps/monitor/src/main.rs
fn pct(v: f64) -> String {
    comma(format!("{v:.1}"))
}
fn cpu_time(t: u64) -> String {
    let cs = t / 100000;
    let s = cs / 100;
    let (h, m, s, cs) = (s / 3600, (s / 60) % 60, s % 60, cs % 100);
    comma(if h > 0 { format!("{h}:{m:02}:{s:02}.{cs:02}") } else { format!("{m}:{s:02}.{cs:02}") }) // os centésimos com o separador do idioma
}
// apps/calculadora/src/main.rs
fn gamma(x: f64) -> f64 {
    if x < 0.5 {
        return PI / ((PI * x).sin() * gamma(1.0 - x));
    }
    if x == x.floor() && x <= 171.0 {
        return (1..x as u64).fold(1.0, |p, i| p * i as f64);
    }
    const G: [f64; 9] = [0.99999999999980993, 676.5203681218851, -1259.1392167224028, 771.32342877765313, -176.61502916214059, 12.507343278686905, -0.13857109526572012, 9.9843695780195716e-6, 1.5056327351493116e-7];
    let x = x - 1.0;
    let mut s = G[0];
    for (i, g) in G.iter().enumerate().skip(1) {
        s += g / (x + i as f64);
    }
    let t = x + 7.5;
    (2.0 * PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * s
}
fn func_in_units(f: &str, x: f64, rad: bool) -> f64 {
    let to_rad = if rad { 1.0 } else { PI / 180.0 };
    let from_rad = if rad { 1.0 } else { 180.0 / PI };
    if !rad {
        if let Some(result) = degree_axis(f, x) {
            return result;
        }
    }
    match f {
        "sin" => trig_snap(x * to_rad, (x * to_rad).sin()),
        "cos" => trig_snap(x * to_rad, (x * to_rad).cos()),
        "tan" => trig_snap(x * to_rad, (x * to_rad).tan()),
        "asin" => x.asin() * from_rad,
        "acos" => x.acos() * from_rad,
        "atan" => x.atan() * from_rad,
        "sinh" => x.sinh(),
        "cosh" => x.cosh(),
        "tanh" => x.tanh(),
        "asinh" => x.asinh(),
        "acosh" => x.acosh(),
        "atanh" => x.atanh(),
        "ln" if x > 0.0 => x.ln(),
        "log10" if x > 0.0 => x.log10(),
        "log2" if x > 0.0 => x.log2(),
        "sqrt" if x >= 0.0 => x.sqrt(),
        "cbrt" => x.cbrt(),
        "exp" => x.exp(),
        "exp10" => 10f64.powf(x),
        "exp2" => 2f64.powf(x),
        "!" => {
            if x < 0.0 && x == x.floor() {
                f64::NAN
            } else {
                gamma(x + 1.0)
            }
        }
        "²" => x * x,
        "³" => x * x * x,
        "⁻¹" => 1.0 / x,
        "%" => x / 100.0,
        _ => f64::NAN,
    }
}

/// sin/cos/tan perto de um múltiplo de π: o erro do f64 (sin(π) = 1.2e-16) vira 0. Só quando o ângulo não é
/// minúsculo, para sin(1e-20) continuar 1e-20; as outras funções não passam por aqui
fn trig_snap(angle: f64, r: f64) -> f64 {
    if r.is_finite() && r.abs() < 1e-15 && angle.abs() >= 1.0 {
        0.0
    } else {
        r
    }
}

fn degree_axis(function: &str, value: f64) -> Option<f64> {
    let turns = value % 360.0;
    let axis = match turns.abs() {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        _ => return None,
    };
    // + 0.0: sin(-180°) dá 0, não -0
    let sin = axis.0 * if turns < 0.0 { -1.0 } else { 1.0 } + 0.0;
    let cos = axis.1;
    match function {
        "sin" => Some(sin),
        "cos" => Some(cos),
        "tan" if cos == 0.0 => Some(f64::NAN),
        "tan" => Some(0.0),
        _ => None,
    }
}

#[test]
fn keeps_small_scientific_results_and_exact_degree_axes() {
    assert_eq!(degree_axis("sin", 180.0), Some(0.0));
    assert_eq!(degree_axis("sin", -90.0), Some(-1.0));
    assert!(degree_axis("sin", -180.0).unwrap().is_sign_positive());
    assert_eq!(func_in_units("sin", PI, true), 0.0);
    assert_eq!(degree_axis("cos", 270.0), Some(0.0));
    assert!(degree_axis("tan", 450.0).unwrap().is_nan());
    assert!(degree_axis("sin", -1e-20).is_none());
    assert!(func_in_units("exp10", -20.0, false) > 0.0);
    assert!(func_in_units("²", 1e-10, false) > 0.0);
    assert!(func_in_units("sin", -1e-20, false) < 0.0);
}
fn yroot(x: f64, y: f64) -> f64 {
    if x < 0.0 && y.abs() % 2.0 == 1.0 {
        -(-x).powf(1.0 / y)
    } else {
        x.powf(1.0 / y)
    }
}
fn bin(op: &str, x: f64, y: f64) -> f64 {
    match op {
        "+" => x + y,
        "−" => x - y,
        "×" => x * y,
        "÷" => {
            if y == 0.0 {
                f64::NAN
            } else {
                x / y
            }
        }
        "^" => x.powf(y),
        "√" => yroot(x, y),
        "log" => x.ln() / y.ln(),
        _ => f64::NAN,
    }
}
// apps/contatos/src/main.rs
fn fold(s: &str) -> String {
    const A_: &str = "áàâãäéèêëíìîïóòôõöúùûüç";
    const B_: &str = "aaaaaeeeeiiiiooooouuuuc";
    s.to_lowercase()
        .chars()
        .map(|c| A_.chars().position(|x| x == c).map(|i| B_.chars().nth(i).unwrap()).unwrap_or(c))
        .collect()
}
fn initials(n: &str) -> String {
    let mut r = String::new();
    let mut start = true;
    for c in n.chars() {
        if c == ' ' {
            start = true;
        } else if start {
            r.extend(c.to_uppercase());
            start = false;
            if r.chars().count() == 2 {
                break;
            }
        }
    }
    if r.is_empty() {
        "?".into()
    } else {
        r
    }
}
fn vunesc(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            if let Some(n) = it.next() {
                o.push(if n == 'n' || n == 'N' { ' ' } else { n });
                continue;
            }
        }
        o.push(c);
    }
    o
}
fn vesc(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if c == ',' || c == ';' || c == '\\' {
            o.push('\\');
        }
        if c == '\n' {
            o.push_str("\\n");
            continue;
        }
        o.push(c);
    }
    o
}
fn vcompany(s: &str) -> String {
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => { chars.next(); }
            ';' => return vunesc(&s[..i]),
            _ => {}
        }
    }
    vunesc(s)
}

#[test]
fn company_round_trip() {
    assert_eq!(vcompany(&vesc("ACME; Labs")), "ACME; Labs");
    assert_eq!(vcompany(r"ACME\; Labs;Research"), "ACME; Labs");
    assert_eq!(vcompany(r"ACME\\;Research"), "ACME\\");
}
// apps/musica/src/main.rs
fn eh_audio(x: &str) -> bool {
    matches!(x, "mp3" | "m4a" | "flac" | "wav" | "aac" | "ogg" | "wma" | "aif" | "aiff" | "opus")
}
fn mmss(s: f64) -> String {
    let t = s as i64;
    format!("{}:{:02}", t / 60, t % 60)
}
// apps/quicktime/src/main.rs
fn hms(s: f64) -> String {
    let t = s.max(0.0) as i64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{}:{:02}", t / 60, t % 60)
    }
}
// apps/relogio/src/main.rs
fn fmt_time(ms: u64, cs: bool) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else if cs {
        format!("{:02}:{:02},{:02}", s / 60, s % 60, ms / 10 % 100)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
fn duration_text(s: u32) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
// apps/clima/src/main.rs
fn parse_coord_pair(s: &str, require_decimal: bool) -> Option<(f64, f64)> {
    let norm = s.replace('，', ",");
    let parts: Vec<&str> = if norm.contains(',') {
        norm.split(',').map(str::trim).filter(|p| !p.is_empty()).collect()
    } else {
        norm.split_whitespace().collect()
    };
    if parts.len() != 2 {
        return None;
    }
    if require_decimal && !parts[0].contains('.') && !parts[1].contains('.') {
        return None;
    }
    let lat: f64 = parts[0].parse().ok()?;
    let lon: f64 = parts[1].parse().ok()?;
    if !lat.is_finite() || !lon.is_finite() || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    Some((lat, lon))
}
fn parse_manual_coords(q: &str) -> Option<(String, String, String)> {
    let trimmed = q.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((la, lo)) = parse_coord_pair(trimmed, false) {
        let lat = format!("{la:.4}");
        let lon = format!("{lo:.4}");
        return Some((format!("{lat}, {lon}"), lat, lon));
    }
    let norm = trimmed.replace('，', ",").replace('：', ":");
    if let Some((left, right)) = norm.rsplit_once(':') {
        if let Some((la, lo)) = parse_coord_pair(right.trim(), false) {
            let name = left.trim().trim_matches(|c| matches!(c, ',' | '-' | '|')).trim();
            let lat = format!("{la:.4}");
            let lon = format!("{lo:.4}");
            let label = if name.is_empty() { format!("{lat}, {lon}") } else { name.to_string() };
            return Some((label, lat, lon));
        }
    }
    let tokens: Vec<&str> = norm.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).collect();
    if tokens.len() >= 3 {
        let n = tokens.len();
        let tail = format!("{} {}", tokens[n - 2], tokens[n - 1]);
        if let Some((la, lo)) = parse_coord_pair(&tail, true) {
            let name = tokens[..n - 2].join(" ");
            let name = name.trim().trim_matches(|c| matches!(c, ',' | ':' | '-' | '|')).trim();
            let lat = format!("{la:.4}");
            let lon = format!("{lo:.4}");
            let label = if name.is_empty() { format!("{lat}, {lon}") } else { name.to_string() };
            return Some((label, lat, lon));
        }
    }
    None
}
fn cond_emoji(c: i32, day: bool) -> &'static str {
    match c {
        0 => {
            if day {
                "☀️"
            } else {
                "\u{1F319}"
            }
        }
        1 | 2 => {
            if day {
                "⛅"
            } else {
                "☁️"
            }
        }
        3 => "☁️",
        45 | 48 => "\u{1F32B}\u{FE0F}",
        51..=57 => "\u{1F326}\u{FE0F}",
        61..=67 | 80..=82 => "\u{1F327}\u{FE0F}",
        71..=77 | 85 | 86 => "❄️",
        x if x >= 95 => "⛈️",
        _ => "☁️",
    }
}
// apps/preview/src/main.rs
fn ext_of(p: &str) -> String {
    std::path::Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
fn is_pdf(p: &str) -> bool {
    ext_of(p) == "pdf"
}
fn is_image(p: &str) -> bool {
    ["png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "webp", "heic", "heif", "ico", "jfif", "avif", "dds", "jxr"].contains(&ext_of(p).as_str())
}
