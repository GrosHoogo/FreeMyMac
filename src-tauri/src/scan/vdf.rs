//! Lecteur minimal du format texte KeyValues de Valve (.vdf, .acf).

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Str(String),
    Map(BTreeMap<String, Vdf>),
}

impl Vdf {
    /// Accès insensible à la casse (Steam n'est pas constant : `LastPlayed` / `lastplayed`).
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(m) => m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }
    pub fn path(&self, keys: &[&str]) -> Option<&Vdf> {
        keys.iter().try_fold(self, |v, k| v.get(k))
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Map(_) => None,
        }
    }
    pub fn entries(&self) -> impl Iterator<Item = (&String, &Vdf)> {
        match self {
            Vdf::Map(m) => Some(m.iter()),
            Vdf::Str(_) => None,
        }
        .into_iter()
        .flatten()
    }
}

fn tokens(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            if let Some(n) = chars.next() {
                                s.push(match n {
                                    'n' => '\n',
                                    't' => '\t',
                                    o => o,
                                });
                            }
                        }
                        '"' => break,
                        o => s.push(o),
                    }
                }
                out.push(format!("s{s}"));
            }
            '{' => out.push("{".into()),
            '}' => out.push("}".into()),
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn parse_map(toks: &[String], i: &mut usize) -> BTreeMap<String, Vdf> {
    let mut m = BTreeMap::new();
    while *i < toks.len() {
        let t = &toks[*i];
        if t == "}" {
            *i += 1;
            break;
        }
        let Some(key) = t.strip_prefix('s') else {
            *i += 1;
            continue;
        };
        *i += 1;
        match toks.get(*i).map(String::as_str) {
            Some("{") => {
                *i += 1;
                m.insert(key.to_string(), Vdf::Map(parse_map(toks, i)));
            }
            Some(v) if v.starts_with('s') => {
                m.insert(key.to_string(), Vdf::Str(v[1..].to_string()));
                *i += 1;
            }
            _ => break,
        }
    }
    m
}

pub fn parse(src: &str) -> Vdf {
    let toks = tokens(src);
    let mut i = 0;
    Vdf::Map(parse_map(&toks, &mut i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_values() {
        let v = parse(
            r#"
            // commentaire
            "AppState"
            {
                "appid"     "977950"
                "name"      "A Dance of Fire and Ice"
                "SizeOnDisk" "612345678"
                "UserConfig" { "language" "french" }
            }"#,
        );
        assert_eq!(v.path(&["AppState", "name"]).and_then(Vdf::str), Some("A Dance of Fire and Ice"));
        assert_eq!(v.path(&["appstate", "sizeondisk"]).and_then(Vdf::str), Some("612345678"));
        assert_eq!(v.path(&["AppState", "UserConfig", "language"]).and_then(Vdf::str), Some("french"));
    }

    #[test]
    fn handles_escapes_and_garbage() {
        let v = parse(r#""a" { "p" "C:\\Games\\x" } }}} "#);
        assert_eq!(v.path(&["a", "p"]).and_then(Vdf::str), Some("C:\\Games\\x"));
    }
}
