use crate::store::{File, Result};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::path::Path;
pub type Hit = (String, f64, String, String);
pub type Reply = (String, Vec<Hit>);
pub fn empty(status: &str) -> Reply {
    (status.into(), vec![])
}
fn tokens(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}
pub fn literal<'a>(q: &[&str], s: &'a str) -> Option<(bool, &'a str)> {
    let (last, rest) = q.split_last()?;
    if last.len() < 2 {
        return None;
    }
    let words = tokens(s);
    if !rest
        .iter()
        .all(|term| words.iter().any(|w| w.eq_ignore_ascii_case(term)))
    {
        return None;
    }
    words
        .into_iter()
        .filter(|w| {
            w.get(..last.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(last))
        })
        .map(|w| (w.len() != last.len(), w))
        .min_by_key(|p| p.0)
}
fn floats(bytes: &[u8]) -> impl Iterator<Item = f32> + '_ {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
}
#[derive(Default)]
pub struct Scores {
    n: usize,
    sum: f64,
    sq: f64,
    best: f64,
}
impl Scores {
    pub fn add(&mut self, x: f64) {
        self.n += 1;
        self.sum += x;
        self.sq += x * x;
        self.best = self.best.max(x)
    }
    pub fn floor(&self) -> f64 {
        let n = self.n.max(1) as f64;
        let mean = self.sum / n;
        let sd = (self.sq / n - mean * mean).max(0.).sqrt();
        if self.best >= 0.285 || (self.n >= 50 && sd > 1e-7 && self.best >= mean + 4.5 * sd) {
            0.23f64.max(self.best - 0.05)
        } else {
            f64::INFINITY
        }
    }
}
struct Candidate {
    file: File,
    score: f64,
    word: Option<(bool, String)>,
}
pub fn query(
    db: &Path,
    input: &str,
    limit: u32,
    similar: bool,
    encode: impl FnOnce() -> std::result::Result<Vec<f32>, &'static str>,
    cancel: impl Fn() -> bool,
) -> Result<Reply> {
    let conn = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    let (status, vector) = if similar {
        let source = conn
            .query_row(
                "select stamp,modified,vector from photos where path=? and vector is not null",
                [input],
                |r| {
                    Ok((
                        File {
                            path: input.into(),
                            stamp: r.get(0)?,
                            time: r.get(1)?,
                        },
                        r.get::<_, Vec<u8>>(2)?,
                    ))
                },
            )
            .optional()?;
        let Some((f, v)) = source.filter(|(f, _)| f.current()) else {
            return Ok(empty("not-found"));
        };
        drop(f);
        ("ok", floats(&v).collect())
    } else {
        match encode() {
            Ok(v) => ("ok", v),
            Err(code) => (code, vec![]),
        }
    };
    let q = if similar { vec![] } else { tokens(input) };
    let mut scores = Scores::default();
    let mut list = vec![];
    let mut stmt =
        conn.prepare("select path,stamp,modified,vector,words from photos where bad=0")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        if cancel() {
            return Ok(empty("cancelled"));
        }
        let path: String = r.get(0)?;
        if similar && path == input {
            continue;
        }
        let file = File {
            path,
            stamp: r.get(1)?,
            time: r.get(2)?,
        };
        let word = if !q.is_empty() {
            r.get_ref(4)?
                .as_str()
                .ok()
                .and_then(|s| literal(&q, s))
                .map(|(p, w)| (p, w.into()))
        } else {
            None
        };
        let mut score = f64::NEG_INFINITY;
        if vector.len() == 512
            && let Ok(bytes) = r.get_ref(3)?.as_blob()
            && bytes.len() == 2048
        {
            score = floats(bytes).zip(&vector).map(|(a, b)| a * b).sum::<f32>() as f64;
            scores.add(score);
        }
        if word.is_some() || score.is_finite() {
            list.push(Candidate { file, score, word })
        }
    }
    drop(rows);
    drop(stmt);
    let floor = if similar { 0.60 } else { scores.floor() };

    list.sort_by(|a, b| {
        let key = |c: &Candidate| c.word.as_ref().map_or(2, |w| u8::from(w.0));
        key(a)
            .cmp(&key(b))
            .then_with(|| {
                if a.word.is_some() {
                    b.file.time.cmp(&a.file.time)
                } else {
                    b.score.total_cmp(&a.score)
                }
            })
            .then_with(|| a.file.path.cmp(&b.file.path))
    });
    // Only check paths that could be returned. A deleted top hit must not mask the fallback.
    let mut clear = Vec::new();
    let mut closest = Vec::new();
    for c in list {
        if cancel() {
            return Ok(empty("cancelled"));
        }
        let strong = c.word.is_some() || c.score >= floor;
        if !strong && !clear.is_empty() {
            break;
        }
        if !c.file.current() {
            continue;
        }
        if strong {
            clear.push(c);
            if clear.len() >= limit.min(50) as usize {
                break;
            }
        } else {
            closest.push(c);
            if closest.len() >= limit.min(6) as usize {
                break;
            }
        }
    }
    let weak = clear.is_empty();
    let hits = (if weak { closest } else { clear })
        .into_iter()
        .map(|c| match c.word {
            Some((_, w)) => (c.file.path, 1., "text".into(), w),
            None => (
                c.file.path,
                c.score.clamp(0., 1.),
                if weak {
                    "closest"
                } else if similar {
                    "similar"
                } else {
                    "description"
                }
                .into(),
                String::new(),
            ),
        })
        .collect();
    Ok((status.into(), hits))
}
