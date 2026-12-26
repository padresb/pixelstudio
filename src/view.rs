use crate::{App, Grid, Tool, Action, Press, PALETTE, SIZES, storage::Format};
use violet::{Canvas, Rect, faceplate::{self as fp, studio as st, Typography}};
use Action::*;

const INK: u32 = 0xff191922;
const SUB: u32 = 0xff585966;
const PAPER: u32 = 0xfff0f0f4;
const TAB: u32 = 0xff5646d1;
const TOOLS: [(Tool,&str);4] = [(Tool::Pencil,"Pencil"), (Tool::Erase,"Erase"), (Tool::Fill,"Fill"), (Tool::Pan,"Pan")];
const FILES: [(Format,&str,&str);3] = [
    (Format::Png,"PNG","Color with transparency"),
    (Format::Mask,"Rust","One u32 mask per row"),
    (Format::Ppm,"PPM","Color on white"),
];
const TOGGLES: [(Action,&str);3] = [(MirrorX,"Mirror X"),(MirrorY,"Mirror Y"),(Mono,"Mono")];

pub fn hit(a:&App,x:i32,y:i32) -> Option<Action> {
    if !(16..704).contains(&x) || !(64..1500).contains(&y) { return None; }
    let (x,y) = (x/2,y/2);
    if a.export {
        return match y {
            32..=84 if x<90 => Some(Close),
            382..=609 => Some(Write(FILES[((y-382)/76) as usize].0)),
            634..=691 if !a.grid().is_empty() => Some(Clear),
            _ => None,
        };
    }
    match y {
        32..=80 if x<82 && a.grid().can_undo() => Some(Undo),
        32..=80 if (251..310).contains(&x) => Some(Export),
        85..=126 if x<200 => Some(Size(((x-8)/64) as usize)),
        480..=523 if x<60 && a.zoom>1 => Some(Zoom(-1)),
        480..=523 if x>=300 && a.zoom<4 => Some(Zoom(1)),
        530..=582 => {
            let tool = TOOLS[((x-8)/86) as usize].0;
            (tool!=Tool::Pan || a.zoom>1).then_some(Choose(tool))
        }
        588..=638 => Some(Ink(((x-8)/43) as usize)),
        645..=696 => Some(TOGGLES[((x-8)/115) as usize].0),
        _ => None,
    }
}

fn label(c:&mut Canvas,f:&Typography,text:&str,x:f32,y:f32,col:u32) {
    f.label_mid(c,fp::t().caption,text,x-64.,x+64.,y,col);
}

fn button(c:&mut Canvas,f:&Typography,a:&App,key:Action,rect:[f32;4],text:&str,selected:bool,enabled:bool) {
    let [x,y,w,h] = rect;
    let pressed = matches!(a.pressed,Some(Press::Button(k)) if k==key);
    let fill = match (selected,pressed) {
        (true,true)=>TAB, (true,false)=>INK, (false,true)=>st::CHOSEN, _=>PAPER,
    };
    c.round_rect(st::rect(x,y,w,h),h.min(30.),fill);
    let color = if !enabled { 0xff96969f } else if selected { st::GROUND } else { INK };
    st::words_centred(c,f,text,x+w/2.,y+(h-21.)/2.,color);
}

fn actual_size(c:&mut Canvas,f:&Typography,g:&Grid) {
    let ivory = fp::themes::THEMES.iter().find(|t|t.name=="ivory").unwrap();
    for (i,t) in [ivory.light,ivory.dark].iter().enumerate() {
        let x = 210+72*i as i32;
        c.round_rect(st::rect(x as f32,85.,70.,41.),41.,t.chassis);
        label(c,f,"1:1",x as f32+21.,97.,t.ink_1);
        g.preview(x*2+78,191,40,|u,v,ink| {
            c.px[v as usize*c.w+u as usize] = if g.mono { t.ink_1 } else { ink };
        });
    }
}

fn tile(c:&mut Canvas,g:&Grid,col:i32,row:i32,x:i32,y:i32,pitch:i32) {
    let value = g.get(col as usize,row as usize);
    let color = if col<0 || row<0 || col>=g.size as i32 || row>=g.size as i32 { 0xffced0d9 }
        else if value!=0 { value }
        else if (col+row)%2==0 { 0xfff6f6f9 } else { 0xffececf2 };
    c.fill(Rect::new(x,y,x+pitch-1,y+pitch-1),color);
}

fn frame(c:&mut Canvas,x:i32,y:i32,w:i32,n:i32,col:u32) {
    for (dx,dy,width,height) in [(0,0,w,n),(0,w-n,w,n),(0,0,n,w),(w-n,0,n,w)] {
        c.fill(Rect::new(x+dx,y+dy,x+dx+width,y+dy+height),col);
    }
}

