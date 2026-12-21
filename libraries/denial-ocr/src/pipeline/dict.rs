//! The recogniser's classes, read from PaddleOCR's `rec.yml`.
//!
//! Only the `PostProcess.character_dict` list is read, by a small reader of
//! that one block: items are plain scalars or single-quoted (`''` is a
//! quote), which is all PaddleOCR writes. Double-quoted items with the
//! common escapes are read too.

use std::path::Path;

/// CTC classes: blank, the dictionary, then a space (PaddleOCR's order).
pub fn classes_from_yml(text: &str) -> Result<Vec<String>, String> {
    let mut lines = text.lines();
    lines
        .find(|l| l.trim_end() == "character_dict:" || l.trim() == "character_dict:")
        .ok_or("rec.yml has no character_dict")?;
    let mut out = vec!["<blank>".to_string()];
    for l in lines {
        let t = l.trim_start();
        let Some(item) = t.strip_prefix("- ").or_else(|| (t == "-").then_some("")) else {
            break;
        };
        out.push(scalar(item)?);
    }
    if out.len() == 1 {
        return Err("character_dict is empty".into());
    }
    out.push(" ".into());
    Ok(out)
}

pub fn load(path: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    classes_from_yml(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn scalar(s: &str) -> Result<String, String> {
    if let Some(inner) = s.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        return Ok(inner.replace("''", "'"));
    }
    if let Some(inner) = s.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        let mut out = String::new();
        let mut it = inner.chars();
        while let Some(c) = it.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let hex: String = it.by_ref().take(4).collect();
                    let v = u32::from_str_radix(&hex, 16)
                        .map_err(|_| format!("bad escape \\u{hex}"))?;
                    out.push(char::from_u32(v).ok_or("bad code point")?);
                }
                Some(o) => out.push(o),
                None => return Err("dangling escape".into()),
            }
        }
        return Ok(out);
    }
    Ok(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_and_quoted_items() {
        let yml = "PostProcess:\n  name: CTCLabelDecode\n  character_dict:\n  - '!'\n  - '\"'\n  - ''''\n  - $\n  - \\\n  - 中\n  - \"\\u00e9\"\nPreProcess:\n  x: 1\n";
        let c = classes_from_yml(yml).unwrap();
        assert_eq!(c, ["<blank>", "!", "\"", "'", "$", "\\", "中", "é", " "]);
    }

    #[test]
    fn real_dictionary_when_given() {
        // DENIAL_OCR_REC_YML=/path/to/rec.yml cargo test: PP-OCRv6 small has
        // 18,708 entries (blank + 18,708 + space = the model's 18,710 classes).
        let Some(p) = std::env::var_os("DENIAL_OCR_REC_YML") else {
            return;
        };
        let c = load(Path::new(&p)).unwrap();
        assert_eq!(c.len(), 18_710);
    }
}
