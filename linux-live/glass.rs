//! Linux ABI for Golden Gate. Original portable sections are included unchanged.
#![allow(dead_code)]
use std::{cell::RefCell, collections::HashMap};
#[path="../third_party/Clisse/optics.rs"] mod optics;
#[path="../third_party/Clisse/spring.rs"] mod spring;
#[path="../third_party/Clisse/jelly.rs"] mod jelly;
#[path="../third_party/Clisse/press.rs"] mod press;
#[path="../third_party/Clisse/button.rs"] mod button;
#[path="../third_party/Clisse/switch.rs"] mod switch;
#[path="../third_party/Clisse/slider.rs"] mod slider;
mod clisse;
#[path="../third_party/GoldenGate/idioma_tr.rs"] mod idioma;
#[path="../third_party/GoldenGate/unidades.rs"] mod unidades;
#[path="../third_party/GoldenGate/timer.rs"] mod timer;
#[path="../third_party/GoldenGate/repeat.rs"] mod repeat;
#[path="../third_party/GoldenGate/busca.rs"] mod busca;
mod content;
#[path="../third_party/GoldenGate/sidebar.rs"] mod sidebar;
#[no_mangle]
pub extern "C" fn category(index:usize, out:*mut u8, len:usize)->u32 {
    if let Some(&(key,group,color)) = sidebar::ITEMS.get(index) {
        if !out.is_null() && key.len()<len {
            // The caller provides a writable output buffer of len bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(key.as_ptr(),out,key.len());
                out.add(key.len()).write(0);
            }
            return (group<<24)|color;
        }
    }
    0
}
fn velocidade() -> f32 { 1.0 }
include!("../third_party/GoldenGate/liquid_native.inc");
include!("../third_party/GoldenGate/materials.inc");
include!("../third_party/GoldenGate/shell_geometry.inc");
include!("../third_party/GoldenGate/dock_material.inc");

mod live {
    include!("../third_party/GoldenGate/live.inc");
    #[derive(Copy,Clone)]
    struct BoxY { left:i32,top:i32,right:i32,bottom:i32 }
    include!("../third_party/GoldenGate/genie.inc");
    struct Item { path:String,name:String,dir:bool,stack:bool }
    fn ext_of(s:&str)->String { s.to_ascii_lowercase() }
    fn lower(s:&str)->String { s.to_lowercase() }
    #[no_mangle]
    pub extern "C" fn stack_type(ext:u64,shot:i32)->i32 {
        let bytes=ext.to_le_bytes();
        let suffix=String::from_utf8_lossy(&bytes);
        kind_of(&Item{path:suffix.trim_end_matches(char::from(0)).into(),
            name:if shot!=0 {"screenshot".into()} else {String::new()},dir:false,stack:false})
    }
    #[no_mangle]
    pub extern "C" fn gate_metric(i:usize)->f32 {
        [DURATION,MAX_STRIPS as f32,center::PW,center::BLOCK,center::RADIUS,
         notes::CARD_W,notes::WIDGET_S,notes::WIDGET_GAP,search::RADIUS,
         search::ROW_H,prefs::PAD,prefs::GROUP_GAP,prefs::SEARCH_H,center::CONN_H]
         .get(i).copied().unwrap_or(0.)
    }
    #[no_mangle]
    pub extern "C" fn edge(dist:i32,reveal:f32,height:f32)->i32 {
        near(true,dist,reveal,height,1.) as i32
    }
    #[no_mangle]
    pub extern "C" fn conceal(value:f32)->f32 {1.-super::ease_in_out(value.clamp(0.,1.))}
    #[repr(C)]
    pub struct Band { left:f32, right:f32, top:f32, bottom:f32, alpha:f32 }
    #[no_mangle]
    pub extern "C" fn genie_band(p:f32,v0:f32,v1:f32,w:i32,h:i32,x:i32,y:i32,t:i32)->Band {
        let (left,right,top,bottom)=strip(p,v0,v1,
            BoxY{left:0,right:w,top:0,bottom:h},
            BoxY{left:x,right:x.saturating_add(t),top:y,bottom:y.saturating_add(t)});
        Band{left,right,top,bottom,alpha:genie_fade(p)}
    }
    // Interpolate the imported curve at each destination scanline. Each
    // boundary is evaluated just once per frame, independent of pixel count.
    fn blend(a:u32,b:u32,t:u32)->u32 {
        let mix = |x:u32,y:u32| {
            let mask = 0x00ff00ff;
            (((x & mask)*(256-t)+(y & mask)*t)>>8)&mask
        };
        mix(a,b)|(mix(a>>8,b>>8)<<8)
    }

