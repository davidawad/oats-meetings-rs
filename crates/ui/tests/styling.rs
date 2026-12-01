//! Every colour, corner radius, border width, shadow and font the window draws comes from the
//! theme (dot-4uzgol.126): production code in `crates/ui/src` outside `theme.rs` may not write
//! one itself. `theme::Skin` (`corners`, `outline`, `bezel`, `stroke`, `shade`), `theme::radius`,
//! `theme::hairline`, `theme::mono` and the `Theme` tokens are the way to ask for them.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for ent in std::fs::read_dir(dir).unwrap() {
        let p = ent.unwrap().path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// What a styling literal looks like, and why it is one.
const RULES: &[(&str, &str)] = &[
    ("rgb(0x", "a literal colour (use a Theme token)"),
    ("rgba(0x", "a literal colour (use a Theme token)"),
    ("hsla(", "a literal colour (use a Theme token)"),
    ("hsl(", "a literal colour (use a Theme token)"),
    (".rounded(", "a corner radius (use Skin::corners)"),
    (".rounded_", "a corner radius (use Skin::corners)"),
    (".shadow(", "a shadow (use Skin::shade)"),
    (
        ".font_family(\"",
        "a font name (use theme::sans / theme::mono)",
    ),
];

/// The styling literals on one line of code (comments stripped).
fn hits(line: &str) -> Vec<&'static str> {
    let code = line.split("//").next().unwrap_or("");
    let mut out: Vec<&'static str> = RULES
        .iter()
        .filter(|(pat, _)| code.contains(pat))
        .map(|(_, why)| *why)
        .collect();
    // A border width: `.border(`, `.border_1()`, `.border_b_1()`, `.border_l(` ... but not the
    // colour, which takes a token.
    for (i, _) in code.match_indices(".border") {
        let rest = &code[i + ".border".len()..];
        if !rest.starts_with("_color") && (rest.starts_with('(') || rest.starts_with('_')) {
            out.push("a border width (use Skin::outline / Skin::stroke)");
        }
    }
    // A hex colour in a string: "#RRGGBB" / "#RRGGBBAA".
    for (i, _) in code.match_indices("\"#") {
        let hex: String = code[i + 2..]
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        if hex.len() == 6 || hex.len() == 8 {
            out.push("a hex colour (use a Theme token)");
        }
    }
    out
}

#[test]
fn views_take_colours_radii_borders_and_fonts_from_the_theme() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![];
    rust_files(&src, &mut files);
    assert!(files.len() > 15, "scanned {} files", files.len());
    assert!(files.iter().any(|f| f.ends_with("views/settings.rs")));
    let mut found = vec![];
    for f in files.iter().filter(|f| !f.ends_with("src/theme.rs")) {
        let text = std::fs::read_to_string(f).unwrap();
        let prod = text.split("#[cfg(test)]").next().unwrap();
        for (i, line) in prod.lines().enumerate() {
            for why in hits(line) {
                found.push(format!("{}:{}: {why}: {}", f.display(), i + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "styling literals outside crates/ui/src/theme.rs:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_scanner_sees_what_it_should() {
    for bad in [
        ".bg(rgb(0xFFFFFF))",
        ".bg(rgba(0x00000080))",
        "color: gpui::hsla(0., 0., 0., 0.35),",
        ".rounded(px(7.))",
        ".rounded_full()",
        ".rounded_r(px(3.))",
        ".border_1()",
        ".border_b_1()",
        ".border(px(1.5))",
        ".border_l(px(4.))",
        ".shadow(vec![])",
        ".font_family(\"Inter\")",
        "let c = \"#0E1A2B\";",
        "let c = \"#5C9DF512\";",
    ] {
        assert!(!hits(bad).is_empty(), "{bad}");
    }
    for good in [
        ".bg(rgb(t.surface))",
        ".border_color(rgb(t.line))",
        ".corners(Radius::Card).outline(t.line)",
        ".font_family(theme::mono())",
        "// .rounded(px(7.)) in a comment",
        "format!(\"#{n}\")",
    ] {
        assert!(hits(good).is_empty(), "{good}: {:?}", hits(good));
    }
}
