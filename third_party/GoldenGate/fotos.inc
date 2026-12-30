// apps/fotos/src/main.rs layout(), adapted input and output.
struct Grid { sb:f32, gap:f32, cell:f32 }
struct Size { width:f32 }
fn grid(width:i32,compact:bool)->(i32,i32){
    let sz=Size{width:width as f32};
    let a=Grid{sb:162., gap:13., cell:if compact{84.}else{132.}};
    let gg=true;
    let m = if gg { 17.0 } else { 16.0 };
    let wd = sz.width - a.sb - 2.0 * m;
    let cols = (((wd + a.gap) / (a.cell + a.gap)) as i32).max(1);
    let cw = (wd - (cols - 1) as f32 * a.gap) / cols as f32;
    (cols,cw.floor() as i32)
}
