//! Code blocks in a description's prose, which rustdoc would otherwise compile and run.
//!
//! Rustdoc takes a block for Rust unless its label names another language, and `cargo test` in the
//! consumer's workspace then builds it as a test and runs it.
//! A vendor's block is an example of a request or an answer, and whoever wrote the description
//! must not get to run code on the machine that tests the generated crate.

use pulldown_cmark::{CodeBlockKind, Event, OffsetIter, Options, Parser, Tag};

/// Gives every code block of `markdown` a label under which rustdoc runs nothing.
///
/// A block without a language is `text`, an indented one becomes a fenced one, which is the only
/// kind that has a label, and Rust stays Rust but is not a test.
///
/// The result is read again, by the parser that rustdoc uses.
/// Markdown nests blocks in more ways than [`relabelled`] rewrites, and where its result does not
/// hold the same code under the new labels, all of the prose becomes one block of text.
pub(super) fn labelled(markdown: &str) -> String {
    let wanted: Vec<CodeBlock> = code_blocks(markdown)
        .into_iter()
        .map(|block| CodeBlock {
            label: Some(label(block.label.as_deref().unwrap_or_default()).to_owned()),
            ..block
        })
        .collect();
    if wanted.is_empty() {
        return markdown.to_owned();
    }
    let relabelled = relabelled(markdown);
    if code_blocks(&relabelled) == wanted {
        return relabelled;
    }
    let fence = fence_around(markdown);
    indoc::formatdoc! {"
        {fence}text
        {markdown}
        {fence}"}
}

/// Reads `markdown` as rustdoc reads a doc comment: an option can move the start of a block.
fn events(markdown: &str) -> OffsetIter<'_> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_SMART_PUNCTUATION;
    Parser::new_ext(markdown, options).into_offset_iter()
}

#[derive(Debug, PartialEq, Eq)]
struct CodeBlock {
    /// What follows the fence, or nothing for an indented block.
    label: Option<String>,
    code: String,
}

/// The code blocks rustdoc finds in `markdown`.
fn code_blocks(markdown: &str) -> Vec<CodeBlock> {
    let mut blocks = Vec::new();
    let mut events = events(markdown);
    while let Some((event, _)) = events.next() {
        if let Event::Start(Tag::CodeBlock(kind)) = event {
            let mut code = String::new();
            while let Some((Event::Text(text), _)) = events.next() {
                code.push_str(&text);
            }
            code.truncate(code.trim_end().len());
            let label = match kind {
                CodeBlockKind::Fenced(info) => Some(info.to_string()),
                CodeBlockKind::Indented => None,
            };
            blocks.push(CodeBlock { label, code });
        }
    }
    blocks
}

/// `markdown` with a [`label`] on every fence, and a fence around every indented block.
fn relabelled(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut copied = 0;
    let mut events = events(markdown);
    while let Some((event, block)) = events.next() {
        let Event::Start(Tag::CodeBlock(kind)) = event else {
            continue;
        };
        match kind {
            CodeBlockKind::Fenced(info) => {
                let fence = &markdown[block.start..];
                let marker = if fence.starts_with('~') { '~' } else { '`' };
                let length = fence.len() - fence.trim_start_matches(marker).len();
                let line = fence.find('\n').unwrap_or(fence.len());
                out.extend([&markdown[copied..block.start + length], label(&info)]);
                copied = block.start + line;
            }
            CodeBlockKind::Indented => {
                let mut code = String::new();
                let mut content = block.start..block.start;
                while let Some((Event::Text(text), line)) = events.next() {
                    if code.is_empty() {
                        content.start = line.start;
                    }
                    content.end = line.end;
                    code.push_str(&text);
                }
                let line = markdown[..content.start].rfind('\n').map_or(0, |at| at + 1);
                // What the blocks around this one put before its first line, without the four
                // columns that make it code.
                let outer = &markdown[line..content.start];
                let outer = outer.strip_suffix("    ").unwrap_or(outer);
                // On further lines, a quote repeats its marker and a list item only its width.
                let inner = outer.replace(|marker| marker != '>', " ");
                let fence = fence_around(&code);
                out.extend([&markdown[copied..line], outer, &fence, "text\n"]);
                for line in code.lines() {
                    let inner = if line.is_empty() {
                        inner.trim_end()
                    } else {
                        &inner
                    };
                    out.extend([inner, line, "\n"]);
                }
                out.extend([inner.as_str(), &fence]);
                if code.ends_with('\n') {
                    out.push('\n');
                }
                copied = content.end;
            }
        }
    }
    out.push_str(&markdown[copied..]);
    out
}

/// A fence that nothing in `code` closes.
fn fence_around(code: &str) -> String {
    let backticks = code.split(|it| it != '`').map(str::len).max().unwrap_or(0);
    "`".repeat(backticks.max(2) + 1)
}

