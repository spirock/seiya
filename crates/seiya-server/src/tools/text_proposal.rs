//! Input validation for previews; this module does not open or write files.
use std::path::Path;

pub(super) const MAX_TEXT_BYTES: usize = 32 * 1024;
const MAX_PATH_BYTES: usize = 512;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TextProposal<'a> {
    pub(crate) path: &'a Path,
    pub(crate) text: &'a str,
}

impl<'a> TextProposal<'a> {
    pub(crate) fn parse(path: &'a str, text: &'a str) -> Result<Self, &'static str> {
        let path = Self::relative_path(path)?;
        if !matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("md" | "txt")
        ) {
            return Err("unsupported_text_file");
        }
        Self::validate_text(text)?;
        Ok(Self { path, text })
    }

    pub(crate) fn parse_shell(path: &'a str, text: &'a str) -> Result<Self, &'static str> {
        let path = Self::relative_path(path)?;
        if !matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some(
                "md" | "txt"
                    | "sql"
                    | "js"
                    | "jsx"
                    | "ts"
                    | "tsx"
                    | "rs"
                    | "py"
                    | "html"
                    | "css"
                    | "json"
                    | "toml"
                    | "yaml"
                    | "yml"
            )
        ) {
            return Err("unsupported_text_file");
        }
        Self::validate_text(text)?;
        Ok(Self { path, text })
    }

    pub(super) fn relative_path(path: &'a str) -> Result<&'a Path, &'static str> {
        if path.is_empty()
            || path.len() > MAX_PATH_BYTES
            || path.contains(['\\', ':'])
            || path.chars().any(char::is_control)
            || path
                .split('/')
                .any(|part| part.is_empty() || part.starts_with('.') || part.len() > 255)
        {
            return Err("invalid_project_relative_path");
        }
        Ok(Path::new(path))
    }

    pub(super) fn validate_text(text: &str) -> Result<(), &'static str> {
        if text.len() > MAX_TEXT_BYTES
            || text
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err("invalid_text_contents");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_takes_project_relative_text_files_only() {
        let preview = TextProposal::parse("docs/notas.md", "Línea uno.\n").unwrap();
        assert_eq!(preview.path, Path::new("docs/notas.md"));
        assert_eq!(preview.text, "Línea uno.\n");
        for path in [
            "",
            "/notes.md",
            "../notes.md",
            "docs/../notes.md",
            "docs/./notes.md",
            "docs//notes.md",
            "C:/notes.md",
            "docs\\notes.md",
            ".git/config.md",
            "notes.sh",
            "notes.md\n",
        ] {
            assert!(TextProposal::parse(path, "").is_err(), "{path:?}");
        }
        assert!(TextProposal::parse("notes.txt", "a\0b").is_err());
        assert!(TextProposal::parse("notes.txt", &"á".repeat(MAX_TEXT_BYTES)).is_err());
    }
}
