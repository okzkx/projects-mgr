//! 零外部 C 依赖词法语法高亮器：覆盖 24+ 常见编程语言，配色专为米黄色纸底调校。

use std::ops::Range;

use gpui::{HighlightStyle, rgb};

use crate::ui::theme::{ThemePalette, color_alpha};

/// 支持语法高亮的语言种类（25 种 + 纯文本）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxLang {
    Rust,
    TypeScript,
    JavaScript,
    Python,
    Go,
    C,
    Cpp,
    CSharp,
    Java,
    Kotlin,
    Swift,
    Json,
    Yaml,
    Toml,
    Sql,
    Shell,
    PowerShell,
    Batch,
    Html,
    Xml,
    Css,
    Markdown,
    Dockerfile,
    Makefile,
    Ini,
    Plain,
}

impl SyntaxLang {
    /// 根据文件名与扩展名识别语言
    pub fn detect(file_name: &str, ext: Option<&str>) -> Self {
        let lower_name = file_name.to_ascii_lowercase();
        if lower_name == "dockerfile" || lower_name.starts_with("dockerfile.") {
            return Self::Dockerfile;
        }
        if lower_name == "makefile" || lower_name == "gnumakefile" {
            return Self::Makefile;
        }
        match ext.map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("rs") => Self::Rust,
            Some("ts" | "tsx" | "mts" | "cts") => Self::TypeScript,
            Some("js" | "jsx" | "mjs" | "cjs") => Self::JavaScript,
            Some("py" | "pyi" | "pyw") => Self::Python,
            Some("go") => Self::Go,
            Some("c" | "h") => Self::C,
            Some("cpp" | "cc" | "cxx" | "hpp" | "hxx" | "hh") => Self::Cpp,
            Some("cs") => Self::CSharp,
            Some("java") => Self::Java,
            Some("kt" | "kts") => Self::Kotlin,
            Some("swift") => Self::Swift,
            Some("json" | "jsonc") => Self::Json,
            Some("yaml" | "yml") => Self::Yaml,
            Some("toml") => Self::Toml,
            Some("sql") => Self::Sql,
            Some("sh" | "bash" | "zsh") => Self::Shell,
            Some("ps1" | "psm1" | "psd1") => Self::PowerShell,
            Some("bat" | "cmd") => Self::Batch,
            Some("html" | "htm") => Self::Html,
            Some("xml" | "svg" | "csproj" | "plist") => Self::Xml,
            Some("css" | "scss" | "sass" | "less") => Self::Css,
            Some("md" | "markdown" | "mdx") => Self::Markdown,
            Some("ini" | "cfg" | "conf" | "env" | "properties") => Self::Ini,
            _ => Self::Plain,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::TypeScript => "TypeScript",
            Self::JavaScript => "JavaScript",
            Self::Python => "Python",
            Self::Go => "Go",
            Self::C => "C",
            Self::Cpp => "C++",
            Self::CSharp => "C#",
            Self::Java => "Java",
            Self::Kotlin => "Kotlin",
            Self::Swift => "Swift",
            Self::Json => "JSON",
            Self::Yaml => "YAML",
            Self::Toml => "TOML",
            Self::Sql => "SQL",
            Self::Shell => "Shell",
            Self::PowerShell => "PowerShell",
            Self::Batch => "Batch",
            Self::Html => "HTML",
            Self::Xml => "XML",
            Self::Css => "CSS",
            Self::Markdown => "Markdown",
            Self::Dockerfile => "Dockerfile",
            Self::Makefile => "Makefile",
            Self::Ini => "INI",
            Self::Plain => "Plain Text",
        }
    }
}

/// 词法语义 Token 分类
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Keyword,
    TypeName,
    String,
    Number,
    Comment,
    Attribute,
    Key,
}

/// 对单行代码进行词法切分，严格保证返回的 UTF-8 字节区间有序且互不重叠
pub fn tokenize_line(line: &str, lang: SyntaxLang) -> Vec<(Range<usize>, TokenKind)> {
    if line.is_empty() || lang == SyntaxLang::Plain {
        return Vec::new();
    }

    match lang {
        SyntaxLang::Yaml | SyntaxLang::Toml | SyntaxLang::Ini => tokenize_config_line(line),
        SyntaxLang::Json => tokenize_json_line(line),
        SyntaxLang::Markdown => tokenize_markdown_line(line),
        SyntaxLang::Html | SyntaxLang::Xml => tokenize_markup_line(line),
        _ => tokenize_code_line(line, lang),
    }
}

