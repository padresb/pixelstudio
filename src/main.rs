mod grid;
mod storage;
mod view;
mod help;

pub const SUBTITLE: &str = "Draw and export pixel art";
pub const GUIDE: &[(&str, &str)] = &[
    ("Make a tiny icon",
     "Choose a grid size and a color. Hold a square to preview your pixel. Slide to aim, then lift to place it. Release outside the grid to cancel."),
    ("Try a heart",
     "Turn on Mirror X and draw half a heart. The other side appears as you go. Mirror Y reflects marks from top to bottom."),
    ("Fill a shape",
     "Close the outline, choose Fill and tap inside. Paint spreads through matching squares that share an edge. Undo reverses the whole fill."),
    ("Zoom in",
     "Tap + for larger squares. Choose Pan and drag to move around, then select Pencil to keep drawing."),
    ("Check actual size",
     "The two small previews show your icon on light and dark backgrounds. Tap Mono for a single ink."),
    ("Keep a copy",
     "Each grid saves separately. Export a transparent PNG, a PPM on white or Rust bitmasks for your app."),
];

use grid::Grid;
use std::{io, path::Path, sync::mpsc::RecvTimeoutError, time::{Duration, Instant}};
use violet::{device::*, faceplate::Typography, Screen};

const DIR: &str = "/data/pixelstudio";
const SIZES: [usize; 3] = [9, 16, 32];
const PALETTE: [u32; 8] = [
    0xff171727, 0xff6257e8, 0xff177dec, 0xff009789,
    0xffffbd40, 0xffff684b, 0xffd53575, 0xffffffff,
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool { Pencil, Erase, Fill, Pan }
impl Tool {
    fn apply(self, grid: &mut Grid, u: usize, v: usize, ink: u32) -> bool {
        match self {
            Tool::Fill => grid.fill(u,v,ink),
            Tool::Erase => grid.paint(u,v,0),
            Tool::Pencil => grid.paint(u,v,ink),
            Tool::Pan => false,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Size(usize), Undo, Export, Close, Clear, Ink(usize), Choose(Tool),
    Mono, MirrorX, MirrorY, Zoom(i32), Write(storage::Format),
}
#[derive(Clone, Copy, Debug)]
enum Press {
    Button(Action),
    Target,
    Pan { x: i32, y: i32, col: i32, row: i32 },
}

// Integer geometry throughout. At a given zoom level, one drag step and one
// drawn grid square are the same number of device pixels, including at the edge.
#[derive(Clone, Copy)]
struct Window { x: i32, y: i32, side: i32, pitch: i32, col: i32, row: i32 }
impl Window {
    fn cell(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        if x < self.x || y < self.y || x >= self.x+self.side || y >= self.y+self.side {
            return None;
        }
        Some(((self.col + (x-self.x)/self.pitch) as usize,
              (self.row + (y-self.y)/self.pitch) as usize))
    }
}

struct App {
    docs: [Grid; 3],
    unreadable: [bool; 3],
    index: usize,
    tool: Tool,
    ink: usize,
    zoom: i32,
    col: i32,
    row: i32,
    pressed: Option<Press>,
    // The preview grid includes the exact pending fill and mirrors.
    preview: Option<(usize, usize, Grid)>,
    export: bool,
    message: Option<(String, Instant)>,
}

impl App {
    fn new(dir: &Path) -> Self {
        let mut unreadable = [false; 3];
        let docs = std::array::from_fn(|i| {
            storage::load(dir, SIZES[i]).unwrap_or_else(|_| {
                unreadable[i] = true;
                Grid::new(SIZES[i])
            })
        });
        Self { docs, unreadable, index: 1, tool: Tool::Pencil, ink: 1, zoom: 1,
            col: 0, row: 0, pressed: None, preview: None, export: false, message: None }
    }
    fn grid(&self) -> &Grid { &self.docs[self.index] }
    fn size(&self) -> i32 { self.grid().size as i32 }
    fn visible(&self) -> i32 { (self.size() + self.zoom - 1) / self.zoom }
    fn window(&self) -> Window {
        let cells = self.visible();
        let pitch = 672 / cells;
        let side = pitch*cells;
        Window { x: (720-side)/2, y: 610-side/2, side, pitch, col: self.col, row: self.row }
    }
    fn notice(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), Instant::now()+Duration::from_secs(3)));
    }
    fn cancel(&mut self) {
        self.pressed = None;
        self.preview = None;
    }
    fn down(&mut self, x: i32, y: i32) {
        self.cancel();
        self.message = None;
        if !self.export && self.window().cell(x,y).is_some() {
            self.pressed = Some(if self.tool == Tool::Pan {
                Press::Pan { x,y,col:self.col,row:self.row }
            } else { Press::Target });
            self.drag(x,y);
        } else {
            self.pressed = view::hit(self,x,y).map(Press::Button);
        }
    }
    fn drag(&mut self, x: i32, y: i32) -> bool {
        let w = self.window();
        match self.pressed {
            Some(Press::Pan {x:ox, y:oy, col, row}) => {
                let limit = self.size()-self.visible();
                let shift = |delta: i32| (delta as f32 / w.pitch as f32).round() as i32;
                let next = ((col+shift(ox-x)).clamp(0,limit),(row+shift(oy-y)).clamp(0,limit));
                let changed = (self.col,self.row) != next;
                (self.col,self.row) = next;
                changed
            }
            Some(Press::Target) => {
                let Some((u,v)) = w.cell(x,y) else { return self.preview.take().is_some() };
                if self.preview.as_ref().is_some_and(|p| (p.0,p.1) == (u,v)) { return false; }
                let mut next = self.grid().draft();
                self.tool.apply(&mut next,u,v,PALETTE[self.ink]);
                self.preview = Some((u,v,next));
                true
            }
            _ => false,
        }
    }
    fn up(&mut self, x: i32, y: i32, dir: &Path) -> bool {
        self.drag(x,y);
        let target = self.preview.take();
        let edited = match self.pressed.take() {
            Some(Press::Target) => {
                let Some((u,v,_)) = target else { return false };
                self.tool.apply(&mut self.docs[self.index],u,v,PALETTE[self.ink])
            }
            Some(Press::Button(a)) if view::hit(self,x,y) == Some(a) => self.perform(a,dir),
            _ => false,
        };
        if edited && !self.unreadable[self.index] && storage::save(dir,self.grid()).is_err() {
            self.notice("Couldn’t save. Keep the app open.");
        }
        edited
    }
    fn perform(&mut self, action: Action, dir: &Path) -> bool {
        use Action::*;
        let i = self.index;
        match action {
            Size(index) => {
                if i != index {
                    self.index = index;
                    self.col = 0; self.row = 0; self.zoom = 1;
                    self.tool = Tool::Pencil;
                }
            }
            Undo => return self.docs[i].undo(),
            Clear => { self.export = false; return self.docs[i].clear(); }
            Export => self.export = true,
            Close => self.export = false,
            Write(format) => {
                match storage::export(dir,self.grid(),format) {
                    Ok(name) => { self.export = false; self.notice(format!("Saved {name}")); }
                    Err(_) => self.notice("Export failed. Check free space."),
                }
            }
            Ink(color) => {
                self.ink = color;
                if self.tool != Tool::Fill { self.tool = Tool::Pencil; }
                if self.docs[i].mono { self.docs[i].mono = false; return true; }
            }
            Choose(tool) => self.tool = tool,
            Mono => { self.docs[i].mono ^= true; return true; }
            MirrorX => { self.docs[i].mirror_x ^= true; return true; }
            MirrorY => { self.docs[i].mirror_y ^= true; return true; }
            Zoom(delta) => {
                let old = self.visible();
                self.zoom = if delta > 0 { (self.zoom*2).min(4) } else { (self.zoom/2).max(1) };
                let change = (old-self.visible())/2;
                let limit = self.size()-self.visible();
                self.col = (self.col+change).clamp(0,limit);
                self.row = (self.row+change).clamp(0,limit);
                if self.zoom == 1 && self.tool == Tool::Pan { self.tool = Tool::Pencil; }
            }
        }
        false
    }
}

