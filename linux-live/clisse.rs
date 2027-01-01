//! Cairo/GTK bridge to Clisse. All per-window state lives on the GTK thread.
//! The raster path below can also run on private pixel buffers in workers.
use crate::{jelly, optics, press, profile};
use std::{cell::RefCell, collections::HashMap, sync::OnceLock};

#[repr(C)]
#[derive(Default)]
pub struct Response {
    sx: f32, sy: f32, dx: f32, dy: f32, glow: f32, shine: f32, moving: i32,
}

thread_local! {
    static INTERACTIONS: RefCell<HashMap<usize, (press::Press, jelly::Jelly)>> =
        RefCell::new(HashMap::new());
}

// IDs are opaque integers, never dereferenced. Remove on release settlement,
// unmap or cancellation. Separate controls can animate at the same time.
#[no_mangle]
pub extern "C" fn interaction(id: usize, event: i32, x: f32, y: f32,
                               w: f32, h: f32, dt: f32) -> Response {
    INTERACTIONS.with(|cells| {
        let mut all = cells.borrow_mut();
        if event == 0 {
            all.remove(&id);
            return Response::default();
        }
        let (press, gel) = all.entry(id).or_insert_with(||
            (press::Press::default(), jelly::Jelly::new(jelly::SEGMENT_GIVE)));
        let (x,y) = (x as f64,y as f64);
        let step = dt.clamp(0.,0.1) as f64;
        match event {
            1 => {
                press.down(x,y,press::Rect::new(0.,0.,w as f64,h as f64),false);
                gel.knock(w.min(120.) as f64);
            }
            2 => press.track(x,y),
            3 => press.up(),
            _ => (),
        }
        gel.step(step,0.);
        let moving = press.step(step) || gel.is_moving();
        let shape = gel.shape();
        let (sx,sy,dx,dy) = press.transform();
        let response = Response {
            sx: (sx*shape.x) as f32, sy: (sy*shape.y) as f32,
            dx: dx as f32, dy: dy as f32, glow: press.glow() as f32,
            shine: press.highlight() as f32, moving: moving as i32,
        };
        if !moving && !press.pressed() { all.remove(&id); }
        response
    })
}

#[derive(Clone,Copy,Default)]
struct Ray {
    dx: f32, dy: f32, fx: f32, fy: f32, light: f32, alpha: f32,
}

struct Surface {
    hw: f32, hh: f32, radius: f32, depth: f32, maximum: f32, bar: bool,
}

impl Surface {
    fn ray(&self, x: f32, y: f32) -> Ray {
        let p = optics::pull_bezel(x,y,self.hw,self.hh,self.radius,2.0,self.depth,self.maximum);
        if p.edge >= 0.5 { return Ray::default(); }
        let inside = -p.edge;
        let (fx,fy) = optics::fringe(p.x,p.y,inside,self.depth);
        let bend = p.amount*self.depth*if self.bar {0.35} else {1.12};
        let (_,rim) = optics::selection_rim(inside,p.x,p.y,false);
        Ray {
            dx:-p.x*bend, dy:-p.y*bend,
            fx:fx*0.86, fy:fy*0.86,
            // The full-width status bar cannot have a raised perimeter.
            light:if self.bar {0.} else {rim*0.78+0.105*p.amount},
            alpha:(inside+0.5).clamp(0.,1.),
        }
    }
}

#[inline]
fn sample(src:&[u8], w:usize, h:usize, x:f32, y:f32, c:usize) -> f32 {
    let x = x.clamp(0.,(w-1) as f32);
    let y = y.clamp(0.,(h-1) as f32);
    let (ix,iy) = (x as usize,y as usize);
    let (tx,ty) = (x-ix as f32,y-iy as f32);
    let row = |j:usize| {
        let start = (j*w+ix)*3+c;
        let a = src[start] as f32;
        let b = src[start+if ix+1<w {3} else {0}] as f32;
        a+(b-a)*tx
    };
    let a = row(iy);
    a+(row((iy+1).min(h-1))-a)*ty
}

