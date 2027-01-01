//! Guest-only adapters for the portable Golden Gate application models.
use crate::{busca, repeat, timer, unidades};
use std::cell::RefCell;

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
    assert!(score("dock buyutme\nMasaüstü ve Dock\nBüyütme boyutu").is_some());
    assert_eq!(resolve(1,"5 ft in cm",0).as_deref(),Some("152,4 cm"));
    assert_eq!(resolve(2,"genislik = 1.500\n2 genislik =",0).as_deref(),Some("3.000"));
    assert_eq!(resolve(4,"00:10",100).as_deref(),Some("run 10"));
    assert_eq!(resolve(5,"",1100).as_deref(),Some("pause 9"));
    assert_eq!(resolve(5,"",20100).as_deref(),Some("run 9"));
    assert_eq!(resolve(7,"",29100).as_deref(),Some("done 0"));
    assert_eq!(resolve(8,"2028-01-31",0).as_deref(),Some("2028-02-29"));
}
