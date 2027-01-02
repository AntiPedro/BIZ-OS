//! Guest-only adapters for the portable Golden Gate application models.
use crate::{busca, repeat, timer, unidades};
use std::cell::RefCell;
include!("../third_party/GoldenGate/suite.inc");

fn comma(text:String) -> String { text.replace('.',",") }

mod notes {
    use std::collections::HashMap;
    use crate::idioma::tr;
    const S_MONO: u8 = 4;
    pub struct Para { pub text: Vec<u16>, pub style: u8 }
    include!("../third_party/GoldenGate/math_notes.inc");
}

fn score(input: &str) -> Option<String> {
    let mut parts = input.splitn(3, '\n');
    let q = busca::Consulta::new(parts.next()?);
    let mut index = busca::IndicePainel::new(parts.next()?.into());
    let row = parts.next()?;
    if !row.is_empty() { index.adicionar(row.into(), 32, None); }
    if let Some((n,_)) = index.buscar(&q,false) { return Some((n+1000).to_string()); }
    if q.aceita_correcao() {
        return index.buscar(&q,true).map(|(n,_)| n.to_string());
    }
    None
}

fn note_result(text: &str) -> Option<String> {
    let lines: Vec<_> = text.lines().map(|s|notes::Para{
        text:s.encode_utf16().collect(),style:0
    }).collect();
    if lines.len()>200 { return None; }
    notes::eval_math(&lines).into_iter().rev().find(|r|!r.result.is_empty()).map(|r|r.result)
}

thread_local! { static CLOCK: RefCell<Option<timer::Timer>> = const { RefCell::new(None) }; }

fn clock(action: u32, value: &str, now: u64) -> Option<String> {
    CLOCK.with(|slot| {
        let mut active = slot.borrow_mut();
        match action {
            4 => {
                let seconds = timer::parse_duration(value)?;
                *active = Some(timer::Timer::new(0,timer::Preset{ seconds,..Default::default() },now));
            }
            5 => active.as_mut()?.toggle(now),
            6 => *active = None,
            _ => (),
        }
        let t = active.as_mut()?;
        t.finish_if_due(now);
        let status = match t.state {
            timer::State::Running{..} => "run",
            timer::State::Paused{..} => "pause",
            timer::State::Finished => "done",
        };
        Some(format!("{status} {}", t.remaining(now).div_ceil(1000)))
    })
}

fn resolve(action:u32, input:&str, now:u64) -> Option<String> {
    match action {
        0 if input.len()<=2048 => score(input),
        1 => unidades::converte_frase(&input.replace('→'," to ")),
        2 => note_result(input),
        3 => Some(timer::PRESET_MINUTES.map(|n|n.to_string()).join(" ")),
        4..=7 if now<u64::MAX-86_400_000 => clock(action,input,now),
        8 => {
            let mut parts=input.split('-').map(str::parse::<u16>);
            let (y,m,d)=(parts.next()?.ok()?,parts.next()?.ok()?,parts.next()?.ok()?);
            if !(1..9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {return None;}
            let (y,m,d)=repeat::add_months(y,m,d,1);
            Some(format!("{y:04}-{m:02}-{d:02}"))
        }
        10 => {
            let mut fields = input.split_whitespace();
            let op = fields.next()?;
            let x = fields.next()?.parse::<f64>().ok()?;
            let arg = fields.next()?;
            let v = match arg {
                "rad" | "deg" => func_in_units(op, x, arg == "rad"),
                _ => bin(op, x, arg.parse().ok()?),
            };
            v.is_finite().then(|| v.to_string())
        }
        11 => Some(fold(input)),
        12 => Some(initials(input)),
        13 => Some(vesc(input)),
        14 => Some(vunesc(input)),
        15 => Some(vcompany(input)),
        16 => parse_manual_coords(input).map(|(name,lat,lon)| format!("{lat}\t{lon}\t{name}")),
        17 => Some(fmt_time(input.parse().ok()?,true)),
        18 => Some(if is_image(input) {"preview"} else if is_pdf(input) {"pdf"}
                   else if eh_audio(&ext_of(input)) {"music"} else {return None}.into()),
        19 => Some(hms(input.parse().ok()?)),
        20 => Some(mmss(input.parse().ok()?)),
        21 => Some(duration_text(input.parse().ok()?)),
        22 => {
            let (code,day) = input.split_once(' ')?;
            Some(cond_emoji(code.parse().ok()?,day=="1").into())
        }
        23 => Some(pct(input.parse().ok()?)),
        24 => Some(cpu_time(input.parse().ok()?)),
        25 => {
            let prefix = input.split_whitespace().map(str::parse::<u8>).collect::<Result<Vec<_>,_>>().ok()?;
            let encoding = TextEncoding::detect(&prefix);
            let name = match encoding {
                TextEncoding::Utf8 => "utf-8",
                TextEncoding::Utf8Bom => "utf-8-sig",
                TextEncoding::Utf16Le => "utf-16-le",
            };
            Some(format!("{name} {}",encoding.bom().len()))
        }
        _ => None,
    }
}

/// # Safety
/// GTK supplies disjoint input and output buffers valid for the duration of
/// this call. UTF-8 lengths are bytes, and neither pointer is retained.
#[no_mangle]
pub unsafe extern "C" fn app_query(action:u32, src:*const u8,n:usize,now:u64,
                                      dst:*mut u8,cap:usize) -> usize {
    if n>16384 || src.is_null() || dst.is_null() {return 0;}
    // SAFETY: the caller owns n initialized bytes until return.
    let Ok(s)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(src,n)}) else {return 0;};
    let Ok(Some(t))=std::panic::catch_unwind(||resolve(action,s,now)) else {return 0;};
    if t.len()>cap {return 0;}
    // SAFETY: the result fits and is allocated independently of the caller.
    unsafe {std::ptr::copy_nonoverlapping(t.as_ptr(),dst,t.len());}
    t.len()
}

#[test]
fn live_models() {
    assert_eq!(resolve(25,"255 254 65",0).as_deref(),Some("utf-16-le 2"));
    assert_eq!(resolve(24,"615000000",0).as_deref(),Some("1:01,50"));
    assert_eq!(resolve(10,"sin 90 deg",0).as_deref(),Some("1"));
    assert!(resolve(10,"tan 90 deg",0).is_none());
    assert_eq!(resolve(10,"√ -8 3",0).as_deref(),Some("-2"));
    assert_eq!(resolve(16,"Ev: 41, 29",0).as_deref(),Some("41.0000\t29.0000\tEv"));
    assert!(resolve(16,"91.1, -10",0).is_none());
    assert_eq!(resolve(17,"61500",0).as_deref(),Some("01:01,50"));
    assert_eq!(resolve(18,"music.FLAC",0).as_deref(),Some("music"));
    assert_eq!(resolve(19,"3601",0).as_deref(),Some("1:00:01"));
    assert!(score("dock buyutme\nMasaüstü ve Dock\nBüyütme boyutu").is_some());
    assert_eq!(resolve(1,"5 ft in cm",0).as_deref(),Some("152,4 cm"));
    assert_eq!(resolve(2,"genislik = 1.500\n2 genislik =",0).as_deref(),Some("3.000"));
    assert_eq!(resolve(4,"00:10",100).as_deref(),Some("run 10"));
    assert_eq!(resolve(5,"",1100).as_deref(),Some("pause 9"));
    assert_eq!(resolve(5,"",20100).as_deref(),Some("run 9"));
    assert_eq!(resolve(7,"",29100).as_deref(),Some("done 0"));
    assert_eq!(resolve(8,"2028-01-31",0).as_deref(),Some("2028-02-29"));
}