/// 将词法 Token 映射为适配 `ThemePalette` 的 GPUI `HighlightStyle` 区间，并可叠加搜索命中底色
pub fn build_line_highlights(
    line: &str,
    lang: SyntaxLang,
    theme: ThemePalette,
    search_matches: &[Range<usize>],
) -> Vec<(Range<usize>, HighlightStyle)> {
    let tokens = tokenize_line(line, lang);
    let mut out: Vec<(Range<usize>, HighlightStyle)> = Vec::new();

    if search_matches.is_empty() {
        for (range, kind) in tokens {
            if range.start < range.end
                && line.is_char_boundary(range.start)
                && line.is_char_boundary(range.end)
            {
                out.push((range, style_for_token(kind, theme)));
            }
        }
        return out;
    }

    // 有页内搜索命中时：收集所有切分边界点，构建有序无重叠的分段并叠加暖黄命中背景
    let mut cuts: Vec<usize> = Vec::with_capacity(tokens.len() * 2 + search_matches.len() * 2);
    for (r, _) in &tokens {
        cuts.push(r.start);
        cuts.push(r.end);
    }
    for m in search_matches {
        if m.start < m.end && m.end <= line.len() {
            cuts.push(m.start);
            cuts.push(m.end);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();

    for win in cuts.windows(2) {
        let s = win[0];
        let e = win[1];
        if s >= e || e > line.len() || !line.is_char_boundary(s) || !line.is_char_boundary(e) {
            continue;
        }
        let tok_kind = tokens
            .iter()
            .find(|(r, _)| r.start <= s && e <= r.end)
            .map(|(_, k)| *k);
        let is_hit = search_matches.iter().any(|m| m.start <= s && e <= m.end);

        if tok_kind.is_none() && !is_hit {
            continue;
        }
        let mut style = tok_kind
            .map(|k| style_for_token(k, theme))
            .unwrap_or_default();
        if is_hit {
            style.background_color = Some(color_alpha(theme.accent_amber, 0x48));
        }
        out.push((s..e, style));
    }

    out
}

fn style_for_token(kind: TokenKind, t: ThemePalette) -> HighlightStyle {
    let color = match kind {
        TokenKind::Keyword => t.accent_primary,
        TokenKind::TypeName => t.accent_violet,
        TokenKind::String => t.accent_emerald,
        TokenKind::Number => t.accent_amber,
        TokenKind::Comment => t.text_muted,
        TokenKind::Attribute => t.accent_rose,
        TokenKind::Key => t.accent_primary,
    };
    HighlightStyle {
        color: Some(rgb(color).into()),
        font_weight: if matches!(kind, TokenKind::Keyword | TokenKind::Key) {
            Some(gpui::FontWeight::SEMIBOLD)
        } else {
            None
        },
        ..Default::default()
    }
}

fn tokenize_config_line(line: &str) -> Vec<(Range<usize>, TokenKind)> {
    let mut out = Vec::new();
    let trimmed_start = line.len() - line.trim_start().len();
    let trimmed = &line[trimmed_start..];
    if trimmed.starts_with('#') || trimmed.starts_with(';') {
        out.push((trimmed_start..line.len(), TokenKind::Comment));
        return out;
    }
    if trimmed.starts_with('[') && trimmed.trim_end().ends_with(']') {
        out.push((trimmed_start..line.len(), TokenKind::TypeName));
        return out;
    }
    if let Some(sep_offset) = trimmed.find([':', '=']) {
        let key_end = trimmed_start + sep_offset;
        if key_end > trimmed_start {
            out.push((trimmed_start..key_end, TokenKind::Key));
        }
        let val_start = key_end + 1;
        if val_start < line.len() {
            tokenize_value_slice(line, val_start, &mut out);
        }
    }
    out
}

fn tokenize_json_line(line: &str) -> Vec<(Range<usize>, TokenKind)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                let rest = line[i..].trim_start();
                let kind = if rest.starts_with(':') {
                    TokenKind::Key
                } else {
                    TokenKind::String
                };
                out.push((start..i, kind));
            }
            b'0'..=b'9' | b'-' if is_number_start(bytes, i) => {
                let start = i;
                i += 1;
                while i < bytes.len()
                    && matches!(bytes[i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
                {
                    i += 1;
                }
                out.push((start..i, TokenKind::Number));
            }
            b'a'..=b'z' => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                if matches!(&line[start..i], "true" | "false" | "null") {
                    out.push((start..i, TokenKind::Keyword));
                }
            }
            _ => {
                i += next_char_len(line, i);
            }
        }
    }
    out
}

