//! Only the worker writes. Readers open separate, short read transactions.
use rusqlite::{Connection, OpenFlags, params};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;
pub type State = (u32, u32, u32, bool);
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub stamp: String,
    pub time: i64,
}
impl File {
    pub fn inspect(path: &Path) -> Option<Self> {
        let m = path.symlink_metadata().ok()?;
        if !m.is_file() || path.canonicalize().ok()? != path {
            return None;
        }
        let time = m
            .mtime()
            .saturating_mul(1_000_000_000)
            .saturating_add(m.mtime_nsec());
        Some(Self {
            path: path.to_str()?.into(),
            stamp: format!(
                "{}:{}:{}:{}:{}:{}",
                m.dev(),
                m.ino(),
                time,
                m.len(),
                m.ctime(),
                m.ctime_nsec()
            ),
            time,
        })
    }
    pub fn current(&self) -> bool {
        Self::inspect(Path::new(&self.path)).as_ref() == Some(self)
    }
    pub fn decode(&self) -> Option<image::DynamicImage> {
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&self.path)
            .ok()?;
        if !self.current() {
            return None;
        }
        let mut decoder = image::ImageReader::new(std::io::BufReader::new(file))
            .with_guessed_format()
            .ok()?
            .into_decoder()
            .ok()?;
        use image::ImageDecoder;
        let orientation = decoder.orientation().ok()?;
        let mut image = image::DynamicImage::from_decoder(decoder).ok()?;
        image.apply_orientation(orientation);
        Some(image)
    }
}
pub fn scan(root: &Path) -> BTreeMap<String, File> {
    let mut dirs = vec![root.to_path_buf()];
    let mut files = BTreeMap::new();
    while let Some(dir) = dirs.pop() {
        if dir.canonicalize().ok() != Some(dir.clone()) {
            continue;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() && !e.file_name().as_encoded_bytes().starts_with(b".") {
                dirs.push(p);
                continue;
            }
            if !t.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(
                ext.as_str(),
                "jpg"
                    | "jpeg"
                    | "png"
                    | "webp"
                    | "bmp"
                    | "gif"
                    | "avif"
                    | "heic"
                    | "heif"
                    | "tiff"
                    | "tif"
                    | "jxl"
                    | "dng"
                    | "svg"
            ) && let Some(f) = File::inspect(&p)
            {
                files.insert(f.path.clone(), f);
            }
        }
    }
    files
}
pub struct Db(pub Connection);
impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let dir = path.parent().ok_or("state dir")?;
        fs::create_dir_all(dir)?;
        if dir.symlink_metadata()?.file_type().is_symlink() {
            return Err("state symlink".into());
        }
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        let f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o600)
            .open(path)?;
        if f.metadata()?.nlink() != 1 {
            return Err("index links".into());
        }
        f.set_permissions(fs::Permissions::from_mode(0o600))?;
        let c = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        c.execute_batch("pragma secure_delete=on;pragma temp_store=memory;pragma journal_mode=delete;pragma cache_size=-512;
 create table if not exists photos(path text primary key,stamp text not null,modified integer not null,vector blob,words text,bad integer default 0);")?;
        Ok(Self(c))
    }
    pub fn reconcile(&mut self, root: &Path) -> Result<bool> {
        let mut files = scan(root);
        let before = self.0.total_changes();
        let tx = self.0.transaction()?;
        let old = tx
            .prepare("select path,stamp from photos")?
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (p, s) in old {
            if files.get(&p).is_some_and(|f| f.stamp == s) {
                files.remove(&p);
            } else {
                tx.execute("delete from photos where path=?", [p])?;
            }
        }
        for f in files.values() {
            tx.execute(
                "insert into photos(path,stamp,modified) values(?,?,?)",
                params![f.path, f.stamp, f.time],
            )?;
        }
        tx.commit()?;
        Ok(before != self.0.total_changes())
    }
    pub fn state(&self, power: bool) -> Result<State> {
        Ok(self.0.query_row("select count(vector),count(*),count(*) filter(where words is null and bad=0) from photos",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,power)))?)
    }
    pub fn next(&self, ocr: bool) -> Result<Option<File>> {
        use rusqlite::OptionalExtension;
        let sql = if ocr {
            "select path,stamp,modified from photos where bad=0 and words is null order by modified desc limit 1"
        } else {
            "select path,stamp,modified from photos where bad=0 and vector is null order by modified desc limit 1"
        };
        Ok(self
            .0
            .query_row(sql, [], |r| {
                Ok(File {
                    path: r.get(0)?,
                    stamp: r.get(1)?,
                    time: r.get(2)?,
                })
            })
            .optional()?)
    }
    pub fn save(&self, file: &File, data: Data) -> Result<bool> {
        if !file.current() {
            return Ok(false);
        }
        let (column, value) = match data {
            Data::Bad => ("bad", rusqlite::types::Value::Integer(1)),
            Data::Words(s) => ("words", s.into()),
            Data::Vector(v) => (
                "vector",
                v.into_iter()
                    .flat_map(f32::to_le_bytes)
                    .collect::<Vec<_>>()
                    .into(),
            ),
        };
        Ok(self.0.execute(
            &format!("update photos set {column}=? where path=? and stamp=?"),
            params![value, file.path, file.stamp],
        )? == 1)
    }
}
pub enum Data {
    Vector(Vec<f32>),
    Words(String),
    Bad,
}
