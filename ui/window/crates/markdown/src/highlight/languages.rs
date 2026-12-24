// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/code_highlighting/utils/ArboriumHighlighting.ts and the library's `normalizeLanguage`

use markdown_ast::js;

pub const AUTO_DETECT: &str = "auto";
pub const PLAIN_TEXT: &str = "text";
const MAX_LANGUAGE_LENGTH: usize = 128;

/// Sorted, for a quick look.
const ALIASES: [(&str, &str); 115] = [
    ("adoc", "asciidoc"), ("ansible", "yaml"), ("bat", "batch"), ("c#", "c-sharp"), ("c++", "cpp"), ("cc", "cpp"),
    ("cfg", "ini"), ("cjs", "javascript"), ("cl", "commonlisp"), ("clj", "clojure"), ("cljc", "clojure"),
    ("cljs", "clojure"), ("cmd", "batch"), ("comp", "glsl"), ("conf", "ini"), ("config", "ini"), ("cs", "c-sharp"),
    ("csharp", "c-sharp"), ("cts", "typescript"), ("cxx", "cpp"), ("diff", "diff"), ("docker", "dockerfile"),
    ("dts", "devicetree"), ("dtsi", "devicetree"), ("ecmascript", "javascript"), ("erl", "erlang"),
    ("ex", "elixir"), ("exs", "elixir"), ("f#", "fsharp"), ("frag", "glsl"), ("fs", "fsharp"), ("fsi", "fsharp"),
    ("fsx", "fsharp"), ("gql", "graphql"), ("graphqls", "graphql"), ("h", "cpp"), ("hh", "cpp"), ("hpp", "cpp"),
    ("hrl", "erlang"), ("hs", "haskell"), ("htm", "html"), ("hxx", "cpp"), ("j2", "jinja2"), ("jinja", "jinja2"),
    ("jl", "julia"), ("js", "javascript"), ("json5", "json"), ("jsonc", "json"), ("jsx", "tsx"), ("ksh", "bash"),
    ("kt", "kotlin"), ("kts", "kotlin"), ("lisp", "commonlisp"), ("log", "text"), ("md", "markdown"),
    ("mdown", "markdown"), ("mjs", "javascript"), ("mkdn", "markdown"), ("ml", "ocaml"), ("mli", "ocaml"),
    ("mm", "objc"), ("mts", "typescript"), ("nasm", "x86asm"), ("node", "javascript"), ("obj-c", "objc"),
    ("objective-c", "objc"), ("patch", "diff"), ("pbtxt", "textproto"), ("pgsql", "sql"), ("pl", "perl"),
    ("plain", "text"), ("plaintext", "text"), ("plist", "xml"), ("pm", "perl"), ("postgres", "sql"),
    ("postgresql", "sql"), ("proto", "textproto"), ("protobuf", "textproto"), ("ps", "postscript"),
    ("ps1", "powershell"), ("psd1", "powershell"), ("psm1", "powershell"), ("psql", "sql"), ("pwsh", "powershell"),
    ("py", "python"), ("py3", "python"), ("python3", "python"), ("rb", "ruby"), ("res", "rescript"),
    ("resi", "rescript"), ("rq", "sparql"), ("rs", "rust"), ("scm", "scheme"), ("sh", "bash"), ("shell", "bash"),
    ("shellscript", "bash"), ("ss", "scheme"), ("sv", "verilog"), ("svg", "xml"), ("svh", "verilog"),
    ("terraform", "hcl"), ("tf", "hcl"), ("tfvars", "hcl"), ("tla", "tlaplus"), ("ts", "typescript"),
    ("txt", "text"), ("typ", "typst"), ("vbnet", "vb"), ("vert", "glsl"), ("vhd", "vhdl"), ("viml", "vim"),
    ("vimscript", "vim"), ("xhtml", "html"), ("yml", "yaml"), ("zshell", "zsh"),
];
/// The library's own, asked when the ones above do not know a name.
const LIBRARY_ALIASES: [(&str, &str); 20] = [
    ("bat", "batch"), ("c#", "c-sharp"), ("c++", "cpp"), ("cs", "c-sharp"), ("csharp", "c-sharp"),
    ("docker", "dockerfile"), ("dockerfile", "dockerfile"), ("f#", "fsharp"), ("js", "javascript"),
    ("makefile", "make"), ("plain", "text"), ("plaintext", "text"), ("py", "python"), ("rb", "ruby"),
    ("rs", "rust"), ("sh", "bash"), ("shell", "bash"), ("ts", "typescript"), ("txt", "text"), ("yml", "yaml"),
];
pub const LANGUAGES: [&str; 112] = [
    "ada", "agda", "asciidoc", "asm", "awk", "bash", "batch", "c", "c-sharp", "caddy", "capnp", "cedar",
    "cedarschema", "clojure", "cmake", "cobol", "commonlisp", "cpp", "css", "d", "dart", "devicetree", "diff",
    "dockerfile", "dot", "elisp", "elixir", "elm", "erlang", "fish", "fsharp", "gitattributes", "gleam", "glsl",
    "go", "graphql", "groovy", "haskell", "hcl", "hlsl", "html", "idris", "ini", "java", "javascript", "jinja2",
    "jq", "jsdoc", "json", "julia", "just", "kconfig", "kdl", "kotlin", "lean", "lua", "make", "markdown",
    "matlab", "meson", "nginx", "ninja", "nix", "objc", "ocaml", "odin", "perl", "php", "postscript", "powershell",
    "prolog", "proto", "python", "query", "r", "regex", "rego", "rescript", "ron", "ruby", "rust", "scala",
    "scheme", "scss", "solidity", "sparql", "sql", "ssh-config", "starlark", "styx", "svelte", "swift",
    "textproto", "thrift", "tlaplus", "toml", "tsx", "typescript", "typst", "uiua", "vb", "verilog", "vhdl", "vim",
    "vue", "wit", "x86asm", "xml", "yaml", "yuri", "zig", "zsh",
];