pub fn paint(src:&[u8], dst:&mut [u8], w:usize,h:usize,r:f32,kind:u32) {
    static MAXIMUM: OnceLock<f32> = OnceLock::new();
    let hw=w as f32*0.5;
    let hh=h as f32*0.5;
    let radius=r.clamp(0.,hw.min(hh));
    let depth=hw.min(hh).min(if kind==6 {14.} else {9.});
    let shape=Surface { hw,hh,radius,depth,bar:kind==7,
        maximum:*MAXIMUM.get_or_init(optics::bezel_most) };
    let m=profile(kind);
    let (lo,hi,sat)=if shape.bar {(0.,1.,1.)}
        else {(m.dark_range.0,m.dark_range.1,m.saturation)};
    let range=hi-lo;
    let bias=255.*lo;
    // The optics depend only on distance along straight sides. Evaluate
    // Snell's law once per depth, not once per pixel of every blurred panel.
    let extent=radius.max(depth).ceil() as usize;
    let sides:Vec<_>=(0..extent).map(|d| {
        let u=d as f32+0.5;
        [shape.ray(u-hw,0.),shape.ray(hw-u,0.),
         shape.ray(0.,u-hh),shape.ray(0.,hh-u)]
    }).collect();
    let encode=|out:&mut [u8],rgb:[f32;3],a:f32,light:f32| {
        let l=rgb[0]*0.299+rgb[1]*0.587+rgb[2]*0.114;
        let base=bias+range*l*(1.-sat);
        for c in 0..3 {
            let toned=base+range*sat*rgb[c];
            out[c]=(toned+(255.-toned)*light) as u8;
        }
        out[3]=(a*255.) as u8;
    };
    for (y,row) in dst.chunks_exact_mut(w*4).enumerate() {
        let ey=y.min(h-1-y);
        for (x,out) in row.chunks_exact_mut(4).enumerate() {
            let ex=x.min(w-1-x);
            if ey>=extent && ex>=extent {
                let i=3*(y*w+x);
                encode(out,[src[i] as f32,src[i+1] as f32,src[i+2] as f32],1.,0.);
                continue;
            }
            let ray=if ex<extent && ey<extent {
                shape.ray(x as f32+0.5-hw,y as f32+0.5-hh)
            } else if ex<ey {sides[ex][(x>=w/2) as usize]}
            else {sides[ey][2+(y>=h/2) as usize]};
            let color=|c| {
                let k=1.-c as f32;
                sample(src,w,h,x as f32+ray.dx+k*ray.fx,y as f32+ray.dy+k*ray.fy,c)
            };
            encode(out,[color(0),color(1),color(2)],ray.alpha,ray.light);
        }
    }
}

#[test]
fn release_and_cleanup(){
    let down=interaction(10,1,12.,9.,100.,36.,0.016);
    assert!(down.glow>0.9 && down.moving==1 && down.sx!=1.);
    interaction(10,2,32.,12.,100.,36.,0.016);
    interaction(10,3,0.,0.,100.,36.,0.016);
    for _ in 0..240 {
        if interaction(10,4,0.,0.,100.,36.,0.016).moving==0 {break;}
    }
    INTERACTIONS.with(|cells|assert!(cells.borrow().is_empty()));
}

#[test]
fn glass_profiles(){
    for (w,h,kind,r) in [(8,4,1,36.),(1920,30,7,0.),(920,78,6,19.),(432,524,1,11.),(266,770,1,0.)] {
        let src:Vec<_>=(0..w*h).flat_map(|i|[(i%w%255) as u8,((i/w)*16%255) as u8,127]).collect();
        let mut dst=vec![0;w*h*4];
        let start=std::time::Instant::now();
        for _ in 0..8 {paint(&src,&mut dst,w,h,r,kind);}
        println!("Clisse {w}x{h} profile {kind}: {:?}/pass",start.elapsed()/8);
        assert_eq!(dst[4*(w*(h/2)+w/2)+3],255);
        if kind==7 {
            assert_eq!(dst[3],255);
            assert!(dst[4*(w/2)+1]>src[3*(w/2)+1]);
        }
    }
}