    fn raster(src:&[u32],dst:&mut [u32],w:usize,h:usize,stride:usize,
              x:i32,y:i32,tile:i32,progress:f32) {
        let height=dst.len()/stride;
        let offset=(-x.clamp(-8192,8192)).max(0) as f32;
        dst.fill(0);
        let count=MAX_STRIPS.min((h/5).max(16) as i32);
        let edge = |j:i32| {
            let f=j as f32/count as f32;
            genie_band(progress,f,f,w as i32,h as i32,x,y,tile)
        };
        let mut a=edge(0);
        let coord=|v:f32| ((v-0.5).ceil() as usize).min(height);
        for j in 1..=count {
            let b=edge(j);
            for row in coord(a.top)..coord(b.top) {
                let f=((row as f32+0.5-a.top)/(b.top-a.top)).clamp(0.,1.);
                let l=offset+a.left+(b.left-a.left)*f;
                let r=offset+a.right+(b.right-a.right)*f;
                if r<=l {continue;}
                let sy=(((j-1) as f32+f)*h as f32/count as f32-0.5).clamp(0.,(h-1) as f32);
                let iy=sy as usize;
                let fy=((sy-iy as f32)*256.) as u32;
                let s0=&src[iy*w..][..w];
                let s1=&src[(iy+1).min(h-1)*w..][..w];
                let target=&mut dst[row*stride..][..stride];
                let start=(l.floor() as usize).min(stride);
                let end=(r.ceil() as usize).min(stride);
                let step=w as f32/(r-l);
                for col in start..end {
                    let sx=((col as f32+0.5-l)*step-0.5).clamp(0.,(w-1) as f32);
                    let ix=sx as usize;
                    let next=(ix+1).min(w-1);
                    let fx=((sx-ix as f32)*256.) as u32;
                    let color=blend(blend(s0[ix],s0[next],fx),blend(s1[ix],s1[next],fx),fy);
                    let coverage=(r.min(col as f32+1.)-l.max(col as f32)).clamp(0.,1.);
                    target[col]=blend(0,color,(coverage*256.) as u32);
                }
            }
            a=b;
        }
    }

    // SAFETY: the caller owns two distinct, aligned, contiguous ARGB32
    // images for this synchronous call. No borrow survives the return.
    #[no_mangle]
    pub unsafe extern "C" fn genie_pixels(src:*const u32,n:usize,dst:*mut u32,m:usize,
            w:usize,h:usize,stride:usize,x:i32,y:i32,tile:i32,p:f32)->i32 {
        if src.is_null() || dst.is_null() || !src.is_aligned() || !dst.is_aligned()
            || !(1..=8192).contains(&w) || !(1..=4320).contains(&h)
            || !(1..=8192).contains(&stride) || n!=w*h || m>stride*4320 || m%stride!=0
            || !(0.0..=1.0).contains(&p) {return 0;}
        // SAFETY: lengths checked above, storage guaranteed by caller.
        let (input,output)=unsafe{(std::slice::from_raw_parts(src,n),std::slice::from_raw_parts_mut(dst,m))};
        raster(input,output,w,h,stride,x,y,tile,p);
        1
    }

    #[test]
    fn continuous_edges(){
        let src=vec![0xffffffff;120*80];
        let mut dst=vec![0;120*120];
        raster(&src,&mut dst,120,80,120,45,95,20,0.);
        assert_eq!(&dst[..120*80],src.as_slice());
        raster(&src,&mut dst,120,80,120,45,95,20,0.42);
        assert!(dst.iter().any(|p| *p>0 && *p<0xffffffff));
        assert!(dst.iter().any(|p| *p==0));
    }
    #[test]
    fn edge_and_funnel(){
        assert_eq!((edge(1,0.,80.),edge(4,0.,80.),edge(85,1.,80.)),(1,0,1));
        let frame=|p|genie_band(p,0.,1.,900,600,220,800,50);
        assert_eq!(frame(0.).right,900.);
        assert!(frame(0.33).right<900.);
        assert_eq!(frame(1.).bottom,850.);
        assert_eq!(frame(1.).alpha,0.);
    }
}