/// The label for a fence whose info string is `info`: the language it begins with.
///
/// Only that one word, because rustdoc gives a meaning to attributes, comments and braces after it.
fn label(info: &str) -> &str {
    let is_first = |it: char| it.is_ascii_alphanumeric() || "_-".contains(it);
    let word = info.trim_start_matches(|it| !is_first(it));
    let end = word.find(|it| !is_first(it) && !"+#.".contains(it));
    match &word[..end.unwrap_or(word.len())] {
        "" => "text",
        word if means_rust(word) => "rust,ignore",
        word => word,
    }
}

/// Whether rustdoc reads a label of only this word as Rust.
fn means_rust(word: &str) -> bool {
    const ATTRIBUTES: [&str; 5] = [
        "should_panic",
        "no_run",
        "compile_fail",
        "test_harness",
        "standalone_crate",
    ];
    let is_error_code = word
        .strip_prefix('E')
        .is_some_and(|code| code.len() == 4 && code.parse::<u32>().is_ok());
    // `rust2021` and `ignore-windows` among them.
    ["rust", "ignore", "edition"]
        .iter()
        .any(|prefix| word.starts_with(prefix))
        || ATTRIBUTES.contains(&word)
        || is_error_code
}

#[cfg(test)]
mod tests {
    use super::labelled;

    #[test]
    fn a_fence_keeps_only_a_label_that_is_no_rust() {
        for (written, expected) in [
            ("```", "```text"),
            ("~~~~", "~~~~text"),
            ("```json", "```json"),
            ("``` json title=\"a.json\"", "```json"),
            ("```c++", "```c++"),
            ("```rust", "```rust,ignore"),
            ("```ignore-windows", "```rust,ignore"),
            ("```rust2021,no_run", "```rust,ignore"),
            ("```E0277", "```rust,ignore"),
            // Rustdoc skips a comment and reads a class as no language.
            ("```(json) should_panic", "```json"),
            ("```{.json}", "```json"),
            ("```E+123", "```rust,ignore"),
            ("```{}", "```text"),
        ] {
            let code = "fn main() {}";
            let end = &written[..written.len() - written.trim_start_matches(['`', '~']).len()];
            let around = |fence: &str| {
                indoc::formatdoc! {"
                    Text.

                    {fence}
                    {code}
                    {end}

                    More."}
            };
            assert_eq!(labelled(&around(written)), around(expected));
        }
    }

    #[test]
    fn an_indented_block_becomes_a_fence_in_the_block_around_it() {
        assert_eq!(
            labelled(indoc::indoc! {"
                Text.

                    one

                      two ```

                - Item

                      three
                10.     four
                            five

                > Quote
                >
                >     six
                >
                >     - seven

                After."}),
            indoc::indoc! {"
                Text.

                ````text
                one

                  two ```
                ````

                - Item

                  ```text
                  three
                  ```
                10. ```text
                    four
                        five
                    ```

                > Quote
                >
                > ```text
                > six
                >
                > - seven
                > ```

                After."},
        );
    }

    /// A fence inside of other blocks, and one that nothing closes.
    #[test]
    fn a_fence_is_found_wherever_it_is() {
        assert_eq!(
            labelled(indoc::indoc! {"
                - > 1. ```
                  >    code

                ```rust
                code"}),
            indoc::indoc! {"
                - > 1. ```text
                  >    code

                ```rust,ignore
                code"}
        );
    }

    /// Spaces at the end of a line are part of the code, in a line of nothing else too.
    #[test]
    fn spaces_at_the_end_of_a_line_stay() {
        assert_eq!(
            labelled("    one  \n      \n    two"),
            "```text\none  \n  \ntwo\n```"
        );
    }

    /// Blocks whose first line does not say what the next ones begin with, so that a rewritten one
    /// would end early and leave code outside: the prose is one block of text then.
    #[test]
    fn code_that_cannot_be_rewritten_in_place_makes_the_prose_text() {
        let prose = indoc::indoc! {"
            Text.

            >-     ````
            >       run()
            >       ````"};
        let expected = indoc::formatdoc! {"
            `````text
            {prose}
            `````"};
        assert_eq!(labelled(prose), expected);
    }

    /// Whatever pieces a description is made of, nothing in it is a test.
    #[test]
    fn no_combination_of_blocks_leaves_a_test() {
        let pieces = [
            "> ", ">", "- ", "-     ", "1. ", "[^a]:", "[^a>b]: ", "    ", "  ", "```", "~~~rust",
            "````\n", "run()\n", "\n", "\n\n",
        ];
        let count = pieces.len();
        for index in 0..count.pow(4) {
            let prose: String = (0..4)
                .map(|place| pieces[index / count.pow(place) % count])
                .collect();
            for block in super::code_blocks(&labelled(&prose)) {
                let label = block.label.unwrap_or_default();
                assert_eq!(super::label(&label), label, "{prose:?}");
                assert_ne!(label, "", "{prose:?}");
            }
        }
    }

    #[test]
    fn prose_without_code_stays_as_it_is() {
        for prose in [
            "",
            "One line",
            indoc::indoc! {"
                Text with `code` and
                    a line further in.

                | a | b |
                |---|---|
            "},
        ] {
            assert_eq!(labelled(prose), prose);
        }
    }
}