fn board(c:&mut Canvas,a:&App,g:&Grid) {
    let w = a.window();
    c.fill(Rect::new(w.x-1,w.y-1,w.x+w.side,w.y+w.side),0xffc0c1cc);
    for v in 0..a.visible() {
        for u in 0..a.visible() {
            tile(c,g,w.col+u,w.row+v,w.x+u*w.pitch,w.y+v*w.pitch,w.pitch);
        }
    }
    if let Some((u,v,_)) = &a.preview {
        let (col,row) = (*u as i32,*v as i32);
        let x = w.x+(col-w.col)*w.pitch;
        let y = w.y+(row-w.row)*w.pitch;
        frame(c,x,y,w.pitch,4,0xffffffff);
        frame(c,x,y,w.pitch,2,INK);
        // Show the prospective edit above the finger, even along the top edge.
        let left = (x+w.pitch/2-90).clamp(26,514);
        let top = (y-252).max(70);
        c.round_rect(Rect::new(left-16,top-16,left+196,top+196),25.,0xffffffff);
        c.round_rect(Rect::new(left-13,top-13,left+193,top+193),22.,INK);
        c.fill(Rect::new(left,top,left+180,top+180),0xffbcbcc6);
        for j in 0..3 {
            for i in 0..3 {
                tile(c,g,col+i-1,row+j-1,left+60*i,top+60*j,60);
            }
        }
        frame(c,left+56,top+56,68,5,INK);
        frame(c,left+59,top+59,62,3,0xffffffff);
    }
}

fn edit(c:&mut Canvas,f:&Typography,a:&App) {
    let g = a.preview.as_ref().map_or_else(|| a.grid(),|p| &p.2);
    crate::help::header_ink(c,f,"Pixel Studio",crate::SUBTITLE,INK,SUB);
    st::words_centred(c,f,"Undo",34.,35.,if a.grid().can_undo(){ INK } else { 0xff93939b });
    st::words_centred(c,f,"Export",280.,35.,INK);
    for (i,n) in SIZES.iter().enumerate() {
        button(c,f,a,Size(i),[8.+64.*i as f32,85.,61.,41.],&format!("{n}×{n}"),i==a.index,true);
    }
    actual_size(c,f,g);
    board(c,a,g);
    button(c,f,a,Zoom(-1),[8.,481.,52.,42.],"−",false,a.zoom>1);
    button(c,f,a,Zoom(1),[300.,481.,52.,42.],"+",false,a.zoom<4);
    let caption = if let Some((x,y,_)) = &a.preview {
        format!("Column {}    Row {}",x+1,y+1)
    } else if a.zoom>1 {
        let factor = a.size() as f32/a.visible() as f32;
        let zoom = if factor.fract()==0. { format!("{factor:.0}") } else { format!("{factor:.1}") };
        format!("{zoom}×    Columns {}–{}    Rows {}–{}",a.col+1,a.col+a.visible(),a.row+1,a.row+a.visible())
    } else if g.mono { "Fit    Monochrome".to_owned() }
    else { format!("Fit    #{:06X}",PALETTE[a.ink]&0xffffff) };
    label(c,f,&caption,180.,494.,SUB);
    for (i,(tool,name)) in TOOLS.into_iter().enumerate() {
        button(c,f,a,Choose(tool),[8.+86.*i as f32,530.,83.,52.],name,a.tool==tool,tool!=Tool::Pan||a.zoom>1);
    }
    for (i,ink) in PALETTE.into_iter().enumerate() {
        let x = 59.+86.*i as f32;
        if i==a.ink && !g.mono {
            c.circle(x,1227.,40.,INK);
            c.circle(x,1227.,36.,st::GROUND);
        }
        if ink==0xffffffff { c.circle(x,1227.,32.,0xffbfc0c8); }
        c.circle(x,1227.,31.,ink);
    }
    for (i,(key,name)) in TOGGLES.into_iter().enumerate() {
        let active = [g.mirror_x,g.mirror_y,g.mono][i];
        button(c,f,a,key,[8.+115.*i as f32,645.,112.,51.],name,active,true);
    }
}

fn export(c:&mut Canvas,f:&Typography,a:&App) {
    st::name(c,f,"Export icon",st::NAME_TOP);
    st::words_centred(c,f,"Back",42.,49.,INK);
    let n = a.size();
    let pitch = 432/n;
    let offset = (720-pitch*n)/2;
    c.fill(Rect::new(offset,200,offset+pitch*n,200+pitch*n),0xffdcdce3);
    for y in 0..n {
        for x in 0..n { tile(c,a.grid(),x,y,offset+x*pitch,200+y*pitch,pitch); }
    }
    label(c,f,&format!("{n} × {n} pixels"),180.,331.,SUB);
    for (i,(_,name,detail)) in FILES.into_iter().enumerate() {
        let y = 382.+76.*i as f32;
        c.round_rect(st::rect(8.,y,344.,70.),36.,PAPER);
        st::words(c,f,name,26.,y+24.,99.,INK);
        f.label(c,fp::t().caption,detail,107.,y+27.,SUB);
    }
    button(c,f,a,Clear,[8.,634.,344.,57.],"Clear canvas",false,!a.grid().is_empty());
}

pub fn draw(a:&App,c:&mut Canvas,f:&Typography) {
    st::page(c);
    if a.export { export(c,f,a); } else { edit(c,f,a); }
    let hint = if let Some((msg,_)) = &a.message { msg.as_str() }
        else if a.unreadable[a.index] { "Unreadable save. Export to keep changes." }
        else if a.export { "New files in /data/pixelstudio/" }
        else if a.tool==Tool::Pan { "Drag to move. Choose Pencil to draw." }
        else if a.preview.is_some() { "Lift to apply. Slide off the grid to cancel." }
        else if a.grid().is_empty() && a.tool==Tool::Pencil && !a.grid().mono {
            "Pick a color and tap a square to draw."
        }
        else if a.grid().mono { "Choose a color to return to color mode." }
        else { "Hold to preview a pixel. Lift to place it." };
    label(c,f,&f.fit(fp::t().caption,hint,334.),180.,719.,SUB);
    fp::home_indicator(c);
}
