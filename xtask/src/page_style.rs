//! The black and white rule of the simulator page, checked on its sheet, its markup, and its script.

/// The colors that the page may name, black and white in their hexadecimal forms.
const COLORS: [&str; 4] = ["#000", "#000000", "#fff", "#ffffff"];

/// The words that a declaration of a color-bearing property may hold beside lengths and the two colors.
const WORDS: [&str; 19] = [
    "black",
    "white",
    "currentcolor",
    "none",
    "solid",
    "dashed",
    "dotted",
    "double",
    "hidden",
    "inherit",
    "initial",
    "unset",
    "revert",
    "auto",
    "thin",
    "medium",
    "thick",
    "underline",
    "from-font",
];

/// The properties whose value names a shadow, a filter, or blending, with the value that turns each off.
const EFFECTS: [(&str, &str); 6] = [
    ("box-shadow", "none"),
    ("text-shadow", "none"),
    ("filter", "none"),
    ("backdrop-filter", "none"),
    ("mix-blend-mode", "normal"),
    ("background-blend-mode", "normal"),
];

/// The declarations of a style sheet that use a color other than black and white, a gradient, a shadow, partial opacity, a filter, or blending.
#[must_use]
pub fn refused_sheet(sheet: &str) -> Vec<String> {
    uncommented(sheet)
        .split(['{', '}', ';'])
        .filter_map(|piece| {
            let (property, value) = piece.split_once(':')?;
            let (property, value) = (property.trim(), value.trim());
            refused(&property.to_ascii_lowercase(), &value.to_ascii_lowercase())
                .then(|| format!("{property}: {value}"))
        })
        .collect()
}

/// The sheet without its comments.
fn uncommented(sheet: &str) -> String {
    let mut kept = String::new();
    let mut rest = sheet;
    while let Some((before, after)) = rest.split_once("/*") {
        kept.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, later)| later);
    }
    kept.push_str(rest);
    kept
}

/// Whether one declaration breaks the rule, from its property and value in lower case.
fn refused(property: &str, value: &str) -> bool {
    let value = value.trim_end_matches("!important").trim();
    if let Some((_, off)) = EFFECTS.iter().find(|(name, _)| *name == property) {
        return value != *off;
    }
    if property == "opacity" {
        return value != "1";
    }
    if value.contains("gradient(") {
        return true;
    }
    colored(property) && value.split([' ', ',']).any(foreign)
}

/// Whether a property paints a color.
fn colored(property: &str) -> bool {
    ["color", "fill", "stroke"].contains(&property)
        || [
            "background",
            "border",
            "outline",
            "caret-color",
            "accent-color",
            "text-decoration",
            "column-rule",
            "text-emphasis",
        ]
        .iter()
        .any(|prefix| property.starts_with(prefix))
}

/// Whether one token of a color-bearing value names anything but a length, black, white, or a plain keyword.
fn foreign(token: &str) -> bool {
    let token = token.trim();
    if token.is_empty() || token.starts_with(|first: char| first.is_ascii_digit() || first == '.') {
        return false;
    }
    if token.contains('(') {
        return true;
    }
    if token.starts_with('#') {
        return !COLORS.contains(&token);
    }
    !WORDS.contains(&token)
}

/// The attributes of the markup that style an element inline or paint an icon with a color other than the text color.
#[must_use]
pub fn refused_markup(markup: &str) -> Vec<String> {
    let mut refused = Vec::new();
    for name in ["style", "fill", "stroke"] {
        let opening = format!("{name}=\"");
        let mut rest = markup;
        while let Some(start) = rest.find(&opening) {
            let preceded = rest
                .get(..start)
                .and_then(|before| before.chars().next_back())
                .is_some_and(char::is_whitespace);
            let after = rest.get(start + opening.len()..).unwrap_or("");
            let value = after.split_once('"').map_or(after, |(value, _)| value);
            let painted = ["none", "currentcolor"].contains(&value.to_ascii_lowercase().as_str());
            if preceded && (name == "style" || !painted) {
                refused.push(format!("{name}=\"{value}\""));
            }
            rest = after;
        }
    }
    if markup.contains("<style") {
        refused.push("<style>".to_owned());
    }
    refused
}

/// The statements of the script that set a style, which belongs to the sheet.
#[must_use]
pub fn refused_script(script: &str) -> Vec<String> {
    script
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.contains(".style") || line.contains("cssText") || line.contains("'style'")
        })
        .map(str::to_owned)
        .collect()
}