fn tokenize_markdown_line(line: &str) -> Vec<(Range<usize>, TokenKind)> {
    let trimmed_start = line.len() - line.trim_start().len();
    let trimmed = &line[trimmed_start..];
    if trimmed.starts_with('#') {
        return vec![(trimmed_start..line.len(), TokenKind::Keyword)];
    }
    if trimmed.starts_with('>') {
        return vec![(trimmed_start..line.len(), TokenKind::Comment)];
    }
    if trimmed.starts_with("```") {
        return vec![(trimmed_start..line.len(), TokenKind::TypeName)];
    }
    let mut out = Vec::new();
    let mut i = 0;
    let bytes = line.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'`' {
                i += next_char_len(line, i);
            }
            if i < bytes.len() {
                i += 1;
            }
            out.push((start..i, TokenKind::String));
        } else {
            i += next_char_len(line, i);
        }
    }
    out
}

fn tokenize_markup_line(line: &str) -> Vec<(Range<usize>, TokenKind)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if line[i..].starts_with("<!--") {
            let end = line[i..].find("-->").map(|p| i + p + 3).unwrap_or(line.len());
            out.push((i..end, TokenKind::Comment));
            i = end;
        } else if bytes[i] == b'<' {
            let start = i;
            i += 1;
            if i < bytes.len() && matches!(bytes[i], b'/' | b'!' | b'?') {
                i += 1;
            }
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'-' | b'_' | b':'))
            {
                i += 1;
            }
            if i > start + 1 {
                out.push((start..i, TokenKind::Keyword));
            }
        } else if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != quote {
                i += next_char_len(line, i);
            }
            if i < bytes.len() {
                i += 1;
            }
            out.push((start..i, TokenKind::String));
        } else {
            i += next_char_len(line, i);
        }
    }
    out
}

fn tokenize_code_line(line: &str, lang: SyntaxLang) -> Vec<(Range<usize>, TokenKind)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;

    let hash_comment = matches!(
        lang,
        SyntaxLang::Python
            | SyntaxLang::Shell
            | SyntaxLang::PowerShell
            | SyntaxLang::Dockerfile
            | SyntaxLang::Makefile
    );
    let dash_comment = lang == SyntaxLang::Sql;

    while i < bytes.len() {
        let ch = bytes[i];

        // 行注释
        if ch == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' && !hash_comment {
            out.push((i..line.len(), TokenKind::Comment));
            break;
        }
        if ch == b'#' && hash_comment {
            out.push((i..line.len(), TokenKind::Comment));
            break;
        }
        if dash_comment && ch == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            out.push((i..line.len(), TokenKind::Comment));
            break;
        }
        // Rust 属性 `#[...]` 或 Python/TS 装饰器 `@...`
        if (lang == SyntaxLang::Rust && line[i..].starts_with("#["))
            || (ch == b'@' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_alphabetic())
        {
            let start = i;
            if ch == b'#' {
                let end = line[i..].find(']').map(|p| i + p + 1).unwrap_or(line.len());
                out.push((start..end, TokenKind::Attribute));
                i = end;
            } else {
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                out.push((start..i, TokenKind::Attribute));
            }
            continue;
        }

        // 字符串字面量
        if ch == b'"' || (ch == b'\'' && lang != SyntaxLang::Rust) || ch == b'`' {
            let quote = ch;
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1 + next_char_len(line, i + 1);
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += next_char_len(line, i);
            }
            out.push((start..i, TokenKind::String));
            continue;
        }

        // 数字字面量
        if ch.is_ascii_digit() && is_number_start(bytes, i) {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'.' | b'_'))
            {
                i += 1;
            }
            out.push((start..i, TokenKind::Number));
            continue;
        }

        // 标识符 / 关键字 / 类型名
        if ch.is_ascii_alphabetic() || ch == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &line[start..i];
            if is_keyword(ident, lang) {
                out.push((start..i, TokenKind::Keyword));
            } else if ident
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
                && ident.len() > 1
            {
                out.push((start..i, TokenKind::TypeName));
            }
            continue;
        }

        i += next_char_len(line, i);
    }

    out
}