mod indicator {
    use super::{Material,Spring,Tuning,lerp,RefCell};
    const POINTS:f32=0.01;
    fn reduzir_movimento()->bool {false}
    fn tuning(t:Tuning)->Tuning {t}
    include!("../third_party/GoldenGate/thumb.inc");
    use super::smoothstep;
    #[derive(Clone,Copy,Debug,Default)]
    pub struct RectF {left:f32,top:f32,right:f32,bottom:f32}
    impl V2 {
        pub fn max(self,o:V2)->V2 {v2(self.x.max(o.x),self.y.max(o.y))}
    }
    include!("../third_party/GoldenGate/surgir.inc");
    #[repr(C)]
    pub struct Popup {x:f32,y:f32,w:f32,h:f32,alpha:f32,show:f32,r:f32}
    // The imported springs have a closed-form step. Evaluating at elapsed
    // time keeps each nested menu independent without exporting raw handles.
    #[no_mangle]
    pub extern "C" fn popup_frame(w:f32,h:f32,t:f32,r:f32)->Popup {
        let mut state=Surgir::default();
        let start=RectF{left:0.,top:0.,right:36.,bottom:20.};
        let end=RectF{left:0.,top:0.,right:w,bottom:h};
        let f=state.passo(true,start,end,r,t.clamp(0.,1.));
        let s=f.shape;
        Popup{x:s.left,y:s.top,w:s.right-s.left,h:s.bottom-s.top,
              alpha:f.presence,show:f.show,r:f.raio}
    }
    #[test]
    fn expanded(){
        let a=popup_frame(240.,320.,0.02,11.);
        let b=popup_frame(240.,320.,1.,11.);
        assert!(a.h<b.h && a.show<b.show);
        assert!((b.w-240.).abs()<0.05 && (b.h-320.).abs()<0.05);
    }
    thread_local! {static TRACK:RefCell<Thumb> = RefCell::new(Thumb::default());}
    #[repr(C)]
    pub struct Slide {center:f32,length:f32,width:f32,lift:f32,moving:i32}
    #[no_mangle]
    pub extern "C" fn slide(y:f32,h:f32,w:f32,dt:f32,raised:i32)->Slide {
        TRACK.with(|t| {
            let mut thumb=t.borrow_mut();
            if dt<=0. { *thumb=Thumb::default(); }
            let f=thumb.step_flex(dt.clamp(0.001,0.08),y,Tuning::SMOOTH,raised!=0,
                v2(h,w),v2(h+6.,w+4.),ThumbFlex::BLOB.liquid(Material::BLOB.liquidity));
            Slide{center:thumb.pos.value,length:f.size.x,width:f.size.y,lift:f.lift,moving:f.movendo as i32}
        })
    }
    #[test]
    fn changed_selection() {
        assert_eq!(slide(20.,30.,200.,0.,0).center,20.);
        let f=slide(110.,30.,200.,0.016,1);
        assert!(f.center>20. && f.center<110. && f.lift>0.);
        for _ in 0..120 {slide(50.,30.,200.,0.016,0);}
        let f=slide(50.,30.,200.,0.016,0);
        assert_eq!((f.center,f.moving),(50.,0));
    }
}

mod mesa {
    fn golden()->bool { true }
    fn tahoe()->bool { true }
    fn system1()->bool { false }
    fn sequoia()->bool { false }
    fn mac26()->bool { true }
    fn show_folder_line()->bool { false }
    include!("../third_party/GoldenGate/app_geometry.inc");
    #[derive(Default)]
    struct Medidas { icon:f32, texto:f32, label_h:f32, cell_w:f32, cell_h:f32 }
    include!("../third_party/GoldenGate/mesa_menu.inc");
    #[no_mangle]
    pub extern "C" fn metric(index:usize, icon:f32)->f32 {
        let mut m=Medidas::default();
        measure(&mut m,icon.clamp(16.,128.),12.,0.);
        [m.cell_w,m.cell_h,m.texto,m.label_h,item_h(),sep_h(),pad_y(),inset(),
            hot_r(),card_r(),MIN_W,FONT_SZ,icon_cx(),row_h(),TOOLBAR_H,WEEKHEAD,ROW2,PADX,G_TITLE]
            .get(index).copied().unwrap_or(0.)
    }
    #[test]
    fn golden_defaults(){
        assert_eq!((metric(0,64.),metric(1,64.)),(106.,108.));
        assert_eq!((metric(4,64.),metric(9,64.)),(24.,11.));
    }
}

// shell/src/dock.rs layout(): shift_of(rx), with the rest origin at screen center.
#[no_mangle]
pub extern "C" fn shift(center:f32,tile:f32)->f32 {
    STATE.with(|s| {
        let s=s.borrow();
        let range=(3.0*tile).max(1.0);
        range*s.amount.value*mag_integral((center-s.pointer.value)/range)
    })
}

fn profile(kind:u32)->Material {
    match kind {
        1=>Material::THICK, 2=>Material::CLEAR, 3=>Material::LENS,
        4=>Material::BLOB, 5=>Material::BLOB_LABELS, 6=>dock_material(), _=>Material::REGULAR
    }
}

#[derive(Default)]
struct Dock {
    pointer: Spring,
    amount: Spring,
    light: LuzSegue,
    old_x: f32,
}
thread_local! { static STATE: RefCell<Dock> = RefCell::new(Dock::default()); }

