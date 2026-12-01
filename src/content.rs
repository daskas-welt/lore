//! Read-aloud/DM sections embedded in entry markdown.

use std::sync::LazyLock;

use regex::Regex;

/// Structured body keys pulled out of the markdown and shown as callouts.
pub const SECTION_KEYS: [&str; 5] = ["Read-Aloud", "Atmosphere", "Hazards", "Hooks", "Sounds"];

static SECTION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[*_]*\s*\b(read[ -]?aloud|atmosphere|hazards|hooks|sounds)[\s*_]*:").unwrap()
});

/// Split entry body into (markdown intro, [(section title, text), ...]).
///
/// Sections start at an inline `Key:` mention (case-insensitive) and run to
/// the next key or the end of the text. Text before the first key stays
/// markdown.
pub fn split_sections(body: &str) -> (String, Vec<(String, String)>) {
    let matches: Vec<_> = SECTION_RE.captures_iter(body).collect();
    if matches.is_empty() {
        return (body.trim().to_string(), Vec::new());
    }

    let first = matches[0].get(0).expect("capture 0 always exists");
    let intro = body[..first.start()].trim().to_string();
    let mut sections = Vec::with_capacity(matches.len());

    for (index, captures) in matches.iter().enumerate() {
        let whole = captures.get(0).expect("capture 0 always exists");
        let end = matches
            .get(index + 1)
            .and_then(|next| next.get(0))
            .map(|next| next.start())
            .unwrap_or(body.len());
        let key = captures.get(1).expect("section key capture");
        let title = canonical_title(key.as_str());
        sections.push((title, body[whole.end()..end].trim().to_string()));
    }

    (intro, sections)
}

/// Look up a section by its canonical title.
pub fn section<'a>(sections: &'a [(String, String)], key: &str) -> Option<&'a str> {
    sections
        .iter()
        .find(|(title, _)| title.eq_ignore_ascii_case(key))
        .map(|(_, text)| text.as_str())
}

/// Remove a leading `# Name` heading that duplicates the entry title.
pub fn strip_leading_heading(markdown: &str, name: &str) -> String {
    let mut lines = markdown.lines();
    let mut seen_content = false;

    let mut kept: Vec<&str> = Vec::new();
    for line in lines.by_ref() {
        if !seen_content && line.trim().is_empty() {
            continue;
        }
        if !seen_content {
            seen_content = true;
            if let Some(heading) = line.trim().strip_prefix("# ")
                && heading.trim().eq_ignore_ascii_case(name.trim())
            {
                continue;
            }
        }
        kept.push(line);
    }

    while kept.first().is_some_and(|line| line.trim().is_empty()) {
        kept.remove(0);
    }
    kept.join("\n").trim().to_string()
}

fn canonical_title(raw: &str) -> String {
    let normalized: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c == ' ' || c == '_' { '-' } else { c })
        .collect();

    match normalized.as_str() {
        "read-aloud" => "Read-Aloud".to_string(),
        "atmosphere" => "Atmosphere".to_string(),
        "hazards" => "Hazards".to_string(),
        "hooks" => "Hooks".to_string(),
        "sounds" => "Sounds".to_string(),
        _ => raw.trim().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_read_aloud_and_dm_sections() {
        let body = "Intro text.\n\n**Read-Aloud**: The door groans open.\n\n**Atmosphere**: Cold air.\n**Hazards**: Loose stones.\n**Hooks**: A lost crown.\n**Sounds**: Dripping water.\n";
        let (intro, sections) = split_sections(body);

        assert_eq!(intro, "Intro text.");
        assert_eq!(sections.len(), 5);
        assert_eq!(sections[0].0, "Read-Aloud");
        assert_eq!(sections[0].1, "The door groans open.");
        assert_eq!(section(&sections, "Atmosphere"), Some("Cold air."));
        assert_eq!(section(&sections, "Sounds"), Some("Dripping water."));
    }

    #[test]
    fn accepts_space_and_case_variants() {
        let body = "A hall. READ ALOUD: You enter. atmosphere: Dust.";
        let (_, sections) = split_sections(body);
        assert_eq!(sections[0].0, "Read-Aloud");
        assert_eq!(sections[0].1, "You enter.");
        assert_eq!(sections[1].0, "Atmosphere");
    }

    #[test]
    fn handles_unicode_before_first_key() {
        let body = "Café ruins. **Read-Aloud**: Dust motes drift.";
        let (intro, sections) = split_sections(body);
        assert_eq!(intro, "Café ruins.");
        assert_eq!(sections[0].1, "Dust motes drift.");
    }

    #[test]
    fn returns_whole_body_when_no_sections() {
        let (intro, sections) = split_sections("  Just prose.  ");
        assert_eq!(intro, "Just prose.");
        assert!(sections.is_empty());
    }

    #[test]
    fn strips_duplicate_leading_heading() {
        let body = "# The Whispering Forest\n\nAncient trees.";
        assert_eq!(
            strip_leading_heading(body, "The Whispering Forest"),
            "Ancient trees."
        );
    }

    #[test]
    fn keeps_unrelated_leading_heading() {
        let body = "# History\n\nAncient trees.";
        assert_eq!(strip_leading_heading(body, "Forest"), body);
    }
}