fn main() -> io::Result<()> {
    let mut screen = Screen::open()?;
    let mut canvas = screen.canvas();
    let events = violet::events()?;
    let fonts = Typography::load();
    let dir = Path::new(DIR);
    let mut app = App::new(dir);
    let mut guide = help::Guide::default();
    let mut dirty = true;
    loop {
        dirty |= guide.tick();
        if dirty {
            if !guide.open() {
                view::draw(&app,&mut canvas,&fonts);
            }
            guide.draw(&mut canvas, &fonts);
            screen.show_all(&canvas);
            dirty = false;
        }
        let wait = app.message.as_ref().map_or(Duration::from_secs(3600), |(_,t)| t.saturating_duration_since(Instant::now()));
        match events.recv_timeout(guide.wait(wait)) {
            Ok(e) if e.kind == LIFECYCLE => {
                app.cancel();
                guide.cancel_touch();
                if e.value == QUIT { return Ok(()); }
                dirty |= e.focus_gained();
            }
            Ok(e) if guide.handle(&e, !app.export && app.pressed.is_none()) => dirty = true,
            Ok(e) if e.kind == TOUCH_DOWN => { app.down(e.x,e.y);dirty=true; }
            Ok(e) if e.kind == TOUCH_MOVE => { dirty |= app.drag(e.x,e.y); }
            Ok(e) if e.kind == TOUCH_UP => {
                if app.up(e.x,e.y,dir) { violet::haptic("tick"); }
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {
                if app.message.as_ref().is_some_and(|(_, until)| *until <= Instant::now()) {
                    app.message = None;
                    dirty = true;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