#[no_mangle]
pub extern "C" fn advance(x: f32, y: f32, dt: f32) -> i32 {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let dt = dt.clamp(0.001, 0.1);
        if x >= 0.0 { s.old_x = x; }
        let target = s.old_x;
        let mut moving = s.pointer.step(target, Tuning::new(0.10, 1.0), dt);
        moving |= s.amount.step(if x < 0.0 {0.0} else {1.0}, Tuning::SMOOTH, dt);
        moving |= s.light.passo(x,y,dt);
        if !moving && x < 0.0 { s.pointer = Spring::default(); }
        moving as i32
    })
}
#[no_mangle]
pub extern "C" fn light(axis:i32)->f32 {
    STATE.with(|s| if axis==0 {s.borrow().light.x} else {s.borrow().light.y})
}

// Keep velocity when a pointer reverses or crosses another slot mid-animation.
#[repr(C)]
pub struct Motion { value:f32, velocity:f32 }
#[no_mangle]
pub extern "C" fn glide(value:f32,velocity:f32,target:f32,dt:f32,mode:i32)->Motion {
    let tune=match mode {1=>(1560.,72.),2=>press::POINTER.press,_=>(880.,51.)};
    let mut sp=spring::Spring::new(value as f64,tune);
    sp.throw(target as f64,velocity as f64);
    sp.step(dt as f64);
    // Snap below visible precision, or f32 rounding can keep GTK awake forever.
    if (sp.value()-target as f64).abs()<0.005 && sp.velocity().abs()<0.06 {
        return Motion{value:target,velocity:0.};
    }
    Motion{value:sp.value() as f32,velocity:sp.velocity() as f32}
}

#[test]
fn tracking(){
    advance(20.,10.,0.016);
    advance(180.,50.,0.016);
    assert!(light(0)>20. && light(0)<180.);
    advance(-1.,10.,0.016);
    assert_eq!(light(0),-1.);
    let mut p=glide(0.,0.,100.,0.016,0);
    assert!(p.value>0. && p.value<100.);
    for _ in 0..90 {p=glide(p.value,p.velocity,12.,0.016,0);}
    assert_eq!((p.value,p.velocity),(12.,0.));
}
#[no_mangle]
pub extern "C" fn zoom(center: f32, tile: f32) -> f32 {
    STATE.with(|s| {
        let s = s.borrow();
        mag_falloff_curve((center-s.pointer.value).abs(), 3.0*tile, true)*s.amount.value
    })
}
#[no_mangle]
pub extern "C" fn transition(t:f32)->f32 { ease_out(t) }

#[no_mangle]
pub extern "C" fn blur_radius(kind:u32)->f32 { profile(kind).blur }

/// # Safety
/// Caller holds non-overlapping RGB and RGBA byte arrays of the specified
/// lengths alive until return. The GTK adapter allocates both, no retained refs.
#[no_mangle]
pub unsafe extern "C" fn render(src:*const u8, n:usize, dst:*mut u8, count:usize,
                               width:usize, height:usize, radius:f32, kind:u32)->i32 {
    if !(8..=8192).contains(&width) || !(4..=4320).contains(&height)
        || width*height>4_194_304 || kind>7
        || src.is_null() || dst.is_null() || !radius.is_finite()
        || n!=width*height*3 || count!=width*height*4 {return 0}
    // SAFETY: fixed lengths checked above and allocations owned by caller.
    let input=unsafe{std::slice::from_raw_parts(src,n)};
    let output=unsafe{std::slice::from_raw_parts_mut(dst,count)};
    clisse::paint(input,output,width,height,radius,kind);
    1
}

#[test]
fn verify() {
    assert_eq!(zoom(0.0,48.0),0.0);
    for _ in 0..100 {advance(50.0,12.0,0.016);}
    assert!((zoom(50.0,48.0)-1.0).abs()<0.01);
    assert_eq!(zoom(200.0,48.0),0.0);
    assert!((shift(50.0,48.0)).abs()<0.01);
    assert!((shift(200.0,48.0)-72.0).abs()<0.01);
    assert!((shift(-100.0,48.0)+72.0).abs()<0.01);
    let input=vec![91;320*60*3];
    let mut output=vec![0;320*60*4];
    // SAFETY: these independent allocations remain live throughout both calls.
    unsafe {
        for kind in (0..=6).rev() {
            assert_eq!(render(input.as_ptr(),input.len(),output.as_mut_ptr(),output.len(),320,60,20.0,kind),1);
            assert_eq!(render(input.as_ptr(),input.len(),output.as_mut_ptr(),output.len(),60,320,20.0,kind),1);
        }
        assert_eq!(render(input.as_ptr(),input.len(),output.as_mut_ptr(),output.len(),320,60,20.0,0),1);
        assert_eq!(render(input.as_ptr(),1,output.as_mut_ptr(),output.len(),320,60,20.0,0),0);
    }
    assert_eq!(output[3],0);
    assert_eq!(output[4*(320*30+160)+3],255);
    assert_ne!(output[160*4],output[(30*320+160)*4]);
}
