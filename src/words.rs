//! Everything the app says, in one file: `words.txt`, `name: text` a line, built in, its names those of `start`'s,
//! so the app and the terminal say the same.

/// The words file: one entry a line, `name: text`, `{key}` where a value goes.
const WORDS: &str = include_str!("../words.txt");

/// The text of `name`; the name itself if the file has none, which a test rules out.
pub fn word(name: &'static str) -> &'static str {
    WORDS.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": ")).unwrap_or(name)
}

/// The text of `name` with each `{key}` in it replaced by its value.
pub fn said(name: &'static str, values: &[(&str, &str)]) -> String {
    values.iter().fold(word(name).to_owned(), |text, (key, value)| text.replace(&format!("{{{key}}}"), value))
}

#[cfg(test)]
mod tests {
    use super::WORDS;

    /// The sources whose names the tests read.
    const SOURCES: [&str; 17] = [
        include_str!("main.rs"),
        include_str!("aside.rs"),
        include_str!("cancel.rs"),
        include_str!("help.rs"),
        include_str!("items.rs"),
        include_str!("look.rs"),
        include_str!("people.rs"),
        include_str!("relay.rs"),
        include_str!("rules.rs"),
        include_str!("running.rs"),
        include_str!("settings.rs"),
        include_str!("site.rs"),
        include_str!("node.rs"),
        include_str!("style.rs"),
        include_str!("tray.rs"),
        include_str!("wallet.rs"),
        include_str!("words.rs"),
    ];

    /// Every quoted text in the sources shaped like a name: lower-case parts joined by dots, starting with a letter,
    /// not a file name. A quote as a character or escaped in a text opens no text.
    fn used() -> Vec<String> {
        let sources = SOURCES.map(|source| source.replace("'\"'", "").replace("\\\"", ""));
        let quoted = sources.iter().flat_map(|source| source.split('"').skip(1).step_by(2));
        let named = |text: &&str| {
            text.starts_with(|c: char| c.is_ascii_lowercase())
                && text.contains('.')
                && !["rs", "txt", "log", "exe"].contains(&text.rsplit('.').next().unwrap_or_default())
                && text.split('.').all(|part| {
                    !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                })
        };
        quoted.filter(named).map(str::to_owned).collect()
    }

    /// The names in the words file.
    fn names() -> Vec<&'static str> {
        WORDS.lines().map(|line| line.split_once(": ").map_or(line, |(name, _)| name)).collect()
    }

    #[test]
    fn every_name_used_is_in_the_words_file() {
        let missing: Vec<_> = used().into_iter().filter(|name| !names().contains(&name.as_str())).collect();
        assert!(missing.is_empty(), "not in words.txt: {missing:?}");
    }

    #[test]
    fn every_entry_in_the_words_file_is_used() {
        let unused: Vec<_> = names().into_iter().filter(|name| !used().iter().any(|used| used == name)).collect();
        assert!(unused.is_empty(), "in words.txt and not used: {unused:?}");
    }
}