fn tokenize_value_slice(line: &str, start_offset: usize, out: &mut Vec<(Range<usize>, TokenKind)>) {
    let bytes = line.as_bytes();
    let mut i = start_offset;
    while i < bytes.len() {
        let ch = bytes[i];
        if ch == b'#' {
            out.push((i..line.len(), TokenKind::Comment));
            break;
        }
        if ch == b'"' || ch == b'\'' {
            let q = ch;
            let s = i;
            i += 1;
            while i < bytes.len() && bytes[i] != q {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                i += next_char_len(line, i);
            }
            if i < bytes.len() {
                i += 1;
            }
            out.push((s..i, TokenKind::String));
            continue;
        }
        if ch.is_ascii_digit() && is_number_start(bytes, i) {
            let s = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            out.push((s..i, TokenKind::Number));
            continue;
        }
        if ch.is_ascii_alphabetic() {
            let s = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            if matches!(&line[s..i], "true" | "false" | "null" | "yes" | "no") {
                out.push((s..i, TokenKind::Keyword));
            }
            continue;
        }
        i += next_char_len(line, i);
    }
}

fn is_number_start(bytes: &[u8], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let prev = bytes[i - 1];
    !(prev.is_ascii_alphanumeric() || prev == b'_')
}

fn next_char_len(s: &str, byte_idx: usize) -> usize {
    s[byte_idx..]
        .chars()
        .next()
        .map(char::len_utf8)
        .unwrap_or(1)
}

