use crate::Grid;
use std::{fs, io::{self, Write}, path::Path};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format { Mask, Png, Ppm }

pub fn load(dir: &Path, size: usize) -> io::Result<Grid> {
    match fs::read(dir.join(format!("icon{size}.pxs"))) {
        Ok(bytes) => Grid::decode(&bytes).filter(|g| g.size == size)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData,"Unreadable icon")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Grid::new(size)),
        Err(e) => Err(e),
    }
}

pub fn save(dir: &Path, grid: &Grid) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("icon{}.tmp",grid.size));
    fs::write(&tmp,grid.encode())?;
    fs::rename(tmp,dir.join(format!("icon{}.pxs",grid.size)))
}

pub fn export(dir: &Path, grid: &Grid, format: Format) -> io::Result<String> {
    let (ext, content) = match format {
        Format::Mask => ("rs",grid.rust().into_bytes()),
        Format::Png => ("png",grid.png()),
        Format::Ppm => ("ppm",grid.ppm(0xffffffff)),
    };
    fs::create_dir_all(dir)?;
    for n in 1..=999 {
        let name = format!("icon{}-{n:03}.{ext}",grid.size);
        let path = dir.join(&name);
        match fs::File::create_new(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(&content) {
                    drop(f);
                    let _ = fs::remove_file(path);
                    return Err(e);
                }
                return Ok(name);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists,"All filenames in use"))
}
