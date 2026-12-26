//! Code blocks in a description's prose, which rustdoc would otherwise compile and run.
//!
//! Rustdoc takes a block for Rust unless its label names another language, and `cargo test` in the
//! consumer's workspace then builds it as a test and runs it.
//! A vendor's block is an example of a request or an answer, and whoever wrote the description
//! must not get to run code on the machine that tests the generated crate.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

/// Gives every code block of `markdown` a label under which rustdoc runs nothing.
///
/// A block without a language is `text`, an indented one becomes a fenced one, which is the only
/// kind that has a label, and Rust stays Rust but is not a test.
pub(super) fn labelled(markdown: &str) -> String {
    // What rustdoc reads doc comments with: an option can move the start of a block.
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_SMART_PUNCTUATION;
    let mut events = Parser::new_ext(markdown, options).into_offset_iter();
    let mut out = String::with_capacity(markdown.len());
    let mut copied = 0;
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
                out.push_str(&markdown[copied..block.start + length]);
                out.push_str(label(&info));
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
                // On further lines, only a quote repeats its marker.
                let inner = outer.replace(|marker| marker != '>', " ");
                // Longer than any fence in the code, which would close it.
                let backticks = code.split(|it| it != '`').map(str::len).max().unwrap_or(0);
                let fence = "`".repeat(backticks.max(2) + 1);

                out.push_str(&markdown[copied..line]);
                out.push_str(&format!("{outer}{fence}text\n"));
                for line in code.lines() {
                    out.push_str(format!("{inner}{line}").trim_end());
                    out.push('\n');
                }
                out.push_str(&format!("{inner}{fence}"));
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

/// The label for a fence whose info string is `info`: the language it begins with.
///
/// Only that one word, because rustdoc gives a meaning to attributes, comments and braces after it.
fn label(info: &str) -> &str {
    let is_word = |it: char| it.is_ascii_alphanumeric() || "+#._-".contains(it);
    match info.split(|it| !is_word(it)).find(|word| !word.is_empty()) {
        None => "text",
        Some(word) if means_rust(word) => "rust,ignore",
        Some(word) => word,
    }
}

/// Whether rustdoc reads a label of only this word as Rust.
fn means_rust(word: &str) -> bool {
    const ATTRIBUTES: [&str; 6] = [
        "should_panic",
        "no_run",
        "compile_fail",
        "test_harness",
        "standalone_crate",
        "custom",
    ];
    let is_error_code = word
        .strip_prefix('E')
        .is_some_and(|code| code.len() == 4 && code.bytes().all(|it| it.is_ascii_digit()));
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
            ("```{.json}", "```.json"),
            ("```{}", "```text"),
        ] {
            let code = "fn main() {}";
            let end = &written[..written.len() - written.trim_start_matches(['`', '~']).len()];
            assert_eq!(
                labelled(&format!("Text.\n\n{written}\n{code}\n{end}\n\nMore.")),
                format!("Text.\n\n{expected}\n{code}\n{end}\n\nMore."),
            );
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
            labelled("- > 1. ```\n  >    code\n\n```rust\ncode"),
            "- > 1. ```text\n  >    code\n\n```rust,ignore\ncode"
        );
    }

    #[test]
    fn prose_without_code_stays_as_it_is() {
        for prose in [
            "",
            "One line",
            "Text with `code` and\n    a line further in.\n\n| a | b |\n|---|---|\n",
        ] {
            assert_eq!(labelled(prose), prose);
        }
    }
}