fn is_keyword(ident: &str, lang: SyntaxLang) -> bool {
    match lang {
        SyntaxLang::Rust => matches!(
            ident,
            "fn" | "let" | "mut" | "pub" | "struct" | "enum" | "impl" | "trait" | "use" | "mod"
                | "match" | "if" | "else" | "for" | "while" | "loop" | "return" | "break"
                | "continue" | "const" | "static" | "type" | "where" | "async" | "await" | "move"
                | "ref" | "self" | "Self" | "super" | "crate" | "true" | "false" | "unsafe" | "as"
                | "in" | "dyn"
        ),
        SyntaxLang::TypeScript | SyntaxLang::JavaScript => matches!(
            ident,
            "function" | "const" | "let" | "var" | "return" | "if" | "else" | "for" | "while"
                | "switch" | "case" | "break" | "continue" | "import" | "export" | "from" | "as"
                | "default" | "class" | "interface" | "type" | "enum" | "extends" | "implements"
                | "async" | "await" | "try" | "catch" | "finally" | "throw" | "new" | "true"
                | "false" | "null" | "undefined" | "typeof" | "readonly" | "public" | "private"
        ),
        SyntaxLang::Python => matches!(
            ident,
            "def" | "class" | "import" | "from" | "as" | "if" | "elif" | "else" | "for" | "while"
                | "in" | "return" | "yield" | "with" | "try" | "except" | "finally" | "raise"
                | "pass" | "break" | "continue" | "and" | "or" | "not" | "is" | "None" | "True"
                | "False" | "async" | "await" | "lambda"
        ),
        SyntaxLang::Go => matches!(
            ident,
            "func" | "package" | "import" | "type" | "struct" | "interface" | "var" | "const"
                | "if" | "else" | "for" | "range" | "switch" | "case" | "default" | "return"
                | "go" | "defer" | "chan" | "select" | "map" | "true" | "false" | "nil"
        ),
        SyntaxLang::C | SyntaxLang::Cpp | SyntaxLang::CSharp | SyntaxLang::Java | SyntaxLang::Kotlin | SyntaxLang::Swift => matches!(
            ident,
            "if" | "else" | "for" | "while" | "do" | "switch" | "case" | "default" | "return"
                | "break" | "continue" | "class" | "struct" | "enum" | "interface" | "public"
                | "private" | "protected" | "static" | "const" | "void" | "int" | "bool" | "auto"
                | "var" | "val" | "fun" | "func" | "let" | "new" | "null" | "nullptr" | "true"
                | "false" | "namespace" | "using" | "package" | "import" | "try" | "catch"
                | "throw" | "async" | "await" | "override" | "virtual" | "template" | "typename"
        ),
        SyntaxLang::Sql => matches!(
            ident.to_ascii_uppercase().as_str(),
            "SELECT" | "FROM" | "WHERE" | "JOIN" | "LEFT" | "RIGHT" | "INNER" | "ON" | "GROUP"
                | "BY" | "ORDER" | "LIMIT" | "INSERT" | "INTO" | "VALUES" | "UPDATE" | "SET"
                | "DELETE" | "CREATE" | "TABLE" | "INDEX" | "DROP" | "AS" | "AND" | "OR" | "NOT"
                | "NULL" | "PRIMARY" | "KEY"
        ),
        SyntaxLang::Shell | SyntaxLang::PowerShell | SyntaxLang::Batch => matches!(
            ident.to_ascii_lowercase().as_str(),
            "if" | "then" | "else" | "elif" | "fi" | "for" | "foreach" | "in" | "do" | "done"
                | "while" | "function" | "return" | "local" | "export" | "param" | "try" | "catch"
                | "finally" | "throw" | "echo" | "set" | "exit" | "true" | "false"
        ),
        SyntaxLang::Css => matches!(
            ident,
            "display" | "flex" | "grid" | "color" | "background" | "border" | "margin" | "padding"
                | "width" | "height" | "position" | "font" | "important"
        ),
        SyntaxLang::Dockerfile => matches!(
            ident.to_ascii_uppercase().as_str(),
            "FROM" | "RUN" | "COPY" | "ADD" | "WORKDIR" | "ENV" | "ARG" | "EXPOSE" | "CMD"
                | "ENTRYPOINT" | "USER" | "LABEL"
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_more_than_twenty_languages() {
        let samples = [
            ("main.rs", Some("rs"), SyntaxLang::Rust),
            ("App.tsx", Some("tsx"), SyntaxLang::TypeScript),
            ("index.mjs", Some("mjs"), SyntaxLang::JavaScript),
            ("script.py", Some("py"), SyntaxLang::Python),
            ("server.go", Some("go"), SyntaxLang::Go),
            ("core.c", Some("c"), SyntaxLang::C),
            ("engine.cpp", Some("cpp"), SyntaxLang::Cpp),
            ("Program.cs", Some("cs"), SyntaxLang::CSharp),
            ("Main.java", Some("java"), SyntaxLang::Java),
            ("App.kt", Some("kt"), SyntaxLang::Kotlin),
            ("View.swift", Some("swift"), SyntaxLang::Swift),
            ("state.json", Some("json"), SyntaxLang::Json),
            ("ci.yml", Some("yml"), SyntaxLang::Yaml),
            ("Cargo.toml", Some("toml"), SyntaxLang::Toml),
            ("schema.sql", Some("sql"), SyntaxLang::Sql),
            ("build.sh", Some("sh"), SyntaxLang::Shell),
            ("run.ps1", Some("ps1"), SyntaxLang::PowerShell),
            ("start.bat", Some("bat"), SyntaxLang::Batch),
            ("index.html", Some("html"), SyntaxLang::Html),
            ("app.xml", Some("xml"), SyntaxLang::Xml),
            ("style.scss", Some("scss"), SyntaxLang::Css),
            ("README.md", Some("md"), SyntaxLang::Markdown),
            ("Dockerfile", None, SyntaxLang::Dockerfile),
            ("Makefile", None, SyntaxLang::Makefile),
            ("app.ini", Some("ini"), SyntaxLang::Ini),
        ];
        assert!(samples.len() >= 24);
        for (name, ext, expected) in samples {
            assert_eq!(SyntaxLang::detect(name, ext), expected);
        }
    }

    #[test]
    fn highlights_utf8_chinese_lines_with_sorted_non_overlapping_boundaries() {
        let line = "pub fn 渲染(name: &str) -> String { let count = 42; \"你好世界\" // 中文注释 }";
        let theme = ThemePalette::default();
        let hit_start = line.find("你好").unwrap();
        let hit_end = hit_start + "你好".len();
        let hit_range = hit_start..hit_end;
        let spans = build_line_highlights(
            line,
            SyntaxLang::Rust,
            theme,
            std::slice::from_ref(&hit_range),
        );
        assert!(!spans.is_empty());

        let mut prev_end = 0usize;
        for (range, _) in &spans {
            assert!(range.start >= prev_end, "高亮区间出现重叠或乱序");
            assert!(range.start < range.end);
            assert!(line.is_char_boundary(range.start));
            assert!(line.is_char_boundary(range.end));
            prev_end = range.end;
        }
    }
}
