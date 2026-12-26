use super::*;
use std::{fs, path::PathBuf};

struct Scratch(PathBuf);
impl Scratch {
    fn create(name:&str) -> Self {
        let dir = std::env::temp_dir().join(format!("violet-pixel-{name}-{}-{:?}",std::process::id(),std::thread::current().id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn tap(a:&mut App,x:i32,y:i32,dir:&Path) -> bool {
    a.down(x,y);
    a.up(x,y,dir)
}

#[test]
fn no_mark_until_lift_and_only_the_final_cell_is_painted() {
    let dir = Scratch::create("precise");
    let mut a = App::new(&dir.0);
    let w = a.window();
    a.down(w.x,w.y);
    a.drag(w.x+3*w.pitch,w.y+4*w.pitch);
    assert!(a.grid().is_empty());
    assert!(fs::read_dir(&dir.0).unwrap().next().is_none());
    assert_eq!(a.preview.as_ref().unwrap().2.get(3,4),PALETTE[1]);
    let last = w.x+w.side-1;
    assert!(a.up(last,w.y+3*w.pitch,&dir.0));
    assert_eq!(a.grid().get(15,3),PALETTE[1]);
    assert_eq!(a.grid().get(3,4),0);
    assert_eq!(a.grid().get(0,0),0);
    assert!(tap(&mut a,60,110,&dir.0));
    assert!(a.grid().is_empty());
    assert!(!a.grid().can_undo());
}

#[test]
fn cancelling_off_canvas_or_losing_focus_discards_preview() {
    let dir = Scratch::create("cancel");
    let mut a = App::new(&dir.0);
    a.down(300,500);
    assert!(a.drag(14,500));
    assert!(!a.up(610,1110,&dir.0));
    assert_eq!(a.tool,Tool::Pencil);
    a.down(400,600);
    a.cancel();
    assert!(!a.up(400,600,&dir.0));
    assert!(a.grid().is_empty());
    assert!(a.preview.is_none());
    a.down(60,110);
    assert!(!a.up(400,600,&dir.0));
}

#[test]
fn zoomed_hit_regions_and_pan_reach_every_edge_without_painting() {
    let dir = Scratch::create("bounds");
    let mut a = App::new(&dir.0);
    for i in 0..3 {
        a.perform(Action::Size(i),&dir.0);
        for zoom in [1,2,4] {
            if zoom>1 { tap(&mut a,630,1000,&dir.0); }
            assert_eq!(a.zoom,zoom);
            let w = a.window();
            for y in 0..a.visible() {
                for x in 0..a.visible() {
                    for delta in [0,w.pitch-1] {
                        assert_eq!(w.cell(w.x+x*w.pitch+delta,w.y+y*w.pitch+delta),Some(((w.col+x) as usize,(w.row+y) as usize)));
                    }
                }
            }
            assert_eq!(w.cell(w.x-1,w.y),None);
            assert_eq!(w.cell(w.x+w.side,w.y),None);
            assert_eq!(w.cell(w.x,w.y-1),None);
            assert_eq!(w.cell(w.x,w.y+w.side),None);
            if zoom>1 {
                tap(&mut a,610,1100,&dir.0);
                assert_eq!(a.tool,Tool::Pan);
                for (start,end,edge) in [(650,0,a.size()-a.visible()),(40,710,0)] {
                    for _ in 0..6 {
                        a.down(start,start+260);
                        a.up(end,end+260,&dir.0);
                    }
                    assert_eq!((a.col,a.row),(edge,edge));
                }
                assert!(a.grid().is_empty());
            }
        }
    }
}

#[test]
fn separate_sizes_reopen_and_bad_data_stays_intact() {
    let dir = Scratch::create("persist");
    let mut a = App::new(&dir.0);
    for i in 0..3 {
        tap(&mut a,60+i*128,200,&dir.0);
        assert_eq!(a.grid().size,SIZES[i as usize]);
        tap(&mut a,59+i*86,1220,&dir.0);
        let w = a.window();
        tap(&mut a,w.x,w.y,&dir.0);
    }
    let mut b = App::new(&dir.0);
    for i in 0..3 {
        assert_eq!(b.docs[i].get(0,0),PALETTE[i]);
    }
    b.perform(Action::Size(0),&dir.0);
    let path = dir.0.join("icon9.pxs");
    fs::write(&path,b"damaged").unwrap();
    let mut c = App::new(&dir.0);
    tap(&mut c,60,200,&dir.0);
    assert!(c.unreadable[0]);
    tap(&mut c,450,570,&dir.0);
    assert_eq!(fs::read(path).unwrap(),b"damaged");
}

#[test]
fn targeted_fill_mirrors_and_eraser_match_the_preview() {
    let dir = Scratch::create("tools");
    let mut a = App::new(&dir.0);
    for (x,y) in [(100,1330),(340,1330),(440,1120)] { tap(&mut a,x,y,&dir.0); }
    assert_eq!(a.tool,Tool::Fill);
    for x in [440,280] {
        tap(&mut a,x,1110,&dir.0);
        a.down(24,274);
        let wanted = a.preview.as_ref().unwrap().2.encode();
        assert!(a.up(24,274,&dir.0));
        assert_eq!(wanted,a.grid().encode());
    }
    assert_eq!(a.grid().get(15,15),0);
    assert_eq!(a.grid().get(1,1),PALETTE[1]);
    assert!(tap(&mut a,635,1340,&dir.0));
    assert!(a.grid().mono);
    tap(&mut a,59+86*4,1220,&dir.0);
    assert!(!a.grid().mono);
    assert_eq!(a.grid().get(1,1),PALETTE[1]);
}

#[test]
fn export_writes_unique_files_and_clear_is_undoable() {
    let dir = Scratch::create("out");
    let mut a = App::new(&dir.0);
    tap(&mut a,360,580,&dir.0);
    let g = a.grid().clone();
    for (i,(ext,bytes)) in [("png",g.png()),("rs",g.rust().into_bytes()),("ppm",g.ppm(0xffffffff))].into_iter().enumerate() {
        for n in 1..=2 {
            tap(&mut a,560,100,&dir.0);
            assert!(a.export);
            tap(&mut a,350,814+152*i as i32,&dir.0);
            assert!(!a.export);
            assert_eq!(fs::read(dir.0.join(format!("icon16-{n:03}.{ext}"))).unwrap(),bytes);
        }
    }
    tap(&mut a,560,110,&dir.0);
    tap(&mut a,300,1320,&dir.0);
    assert!(a.grid().is_empty());
    tap(&mut a,60,110,&dir.0);
    assert_eq!(a.grid().encode(),g.encode());
}

#[test]
fn rendered_icon_and_loupe_use_real_screen_geometry() {
    let dir = Scratch::create("render");
    let mut a = App::new(&dir.0);
    let f = Typography::load();
    let mut c = violet::Canvas::new(720,1600);
    let planet = [
        "................", "....4...........", "..........4.....", "......0000......",
        ".....022110...00", "....022211100044", "...0221111044400", "...0111044400010",
        "..0044400011110.", "00440011111110..", "440.011111110...", "00...0111110....",
        "......00000.....", "..4.........4...", ".............4..", "................",
    ];
    for (y,line) in planet.iter().enumerate() {
        for (x,b) in line.bytes().enumerate() {
            if b!=b'.' { a.docs[1].paint(x,y,PALETTE[(b-b'0') as usize]); }
        }
    }
    a.ink=4;
    for name in ["pixel","precision","pixelzoom","pixelexport"] {
        match name {
            "precision" => a.down(526,728),
            "pixelzoom" => { a.cancel(); a.perform(Action::Zoom(1),&dir.0); }
            "pixelexport" => { a.perform(Action::Export,&dir.0); }
            _=>{}
        }
        view::draw(&a,&mut c,&f);
        if name=="pixel" {
            for x in [498,642] {
                assert_eq!(c.px[204*720+x+16],PALETTE[4]);
                assert_ne!(c.px[204*720+x+15],PALETTE[4]);
            }
        }
        if name=="precision" {
            // The held point (526, 728) is in column 11, row 10 (zero-based).
            assert_eq!(c.px[532*720+507],PALETTE[4]);
            assert_eq!(c.px[715*720+507],PALETTE[4]);
            assert_ne!(a.grid().get(11,10),PALETTE[4]);
        }
        if let Some(dir) = std::env::var_os("PIXEL_FRAMES") {
            let mut image = vec![0u8;54];
            image[..2].copy_from_slice(b"BM");
            for (off, v) in [(2,54+720*1600*3u32),(10,54),(14,40),(18,720),(22,1600)] {
                image[off..off+4].copy_from_slice(&v.to_le_bytes());
            }
            image[26]=1; image[28]=24;
            for row in c.px.chunks(720).rev() {
                for px in row { image.extend_from_slice(&px.to_le_bytes()[..3]); }
            }
            fs::write(Path::new(&dir).join(format!("{name}.bmp")),image).unwrap();
        }
    }
}

#[test]
fn help_area_is_separate_from_export_and_first_pixel_updates_the_hint() {
    let dir = Scratch::create("guide");
    let mut a = App::new(&dir.0);
    let mut c = violet::Canvas::new(720,1600);
    let f = Typography::load();
    assert_eq!(view::hit(&a,668,100), None);
    assert_eq!(view::hit(&a,560,100), Some(Action::Export));
    view::draw(&a,&mut c,&f);
    let subtitle = c.px[118*720..150*720].to_vec();
    let hint = c.px[1420*720..1490*720].to_vec();
    assert!(tap(&mut a,360,500,&dir.0));
    view::draw(&a,&mut c,&f);
    assert!(subtitle == c.px[118*720..150*720]);
    assert!(hint != c.px[1420*720..1490*720]);
}
