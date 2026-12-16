// Parse delimited character sequences
//
// SPDX-License-Identifier: MIT
// Copyright (c) 2025 Diomidis Spinellis
//
// This file is part of the uutils sed package.
// It is licensed under the MIT License.
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use crate::sed::command::ProcessingContext;
use crate::sed::script_char_provider::ScriptCharProvider;
use crate::sed::script_line_provider::ScriptLineProvider;

use std::env;
use std::io::{IsTerminal, stderr};
use std::rc::Rc;

use unicode_width::UnicodeWidthChar;
use uucore::diagnostics;
use uucore::display::Quotable;
use uucore::error::{UResult, USimpleError};

#[derive(Clone, Debug)]
/// The location in a script where a command is defined
pub struct ScriptLocation {
    pub input_name: Rc<str>,  // Shared input name
    pub line_number: usize,   // 1-based line number
    pub column_number: usize, // 1-based column number
    /// The script line, for errors raised after it was consumed.
    /// `None` when diagnostics are off.
    pub line_text: Option<Rc<str>>,
}

impl Default for ScriptLocation {
    fn default() -> Self {
        ScriptLocation {
            input_name: Rc::from("<unknown>"),
            line_number: 1,
            column_number: 1,
            line_text: None,
        }
    }
}

impl ScriptLocation {
    /// Construct with position information from the given providers.
    pub fn at_position(lines: &ScriptLineProvider, line: &ScriptCharProvider) -> Self {
        ScriptLocation {
            line_number: lines.get_line_number(),
            column_number: char_column(line),
            input_name: Rc::from(lines.get_input_name()),
            // Asked per location, not cached for the process: an embedder runs
            // many scripts in one process, with stderr a terminal for some only.
            line_text: if diagnostics::enabled() {
                line.line_text()
            } else {
                None
            },
        }
    }
}

/// GNU's own location prefix for a diagnostic tied to a specific point in the script source,
/// without the trailing `: ` before the message text — verified against the oracle:
/// `-e expression #1, char 5: unterminated `s' command` for the first `-e` (or the
/// first-POSIX-form positional script argument, which GNU labels the same way), or
/// `-e expression #2, char 4: ...` for a later `-e`, each with its own 1-based char column
/// (not a running total across `-e`s, and no line number at all — GNU only counts characters
/// within the one expression). `input_name` here is `ScriptLineProvider::get_input_name`'s own
/// `<script argument N>` marker (`advance_source`, `script_line_provider.rs`) for exactly this
/// case; anything else (a `-f` script file) falls back to the pre-existing, generic
/// `name:line:col: error` form, since GNU's own file-sourced wording hasn't been verified here.
pub(crate) fn location_prefix(input_name: &str, line_number: usize, column: usize) -> String {
    match input_name
        .strip_prefix("<script argument ")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        Some(index) => format!("-e expression #{index}, char {column}"),
        None => format!("{input_name}:{line_number}:{column}: error"),
    }
}

/// Format `msg` as an error at the given script position, followed by the
/// offending script line, underlined, when diagnostics are enabled.
fn script_error(
    input_name: &str,
    line_number: usize,
    column_number: usize,
    line_text: Option<&str>,
    msg: impl ToString,
) -> String {
    let message = format!(
        "{}: {}",
        location_prefix(input_name, line_number, column_number),
        msg.to_string()
    );
    // Line 0: the script was exhausted, so there is no line to show.
    if !diagnostics::enabled() || line_number == 0 {
        return message;
    }
    // A script line that is not valid UTF-8 cannot be drawn.
    let Some(text) = line_text.filter(|text| !text.is_empty()) else {
        return message;
    };

    // `column_number` is a 1-based byte column; at end of line it names the
    // last byte, as GNU's own column does, which may fall inside a character.
    let Some(prefix) =
        text.get(..diagnostics::floor_boundary(text, column_number.saturating_sub(1)))
    else {
        return message;
    };
    let drawn = render_snippet(
        input_name,
        line_number,
        column_number,
        text,
        prefix,
        use_color(),
    );
    format!("{message}\n{drawn}")
}

/// Whether the underline is colored. uucore's diagnostics make the same
/// check but keep it private.
fn use_color() -> bool {
    env::var_os("NO_COLOR").is_none() && stderr().is_terminal()
}

/// Draw `text` as line `line_number` of `input_name`, underlining the
/// character that follows `prefix`, in the layout uucore's diagnostics use:
///
/// ```text
///    ╭─[ <script argument 1>:1:7 ]
///    │
///  1 │ s/a/b/q
///    │       ─
/// ───╯
/// ```
fn render_snippet(
    input_name: &str,
    line_number: usize,
    column_number: usize,
    text: &str,
    prefix: &str,
    color: bool,
) -> String {
    let number = line_number.to_string();
    let margin = " ".repeat(number.len() + 2);
    // Pad by display width so the underline lines up with the character
    // above it; tabs are kept as they are, since their width depends on the
    // terminal.
    let indent: String = prefix
        .chars()
        .flat_map(|c| {
            let (fill, width) = if c == '\t' {
                ('\t', 1)
            } else {
                (' ', c.width().unwrap_or(0))
            };
            std::iter::repeat_n(fill, width)
        })
        .collect();
    // As wide as the offending character; one column past the end of line.
    let width = text[prefix.len()..]
        .chars()
        .next()
        .and_then(UnicodeWidthChar::width)
        .unwrap_or(1)
        .max(1);
    let underline = "─".repeat(width);
    let underline = if color {
        format!("\x1b[31m{underline}\x1b[0m")
    } else {
        underline
    };
    format!(
        "{margin}╭─[ {input_name}:{line_number}:{column_number} ]\n\
         {margin}│\n\
         \x20{number} │ {text}\n\
         {margin}│ {indent}{underline}\n\
         {rule}╯",
        rule = "─".repeat(margin.len()),
    )
}