fn alias(of: &str) -> Option<&'static str> {
    ALIASES.binary_search_by_key(&of, |(name, _)| name).ok().map(|at| ALIASES[at].1)
}

/// The first word behind the three backticks, in small letters.
fn token(language: &str) -> Option<String> {
    let word = js::trim(language).split(js::is_space).next()?;
    (!word.is_empty()).then(|| word.to_lowercase())
}

/// The language to colour in: a known one, [`PLAIN_TEXT`], [`AUTO_DETECT`], or `None`.
pub fn resolve_highlight_language(language: &str) -> Option<&'static str> {
    let token = token(language)?;
    if token == AUTO_DETECT {
        return Some(AUTO_DETECT);
    }
    if base::text::utf16_len(&token) > MAX_LANGUAGE_LENGTH {
        return None;
    }
    let known = LIBRARY_ALIASES.iter().find(|(name, _)| *name == token).map(|(_, language)| *language);
    let canonical = alias(&token).or_else(|| alias(known?)).or(known);
    let canonical = canonical.unwrap_or(&token);
    if canonical == PLAIN_TEXT {
        return Some(PLAIN_TEXT);
    }
    LANGUAGES.iter().find(|language| **language == canonical).copied()
}

pub fn is_supported_highlight_language(language: &str) -> bool {
    resolve_highlight_language(language).is_some()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HighlightLanguageOption {
    pub code: &'static str,
    pub canonical_code: &'static str,
}

/// Every name a person can choose, with the language it stands for, sorted.
pub fn highlight_language_options() -> Vec<HighlightLanguageOption> {
    thread_local!(static SORTED: Vec<HighlightLanguageOption> = sorted_options());
    SORTED.with(Clone::clone)
}

fn sorted_options() -> Vec<HighlightLanguageOption> {
    let option = |code, canonical_code| HighlightLanguageOption { code, canonical_code };
    let mut options = vec![option(AUTO_DETECT, AUTO_DETECT), option(PLAIN_TEXT, PLAIN_TEXT)];
    options.extend(LANGUAGES.iter().map(|language| option(*language, *language)));
    for (name, canonical) in ALIASES {
        let known = canonical == PLAIN_TEXT || LANGUAGES.contains(&canonical);
        if known && !options.iter().any(|option| option.code == name) {
            options.push(option(name, canonical));
        }
    }
    options.sort_by(|a, b| base::time::compare(a.code, b.code, "", "{}"));
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(ALIASES.is_sorted());
        let resolved = ["JS", " rs title=x", "c++", "text", "log", "auto", "nonsense", "", "dockerfile", "yuri", "shell"];
        assert_eq!(
            resolved.map(resolve_highlight_language),
            [
                Some("javascript"), Some("rust"), Some("cpp"), Some("text"), Some("text"), Some("auto"), None, None,
                Some("dockerfile"), Some("yuri"), Some("bash")
            ]
        );
    }
}
