//! Settings files for Windows Terminal and VS Code are "JSON with comments".
//! We drop comments and trailing commas, then read them as plain JSON.
use serde_json::Value;

pub fn strip(text: &str) -> String {
    let b: Vec<char> = text.trim_start_matches('\u{feff}').chars().collect();
    let mut out = String::with_capacity(text.len());
    let (mut i, mut in_str) = (0, false);
    while i < b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < b.len() {
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
            i += 1;
        } else if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if c == ',' {
            // drop a comma that only has whitespace/comments before } or ]
            let mut j = i + 1;
            loop {
                while j < b.len() && b[j].is_whitespace() {
                    j += 1;
                }
                if b.get(j) == Some(&'/') && b.get(j + 1) == Some(&'/') {
                    while j < b.len() && b[j] != '\n' { j += 1; }
                } else if b.get(j) == Some(&'/') && b.get(j + 1) == Some(&'*') {
                    j += 2;
                    while j + 1 < b.len() && !(b[j] == '*' && b[j + 1] == '/') { j += 1; }
                    j += 2;
                } else {
                    break;
                }
            }
            if !matches!(b.get(j), Some('}') | Some(']')) {
                out.push(c);
            }
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

pub fn parse(text: &str) -> Result<Value, String> {
    if text.trim().is_empty() {
        return Ok(Value::Object(Default::default()));
    }
    serde_json::from_str(&strip(text)).map_err(|e| format!("can't read settings: {e}"))
}

pub fn write(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).unwrap();
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comments_and_commas() {
        let t = "\u{feff}{\n // hi\n \"a\": \"x // not a comment\", /* b */ \"b\": [1,2,],\n}";
        let v = parse(t).unwrap();
        assert_eq!(v["a"], "x // not a comment");
        assert_eq!(v["b"][1], 2);
    }
    #[test]
    fn escaped_quotes() {
        let v = parse(r#"{"a": "say \"hi\" // ok"}"#).unwrap();
        assert_eq!(v["a"], "say \"hi\" // ok");
    }
    #[test]
    fn empty_file() {
        assert!(parse("  ").unwrap().as_object().unwrap().is_empty());
    }
}
