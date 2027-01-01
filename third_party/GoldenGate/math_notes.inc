// ---- Notas Matemáticas: resultado depois de "=" e variáveis destacadas
#[derive(Clone, Default)]
pub struct MathLine {
    pub math: bool,
    pub result: String,
    pub vars: Vec<(i32, i32)>, // (início, tamanho) das variáveis no texto
}
#[derive(Clone, Copy, PartialEq)]
enum TK {
    Num,
    Id,
    Op,
    LP,
    RP,
    End,
    Bad,
}
#[derive(Clone)]
struct Tok {
    k: TK,
    v: f64,
    s: String,
    op: char,
    pos: i32,
    len: i32,
}
fn tok(k: TK, pos: i32) -> Tok {
    Tok { k, v: 0.0, s: String::new(), op: '\0', pos, len: 0 }
}
fn is_id_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}
fn is_id_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
/// número em pt-BR ou en: "1.500", "1500,5", "1,800" (milhar), "2.5"
fn parse_number(s: &[char], i: &mut usize) -> f64 {
    let mut raw = String::new();
    while *i < s.len() && (s[*i].is_ascii_digit() || ((s[*i] == '.' || s[*i] == ',') && *i + 1 < s.len() && s[*i + 1].is_ascii_digit())) {
        raw.push(s[*i]);
        *i += 1;
    }
    let (ld, lc) = (raw.rfind('.'), raw.rfind(','));
    let dec = match (ld, lc) {
        (Some(d), Some(c)) => Some(if d > c { '.' } else { ',' }),
        _ => {
            let c = if ld.is_some() { Some('.') } else if lc.is_some() { Some(',') } else { None };
            c.and_then(|c| {
                let cnt = raw.matches(c).count();
                let last = raw.rfind(c).unwrap();
                let tres = raw.len() - last - 1 == 3 && last <= 3;
                let milhar = cnt > 1 || tres;
                (!milhar).then_some(c)
            })
        }
    };
    let num: String = raw.chars().filter_map(|c| if c.is_ascii_digit() { Some(c) } else if Some(c) == dec { Some('.') } else { None }).collect();
    num.parse().unwrap_or(0.0)
}
fn lex(s: &[char], start: usize, end: usize) -> Vec<Tok> {
    let mut t = Vec::new();
    let mut i = start;
    while i < end {
        let c = s[i];
        if c == ' ' || c == '\t' || c == '\u{A0}' {
            i += 1;
            continue;
        }
        let pos = i as i32;
        if c == 'R' && i + 1 < s.len() && s[i + 1] == '$' {
            i += 2; // R$ 10
            continue;
        }
        if matches!(c, '$' | '€' | '£') {
            i += 1;
            t.push(Tok { op: '$', len: 1, ..tok(TK::Op, pos) });
            continue;
        }
        if c.is_ascii_digit() {
            let mut v = parse_number(s, &mut i);
            if i < end && s[i] == '%' {
                v /= 100.0;
                i += 1;
            }
            t.push(Tok { v, len: i as i32 - pos, ..tok(TK::Num, pos) });
            continue;
        }
        if is_id_start(c) {
            while i < end && is_id_char(s[i]) {
                i += 1;
            }
            t.push(Tok { s: s[pos as usize..i].iter().collect(), len: i as i32 - pos, ..tok(TK::Id, pos) });
            continue;
        }
        if c == '(' || c == ')' {
            t.push(tok(if c == '(' { TK::LP } else { TK::RP }, pos));
            i += 1;
            continue;
        }
        let op = match c {
            '+' => '+',
            '-' | '−' | '–' => '-',
            '*' | '×' | '⋅' | '·' => '*',
            '/' | '÷' => '/',
            '^' => '^',
            '√' => 'r',
            _ => {
                t.push(tok(TK::Bad, pos));
                return t;
            }
        };
        t.push(Tok { op, ..tok(TK::Op, pos) });
        i += 1;
    }
    t.push(tok(TK::End, end as i32));
    t
}
struct Parser<'a> {
    t: &'a [Tok],
    i: usize,
    vars: &'a HashMap<String, f64>,
    ok: bool,
    money: bool,
    used_op: bool,
    hits: Vec<(i32, i32)>,
}
impl<'a> Parser<'a> {
    fn is_op(&self, o: char) -> bool {
        self.t[self.i].k == TK::Op && self.t[self.i].op == o
    }
    fn expr(&mut self) -> f64 {
        let mut v = self.term();
        while self.ok && (self.is_op('+') || self.is_op('-')) {
            let o = self.t[self.i].op;
            self.i += 1;
            self.used_op = true;
            let r = self.term();
            v = if o == '+' { v + r } else { v - r };
        }
        v
    }
    fn term(&mut self) -> f64 {
        let mut v = self.pow();
        loop {
            if !self.ok {
                return v;
            }
            let k = &self.t[self.i];
            if self.is_op('*') || self.is_op('/') {
                let o = k.op;
                self.i += 1;
                self.used_op = true;
                let r = self.pow();
                v = if o == '*' { v * r } else { v / r };
                continue;
            }
            if k.k == TK::Id && k.s.to_lowercase() == "x" && !self.vars.contains_key("x") {
                self.i += 1; // 2 x 3
                self.used_op = true;
                v *= self.pow();
                continue;
            }
            if k.k == TK::LP || (k.k == TK::Id && self.vars.contains_key(&k.s.to_lowercase())) {
                self.used_op = true; // 2(3) / 2 largura
                v *= self.pow();
                continue;
            }
            return v;
        }
    }
    fn pow(&mut self) -> f64 {
        let b = self.unary();
        if self.ok && self.is_op('^') {
            self.i += 1;
            self.used_op = true;
            let e = self.pow();
            return b.powf(e);
        }
        b
    }
    fn unary(&mut self) -> f64 {
        for (o, f) in [('-', -1.0), ('+', 1.0)] {
            if self.is_op(o) {
                self.i += 1;
                return f * self.unary();
            }
        }
        if self.is_op('$') {
            self.i += 1;
            self.money = true;
            return self.unary();
        }
        if self.is_op('r') {
            self.i += 1;
            self.used_op = true;
            return self.unary().sqrt();
        }
        self.atom()
    }
    fn atom(&mut self) -> f64 {
        let k = self.t[self.i].clone();
        match k.k {
            TK::Num => {
                self.i += 1;
                return k.v;
            }
            TK::LP => {
                self.i += 1;
                let v = self.expr();
                if self.t[self.i].k == TK::RP {
                    self.i += 1;
                } else {
                    self.ok = false;
                }
                return v;
            }
            TK::Id => {
                let n = k.s.to_lowercase();
                let f: Option<fn(f64) -> f64> = match n.as_str() {
                    "sqrt" | "raiz" => Some(f64::sqrt),
                    "sin" | "sen" => Some(f64::sin),
                    "cos" => Some(f64::cos),
                    "tan" => Some(f64::tan),
                    "ln" => Some(f64::ln),
                    "log" => Some(f64::log10),
                    "abs" => Some(f64::abs),
                    _ => None,
                };
                if let Some(f) = f.filter(|_| self.t[self.i + 1].k == TK::LP) {
                    self.i += 1;
                    self.used_op = true;
                    return f(self.atom());
                }
                if n == "pi" || n == "π" {
                    self.i += 1;
                    return std::f64::consts::PI;
                }
                if let Some(v) = self.vars.get(&n) {
                    self.hits.push((k.pos, k.len));
                    self.i += 1;
                    self.used_op = true;
                    return *v;
                }
            }
            _ => {}
        }
        self.ok = false;
        0.0
    }
}
/// número no formato do Brasil: 1.800 / 2,5 / 0,333333
fn format_num(v: f64, money: bool) -> String {
    if !v.is_finite() {
        return tr("Erro");
    }
    let s = if money {
        format!("{v:.2}")
    } else if v.abs() >= 1e15 {
        format!("{v:e}")
    } else {
        let s = format!("{v:.10}");
        let s = s.trim_end_matches('0');
        s.trim_end_matches('.').to_string()
    };
    let neg = s.starts_with('-');
    let s = s.trim_start_matches('-');
    let (ip, fp) = s.split_once('.').unwrap_or((s, ""));
    let mut ip = ip.to_string();
    if !ip.contains('e') {
        let mut k = ip.len() as i32 - 3;
        while k > 0 {
            ip.insert(k as usize, '.');
            k -= 3;
        }
    }
    format!("{}{}{ip}{}", if neg { "-" } else { "" }, if money { "R$ " } else { "" }, if fp.is_empty() { String::new() } else { format!(",{fp}") })
}
pub fn eval_math(ps: &[Para]) -> Vec<MathLine> {
    let mut out = vec![MathLine::default(); ps.len()];
    let mut vars: HashMap<String, f64> = HashMap::new();
    for (li, p) in ps.iter().enumerate() {
        // índices em UTF-16, como o editor (os caracteres fora do BMP contam 2)
        let s: Vec<char> = String::from_utf16_lossy(&p.text).chars().collect();
        if s.is_empty() || s.len() > 400 || p.style == S_MONO || s.iter().any(|c| c.len_utf16() > 1) {
            continue;
        }
        let m = &mut out[li];
        let mut end = s.len();
        while end > 0 && (s[end - 1] == ' ' || s[end - 1] == '\t') {
            end -= 1;
        }
        let wants = end > 0 && s[end - 1] == '=';
        let expr_end = if wants { end - 1 } else { end };
        // "nome = expr": a variável
        let (mut start, mut def_name, mut def) = (0usize, String::new(), (-1, 0));
        let mut i = 0;
        while i < s.len() && (s[i] == ' ' || s[i] == '\t') {
            i += 1;
        }
        let a = i;
        if i < s.len() && is_id_start(s[i]) {
            while i < s.len() && is_id_char(s[i]) {
                i += 1;
            }
            let id_end = i;
            while i < s.len() && s[i] == ' ' {
                i += 1;
            }
            if i < expr_end && s[i] == '=' {
                def_name = s[a..id_end].iter().collect::<String>().to_lowercase();
                def = (a as i32, (id_end - a) as i32);
                start = i + 1;
            }
        }
        if start >= expr_end && !wants {
            continue;
        }
        let toks = lex(&s, start, expr_end);
        if toks.last().map(|t| t.k) != Some(TK::End) || toks.len() == 1 {
            continue;
        }
        let mut pr = Parser { t: &toks, i: 0, vars: &vars, ok: true, money: false, used_op: false, hits: Vec::new() };
        let v = pr.expr();
        if !pr.ok || toks[pr.i].k != TK::End {
            continue;
        }
        let (used, money, hits) = (pr.used_op, pr.money, std::mem::take(&mut pr.hits));
        if !def_name.is_empty() {
            vars.insert(def_name.clone(), v);
            m.math = true;
            m.vars.push(def);
        }
        if wants && (used || !def_name.is_empty() || !hits.is_empty()) {
            m.math = true;
            m.result = format_num(v, money);
        }
        if m.math {
            m.vars.extend(hits);
        }
    }
    out
}
