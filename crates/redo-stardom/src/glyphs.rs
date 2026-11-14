//! The pixel font covers about 92% of Big5, so text can silently show as
//! boxes. This test checks every string in the game data, the UI code and
//! the core (mini-game questions, log lines) against the embedded font.

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    const FONT: &[u8] = include_bytes!("../../../assets/fonts/fusion-pixel-12px-zh_hant.otf");

    fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files(&path, ext, out);
            } else if path.extension().is_some_and(|e| e == ext) {
                out.push(path);
            }
        }
    }

    /// Characters inside "…" string literals. Handles `\"` escapes and the
    /// `'"'` char literal; escape sequences themselves are ASCII.
    fn quoted_chars(text: &str) -> Vec<char> {
        let mut out = vec![];
        let mut in_str = false;
        let mut chars = text.chars().peekable();
        let mut prev = ' ';
        while let Some(c) = chars.next() {
            if in_str {
                match c {
                    '\\' => {
                        chars.next();
                    }
                    '"' => in_str = false,
                    _ => out.push(c),
                }
            } else if c == '"' && !(prev == '\'' && chars.peek() == Some(&'\'')) {
                in_str = true;
            }
            prev = c;
        }
        out
    }

    #[test]
    fn all_game_text_is_in_the_pixel_font() {
        let face = ttf_parser::Face::parse(FONT, 0).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut paths = vec![root.join("assets/scenes/characters.ron")];
        files(&root.join("data"), "ron", &mut paths);
        files(&root.join("crates/redo-stardom/src"), "rs", &mut paths);
        // core text shown in game (mini-game questions, log lines)
        files(&root.join("crates/stardom-core/src"), "rs", &mut paths);
        assert!(paths.len() > 20);

        let mut missing: BTreeMap<char, Vec<String>> = BTreeMap::new();
        for path in &paths {
            let text = std::fs::read_to_string(path).unwrap();
            for ch in quoted_chars(&text) {
                if !ch.is_ascii() && face.glyph_index(ch).is_none() {
                    let name = path.strip_prefix(&root).unwrap().display().to_string();
                    let files = missing.entry(ch).or_default();
                    if !files.contains(&name) {
                        files.push(name);
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "characters the pixel font cannot draw: {missing:?}"
        );
    }

    #[test]
    fn quoted_chars_reads_only_inside_quotes() {
        let got: String = quoted_chars(r#"a "林" b '"' "夢\"華" c"#)
            .into_iter()
            .collect();
        assert_eq!(got, "林夢華");
    }
}
