//! The models code names, and the places that use one without naming it (ADR-184). Only a model's name is kept from what a
//! call was given, since the rest may be a key or a person's words.

use super::How;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Said {
    /// Its name, and for a download the commit it is pinned to.
    Named(How, String, Option<String>),
    NotNamed,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Use {
    /// Counted from 1.
    pub line: usize,
    pub said: Said,
    pub call: String,
}

fn pattern(p: &str) -> Regex {
    Regex::new(p).expect("a model pattern compiles")
}

/// Names of the common families, as text in code. Each needs a version or a size after the family's name, since `command` and
/// `mistral` alone are words, and a service's own prefix (`openai/`, `us.anthropic.`) may come first.
static FAMILY: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"["'`]((?:[a-z0-9-]+/|(?:[a-z]{2,6}\.)?(?:anthropic|meta|amazon|mistral|cohere|deepseek)\.)?(?:claude-(?:\d|opus|sonnet|haiku|fable|instant)|(?:chat)?gpt-[\do]|o[134]-(?:mini|pro|preview|deep)|gemini-(?:\d|pro|flash|embedding)|gemma-?\d|(?:open-)?(?:mistral|mixtral|codestral|pixtral|ministral|magistral|devstral)-[\w]|command-(?:r|a|light|nightly)|grok-\d|llama-?\d|deepseek-(?:chat|coder|reasoner|[rv]\d)|qwen-?[\d]|text-embedding-|embed-(?:english|multilingual|v\d)|voyage-|dall-e-\d|whisper-\d|tts-1|nova-(?:micro|lite|pro|premier)|titan-)[\w.:-]*)["'`]"#,
    )
});

/// Words that say a file talks to a model, by the packages and services common for it.
static USES_AI: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(openai|anthropic|genai|generativeai|generative-ai|mistralai|cohere|groq|ollama|langchain\w*|llama_?index|litellm|bedrock|vertexai|huggingface\w*|transformers|sentence_transformers|ai-sdk|openrouter|replicate|together)\b",
    )
});

/// A model given by a name of its own: `model="..."`, `model: '...'`, `modelId: X`.
static MODEL_IS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?:^|[\s{(,"'])(model(?:_?(?:id|name))?|modelId|modelName)["']?\s*(?::=|=>|[:=])\s*(?:["'`]([^"'`\n]{1,200})["'`]|([A-Za-z_$][\w$.:]*)(\s*[(\[])?)"#,
    )
});
/// `{ model, ... }`, where the name is a variable of the same name.
static MODEL_ALONE: LazyLock<Regex> = LazyLock::new(|| pattern(r"[{,]\s*(model)\s*[,}]"));