/// Fail with msg as a compile error at the provider location.
/// The error's exit code is 1 (compilation phase).
pub fn compilation_error<T>(
    lines: &ScriptLineProvider,
    line: &ScriptCharProvider,
    msg: impl ToString,
) -> UResult<T> {
    Err(USimpleError::new(
        1,
        script_error(
            lines.get_input_name(),
            lines.get_line_number(),
            char_column(line),
            str::from_utf8(line.get_line()).ok(),
            msg,
        ),
    ))
}

/// The 1-based column `compilation_error`/`location_error` report: `line.get_pos() + 1`
/// (the position of the character about to be read) everywhere except at end of line, where
/// GNU's own column never runs past the line's own length — verified against the oracle
/// (`sed 's/a/b'`, 5 characters, error `char 5`, not `char 6`).
fn char_column(line: &ScriptCharProvider) -> usize {
    if line.eol() {
        line.get_pos()
    } else {
        line.get_pos() + 1
    }
}

/// Fail with msg as a compilation error at the command's location.
/// The error's exit code is as specified.
fn location_error<T>(location: &ScriptLocation, msg: impl ToString, exit_code: i32) -> UResult<T> {
    Err(USimpleError::new(
        exit_code,
        script_error(
            &location.input_name,
            location.line_number,
            location.column_number,
            location.line_text.as_deref(),
            msg,
        ),
    ))
}

/// Fail with msg as a compilation error at the command's location.
/// The error's exit code is 1 (compilation phase).
pub fn semantic_error<T>(location: &ScriptLocation, msg: impl ToString) -> UResult<T> {
    location_error(location, msg, 1)
}

/// Fail with msg as a runtime error at the command's location.
/// The error's exit code is 2 (processing phase).
pub fn runtime_error<T>(location: &ScriptLocation, msg: impl ToString) -> UResult<T> {
    location_error(location, msg, 2)
}

/// Fail with msg as a runtime error at the command's and input's location.
/// This is to be used in cases where the error depends on both, for example,
/// a fancy regular expression applied on invalid UTF-8 input.
/// (A fixed string match will not err in this case.)
/// The error's exit code is 2 (processing phase).
pub fn input_runtime_error<T>(
    location: &ScriptLocation,
    context: &ProcessingContext,
    msg: impl ToString,
) -> UResult<T> {
    Err(USimpleError::new(
        2,
        format!(
            "{}:{}:{}: {}:{} error: {}",
            location.input_name,
            location.line_number,
            location.column_number,
            context.input_name.quote(),
            context.line_number,
            msg.to_string()
        ),
    ))
}

/// Replace a `compilation_error`'s own generic message with a context-specific one, keeping
/// its location prefix and exit code — used where `parse_regex_for_mode`/`parse_character_class`/
/// `parse_transliteration_bytes` raise the same generic "unterminated ..." message whether they
/// were called for a command address, an `s` command's pattern, or a `y` command's operand, but
/// GNU's own wording for hitting end of input differs by which one it was (verified against the
/// oracle: `sed '/unterminated'` -> "unterminated address regex", `sed 's/a'` -> `` unterminated
/// `s' command ``, `sed 'y/a'` -> `` unterminated `y' command ``, `sed 's/[[:alpha/x/'` (an
/// unclosed POSIX class inside an `s` pattern) -> the same `` unterminated `s' command `` as any
/// other unterminated regex, not a class-specific message).
pub fn remap_unterminated<T>(
    result: UResult<T>,
    lines: &ScriptLineProvider,
    line: &ScriptCharProvider,
    replacement: &str,
) -> UResult<T> {
    result.or_else(|error| {
        // Rebuild each generic error at the position where parsing stopped and replace only an
        // exact match, so the script's name and text, which may hold anything, are never edited.
        let message = error.to_string();
        for generic in [
            "unterminated regular expression",
            "Unterminated bracket expression",
            "unterminated transliteration string",
            "Unterminated POSIX character class, equivalence or collating symbol",
        ] {
            if compilation_error::<()>(lines, line, generic)
                .is_err_and(|generic| generic.to_string() == message)
            {
                return compilation_error(lines, line, replacement);
            }
        }
        Err(error)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The integration tests check the layout; they cannot get color, as
    // their stderr is not a terminal.
    #[test]
    fn the_underline_is_red_when_colored() {
        let drawn = render_snippet("f.sed", 1, 7, "s/a/b/q", "s/a/b/", true);
        assert_eq!(
            drawn,
            concat!(
                "   ╭─[ f.sed:1:7 ]\n",
                "   │\n",
                " 1 │ s/a/b/q\n",
                "   │       \x1b[31m─\x1b[0m\n",
                "───╯",
            )
        );
    }
}
