//! Dear ImGui domain model: `imgui.ini` persistence format.
//!
//! imgui.ini is written on shutdown and read on startup. Sections:
//! `[Window][Title]` with `Pos=`, `Size=`, `Collapsed=`, plus
//! `[Table][0]` column settings and `[Debug]`/`[FontAtlas]` aux
//! sections. Values are `key=value` lines; unknown keys are kept.
#![forbid(unsafe_code)]
use std::collections::BTreeMap;

/// A 2D point/size value.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec2 {
    /// X coordinate or width.
    pub x: f32,
    /// Y coordinate or height.
    pub y: f32,
}

/// One `[Section][Name]` block.
#[derive(Debug, Clone, Default)]
pub struct IniSection {
    /// Section header as written, e.g. `Window][My Title`.
    pub header: String,
    /// Key → raw value (values kept verbatim; parsed on demand).
    pub values: BTreeMap<String, String>,
}

impl IniSection {
    /// Get a parsed f32 pair (`x,y`).
    pub fn vec2(&self, key: &str) -> Option<Vec2> {
        let v = self.values.get(key)?;
        parse_vec2(v)
    }

    /// Get a bool-ish value (`0`/`1`).
    pub fn flag(&self, key: &str) -> Option<bool> {
        self.values.get(key).map(|v| v.trim() == "1")
    }
}

/// Whole parsed ini.
#[derive(Debug, Clone, Default)]
pub struct Ini {
    /// Sections in file order.
    pub sections: Vec<IniSection>,
}

fn parse_vec2(s: &str) -> Option<Vec2> {
    let s = s.trim();
    let (x, y) = s.split_once(',')?;
    Some(Vec2 {
        x: x.trim().parse().ok()?,
        y: y.trim().parse().ok()?,
    })
}

/// Parse imgui.ini text. Tolerant: unknown lines skipped, sections
/// without `][` treated as plain `[Name]`.
pub fn parse(text: &str) -> Ini {
    let mut ini = Ini::default();
    let mut cur: Option<IniSection> = None;
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            // imgui headers look like [Window][Title] — take everything
            // up to the final ']' so the inner keeps the "][" separator.
            if let Some(end) = line.rfind(']') {
                let inner = &line[1..end];
                if let Some(s) = cur.take() {
                    ini.sections.push(s);
                }
                cur = Some(IniSection {
                    header: inner.to_string(),
                    ..Default::default()
                });
                continue;
            }
        }
        if let Some(s) = cur.as_mut() {
            if let Some(eq) = line.find('=') {
                let k = line[..eq].trim().to_string();
                let v = line[eq + 1..].trim().to_string();
                s.values.insert(k, v);
            }
        }
    }
    if let Some(s) = cur.take() {
        ini.sections.push(s);
    }
    ini
}

/// Find a section by header substring (imgui window names match on
/// the part after the last `][`).
pub fn find_section<'a>(ini: &'a Ini, name: &str) -> Option<&'a IniSection> {
    ini.sections.iter().find(|s| {
        s.header == name || s.header.rsplit("][").next() == Some(name) || s.header.ends_with(name)
    })
}

/// All window sections (`[Window][...]`).
pub fn windows(ini: &Ini) -> Vec<&IniSection> {
    ini.sections
        .iter()
        .filter(|s| s.header.starts_with("Window"))
        .collect()
}

/// Serialize back to ini text.
pub fn write(ini: &Ini) -> String {
    let mut out = String::new();
    for s in &ini.sections {
        out.push('[');
        out.push_str(&s.header);
        out.push_str("]\n");
        for (k, v) in &s.values {
            out.push_str(k);
            out.push('=');
            out.push_str(v);
            out.push('\n');
        }
        out.push('\n');
    }
    out
}

/// Window state extracted from a `[Window][name]` section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowState {
    /// Window title.
    pub title: String,
    /// Position.
    pub pos: Option<Vec2>,
    /// Size.
    pub size: Option<Vec2>,
    /// Collapsed flag.
    pub collapsed: bool,
}

/// Extract window states for all `[Window]` sections.
pub fn window_states(ini: &Ini) -> Vec<WindowState> {
    windows(ini)
        .iter()
        .map(|s| WindowState {
            title: s.header.rsplit("][").next().unwrap_or("").to_string(),
            pos: s.vec2("Pos"),
            size: s.vec2("Size"),
            collapsed: s.flag("Collapsed").unwrap_or(false),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "\
[Window][Debug##Default]
Pos=60,60
Size=400,400
Collapsed=0

[Window][My Title]
Pos=100,200
Size=800,600
Collapsed=1

[Table][0]
RefScale=16
Column 0 Weight=1.0000
";

    #[test]
    fn parses_sections() {
        let ini = parse(INI);
        assert_eq!(ini.sections.len(), 3);
        let w = find_section(&ini, "My Title").unwrap();
        assert_eq!(w.vec2("Pos"), Some(Vec2 { x: 100.0, y: 200.0 }));
        assert_eq!(w.flag("Collapsed"), Some(true));
    }

    #[test]
    fn extracts_window_states() {
        let ini = parse(INI);
        let ws = window_states(&ini);
        assert_eq!(ws.len(), 2);
        assert_eq!(ws[1].title, "My Title");
        assert!(ws[1].collapsed);
        assert_eq!(ws[0].size, Some(Vec2 { x: 400.0, y: 400.0 }));
    }

    #[test]
    fn roundtrip() {
        let ini = parse(INI);
        let out = write(&ini);
        let ini2 = parse(&out);
        assert_eq!(ini2.sections.len(), 3);
        assert_eq!(
            find_section(&ini2, "My Title").unwrap().vec2("Size"),
            Some(Vec2 { x: 800.0, y: 600.0 })
        );
    }

    #[test]
    fn vec2_parse() {
        assert_eq!(parse_vec2("1.5,-2"), Some(Vec2 { x: 1.5, y: -2.0 }));
        assert_eq!(parse_vec2("bad"), None);
    }
}