/// Hugging Face's downloads.
static DOWNLOAD: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"\b(from_pretrained|hf_hub_download|snapshot_download|SentenceTransformer|CrossEncoder|pipeline|Repo::model|Repo::with_revision)\s*\(",
    )
});
static DOWNLOADS_HERE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)(transformers|huggingface|hf_hub|sentence_transformers|diffusers|\bpeft\b)")
});
static TEXT: LazyLock<Regex> = LazyLock::new(|| pattern(r#"["'`]([^"'`\n]{1,200})["'`]"#));
static REVISION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"\brevision["']?\s*[:=]\s*["'`]([0-9a-f]{40})["'`]"#));
static COMMIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[0-9a-f]{40}$"));
static HUB_NAME: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[A-Za-z0-9][\w.-]*(?:/[A-Za-z0-9][\w.-]*)?$"));

/// What stands where a value would, and is a type or nothing at all.
const NOT_A_VALUE: &[&str] = &[
    "string",
    "str",
    "String",
    "Str",
    "Optional",
    "any",
    "Any",
    "None",
    "null",
    "undefined",
    "nil",
    "unknown",
    "object",
    "true",
    "false",
    "True",
    "False",
    "type",
    "typeof",
    "new",
    "await",
    "keyof",
    "Option",
    "Literal",
    "Annotated",
];

/// The most of a call's text that is read.
const LONGEST_CALL: usize = 800;

/// The languages where text between backticks is text. In others it is a word quoted in a sentence, or a command.
const BACKTICKS: &[&str] = &["javascript", "typescript", "html", "go"];

pub fn in_text(language: &str, source: &str) -> Vec<Use> {
    let mut out: BTreeSet<Use> = BTreeSet::new();
    let line_of = |at: usize| source[..at].matches('\n').count() + 1;
    let commented = |at: usize| {
        let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
        crate::cert_checks::commented(&source[start..])
    };
    let ai_here = USES_AI.is_match(source);
    let mut downloads: Vec<std::ops::Range<usize>> = Vec::new();
    if DOWNLOADS_HERE.is_match(source) {
        for m in DOWNLOAD.captures_iter(source) {
            let whole = m.get(0).expect("a match has its whole");
            if commented(whole.start()) {
                continue;
            }
            let given = inside(&source[whole.end()..]);
            downloads.push(whole.start()..whole.end() + given.len());
            if let Some(said) = downloaded(&m[1], given, source) {
                out.insert(Use {
                    line: line_of(whole.start()),
                    said,
                    call: m[1].to_owned(),
                });
            }
        }
    }
    let in_download = |at: usize| downloads.iter().any(|d| d.contains(&at));
    for m in FAMILY.captures_iter(source) {
        let name = m.get(1).expect("the pattern has a name");
        let quoted_word = source[..name.start()].ends_with('`') && !BACKTICKS.contains(&language);
        if !commented(name.start()) && !in_download(name.start()) && !quoted_word {
            out.insert(Use {
                line: line_of(name.start()),
                said: asked(name.as_str()),
                call: "the name, as text".to_owned(),
            });
        }
    }
    if ai_here {
        for m in MODEL_IS.captures_iter(source) {
            let word = m.get(1).expect("the pattern has a word");
            if commented(word.start()) || in_download(word.start()) {
                continue;
            }
            let said = match (m.get(2), m.get(3)) {
                (Some(text), _) if !is_name(text.as_str()) => continue,
                (Some(text), _) => asked(text.as_str()),
                (_, Some(value)) if NOT_A_VALUE.contains(&value.as_str()) => continue,
                // `model = OpenAI(` makes something else, and what it was given is read by itself.
                (_, Some(value)) if m.get(4).is_some() && !reads_setting(value.as_str()) => {
                    continue;
                }
                (_, Some(value)) if !ends_there(&source[value.end()..]) => continue,
                (_, Some(value)) => {
                    constant(source, value.as_str()).map_or(Said::NotNamed, |name| asked(&name))
                }
                _ => continue,
            };
            // One line can hold a name as text and as what `model` is: it is one use.
            let line = line_of(word.start());
            if !out.iter().any(|u| u.line == line && u.said == said) {
                out.insert(Use {
                    line,
                    said,
                    call: word.as_str().to_owned(),
                });
            }
        }
        for m in MODEL_ALONE.captures_iter(source) {
            let word = m.get(1).expect("the pattern has a word");
            let line = line_of(word.start());
            if commented(word.start())
                || !in_an_object(source, word.start())
                || out.iter().any(|u| u.line == line)
            {
                continue;
            }
            out.insert(Use {
                line,
                said: constant(source, "model").map_or(Said::NotNamed, |name| asked(&name)),
                call: "model".to_owned(),
            });
        }
    }
    out.into_iter().collect()
}

/// Whether a value ends where its name does. After a name in a sentence comes another word, and after a type's its own
/// types: `model: the app's`, `model: Vec<Entry>`.
fn ends_there(rest: &str) -> bool {
    let line = rest.lines().next().unwrap_or_default().trim_start();
    match line.chars().next() {
        None => true,
        Some(c) => ",)}];|&?:([.#/=+".contains(c),
    }
}

/// Whether a name alone between commas is a field of an object being made: not an argument of a call, and not a name being
/// brought in or taken out of something.
fn in_an_object(source: &str, at: usize) -> bool {
    let mut depth = 0;
    let open = (source[..at].char_indices().rev()).find(|(_, c)| {
        match c {
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            '(' | '[' | '{' => return true,
            _ => {}
        }
        false
    });
    let Some((open, '{')) = open else {
        return false;
    };
    let before = source[..open].trim_end();
    if ["import", "export", "const", "let", "var"]
        .iter()
        .any(|w| before.ends_with(w))
        || before.ends_with(',') && {
            // `import whole, { model } from`
            let start = before.rfind('\n').map_or(0, |i| i + 1);
            before[start..].trim_start().starts_with("import")
        }
    {
        return false;
    }
    let given = inside(&source[open + 1..]);
    let after = source[open + 1 + given.len()..]
        .trim_start_matches('}')
        .trim_start();
    let parameter = after.strip_prefix(')').map(str::trim_start);
    let taken_out = after.starts_with('=') && !after.starts_with("==") || after.starts_with(':');
    !taken_out
        && !parameter
            .is_some_and(|a| a.starts_with("=>") || a.starts_with('{') || a.starts_with(':'))
}

fn asked(name: &str) -> Said {
    Said::Named(How::AskedFor, name.to_owned(), None)
}

/// Whether text is shaped like a model's name, and not a sentence or a path.
fn is_name(text: &str) -> bool {
    text.len() <= 120
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text.chars().any(|c| c.is_ascii_alphabetic())
        && (text.chars()).all(|c| c.is_ascii_alphanumeric() || "._-:/@".contains(c))
}

fn reads_setting(value: &str) -> bool {
    ["env", "getenv", "environ", "Getenv", "config", "settings"]
        .iter()
        .any(|w| value.rsplit(['.', ':']).any(|part| part == *w))
}

/// The text a name stands for, when the file sets it once, to text.
fn constant(source: &str, name: &str) -> Option<String> {
    if !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let set = Regex::new(&format!(
        r#"(?m)^\s*(?:(?:export|pub|final|static|public|private|const|let|var|val)\s+)*{name}\s*(?::\s*[&'\w]+\s*)?:?=\s*([^\n]+)"#
    ))
    .ok()?;
    let mut values = set.captures_iter(source);
    let (first, second) = (values.next()?, values.next());
    let value = first[1].trim().trim_end_matches([';', ',']).to_owned();
    let text = TEXT.captures(&value)?;
    // Only text, and nothing beside it: `env.MODEL || "x"` is a setting's to choose.
    (second.is_none() && text[0].len() == value.len() && is_name(&text[1]))
        .then(|| text[1].to_owned())
}

fn downloaded(call: &str, given: &str, source: &str) -> Option<Said> {
    let parts = top_level(given);
    // `pipeline("task", "org/name")`: the first is a task. With no model named, the library picks one.
    let at = usize::from(call == "pipeline");
    let by_word = parts.iter().find_map(|p| {
        [
            "repo_id",
            "model",
            "pretrained_model_name_or_path",
            "model_name_or_path",
        ]
        .iter()
        .find_map(|w| {
            let rest = p.trim().strip_prefix(w)?.trim_start();
            rest.strip_prefix('=').filter(|r| !r.starts_with('='))
        })
    });
    let by_place = (parts.get(at)).filter(|p| !p.contains('=') && !p.trim_start().starts_with('{'));
    let Some(value) = by_word.or(by_place.copied()).map(str::trim) else {
        return Some(Said::NotNamed);
    };
    let text = TEXT.captures(value).filter(|t| t[0].len() == value.len());
    let name = text
        .map(|t| t[1].to_owned())
        .or_else(|| constant(source, value));
    let pinned = REVISION
        .captures(given)
        .map(|m| m[1].to_owned())
        .or_else(|| {
            let last = TEXT.captures(parts.last()?.trim())?[1].to_owned();
            (call == "Repo::with_revision" && COMMIT.is_match(&last)).then_some(last)
        });
    Some(match name.filter(|n| HUB_NAME.is_match(n)) {
        Some(name) => Said::Named(How::Downloaded, name, pinned),
        None => Said::NotNamed,
    })
}

/// What is between a call's parentheses, over as many lines as it takes.
fn inside(rest: &str) -> &str {
    let mut depth = 0;
    let mut quote = None;
    for (at, c) in rest.char_indices() {
        if at >= LONGEST_CALL {
            return &rest[..at];
        }
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'' | '`') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') if depth == 0 => return &rest[..at],
            (None, ')' | ']' | '}') => depth -= 1,
            _ => {}
        }
    }
    rest
}

/// A call's arguments, split at the commas that part them.
fn top_level(given: &str) -> Vec<&str> {
    let (mut depth, mut start, mut quote, mut out) = (0, 0, None, Vec::new());
    for (at, c) in given.char_indices() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'' | '`') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(&given[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    if !given[start..].trim().is_empty() {
        out.push(&given[start..]);
    }
    out
}

#[cfg(test)]
#[path = "reads_tests.rs"]
mod tests;
