// Integration tests
//
// SPDX-License-Identifier: MIT
// Copyright (c) 2025 Diomidis Spinellis
//
// This file is part of the uutils sed package.
// It is licensed under the MIT License.
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::fs;
use std::io::{Read, Write};

#[cfg(unix)]
use assert_fs::fixture::{FileWriteStr, PathChild};

use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use uutests::at_and_ucmd;
use uutests::new_ucmd;

////////////////////////////////////////////////////////////
// Test application's invocation
#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_version_command_is_a_no_op() {
    new_ucmd!()
        .arg("v")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("a\n");
    // The version ends at `;` or a space, and compares as GNU's strverscmp does.
    for script in ["v 4.2;p", "v 3.99;p", "v 4.9 ; p"] {
        new_ucmd!()
            .args(&["-n", script])
            .pipe_in("a\n")
            .succeeds()
            .stdout_is("a\n");
    }
    for script in ["v 4.10", "v 5;p"] {
        new_ucmd!()
            .arg(script)
            .pipe_in("a\n")
            .fails()
            .code_is(1)
            .stderr_contains("expected newer version of sed");
    }
}

#[test]
fn test_version() {
    let short = new_ucmd!()
        .arg("-V")
        .succeeds()
        .no_stderr()
        .stdout_str()
        .to_owned();

    new_ucmd!()
        .arg("--version")
        .succeeds()
        .no_stderr()
        .stdout_is(&short);

    assert!(short.contains("uutils"));
}

#[test]
fn test_help_mentions_uutils() {
    new_ucmd!()
        .arg("--help")
        .succeeds()
        .no_stderr()
        .stdout_contains("part of uutils");
}

#[test]
fn test_debug() {
    new_ucmd!().args(&["--debug", ""]).succeeds();
}

#[test]
fn test_silent_alias() {
    new_ucmd!().args(&["--silent", ""]).succeeds();
}

#[test]
fn test_missing_script_argument() {
    new_ucmd!()
        .args(&["-n"])
        .fails()
        .code_is(1)
        .stderr_contains("missing script");
}

#[test]
fn test_no_arguments() {
    new_ucmd!()
        .fails()
        .code_is(1)
        .stdout_contains("Stream editor for filtering and transforming text");
}

#[test]
fn test_positional_script_ok() {
    new_ucmd!().arg("l").succeeds().code_is(0);
}

#[test]
fn test_empty_positional_script_ok() {
    new_ucmd!().arg("").succeeds().code_is(0);
}

#[test]
fn test_e_script_ok() {
    new_ucmd!().args(&["-e", "l"]).succeeds();
}

#[test]
fn test_f_script_ok() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-f", "script/hanoi.sed"])
        .succeeds()
        .stdout_is_bytes(b"");
}

////////////////////////////////////////////////////////////
// Test simple I/O processing
const INPUT_FILES: &[&str] = &[
    "input/two-lines.txt",
    "input/no-new-line.txt",
    "input/dots-4k.txt",
    "input/dots-8k.txt",
    "input/dots-64k.txt",
];

#[test]
fn test_no_script_stdin() {
    for fixture in INPUT_FILES {
        new_ucmd!()
            .arg("")
            .pipe_in_fixture(fixture)
            .succeeds()
            .stdout_is_fixture(fixture);
    }
}

#[test]
fn test_no_script_file() {
    for fixture in INPUT_FILES {
        new_ucmd!()
            .args(&["-e", "", fixture])
            .succeeds()
            .stdout_is_fixture(fixture);
    }
}

/// Test correct functioning of copy_file_range.
#[test]
fn test_multiple_input_files() {
    new_ucmd!()
        .args(&[
            "-e",
            "",
            "input/dots-64k.txt",
            "input/no-new-line.txt",
            "input/dots-64k.txt",
        ])
        .succeeds()
        .stdout_is_fixture("output/multiple_input_files");
}

#[test]
fn test_delete_stdin() {
    for fixture in INPUT_FILES {
        new_ucmd!()
            .arg("d")
            .pipe_in_fixture(fixture)
            .succeeds()
            .no_stdout();
    }
}

#[test]
fn test_delete_file() {
    for fixture in INPUT_FILES {
        new_ucmd!()
            .args(&["-e", "d", fixture])
            .succeeds()
            .no_stdout();
    }
}

#[test]
#[cfg(unix)]
fn test_special_file() {
    for fixture in INPUT_FILES {
        // To test path avoiding copy_file_range
        let devnull = fs::File::create("/dev/null").unwrap();

        new_ucmd!()
            .args(&["-e", "", fixture])
            .set_stdout(devnull)
            .succeeds();
    }
}

/// Create a new test function to verify an execution for specified output.
macro_rules! check_output {
    ($name:ident, $args:expr) => {
        #[test]
        fn $name() {
            new_ucmd!()
                .args(&$args)
                .succeeds()
                .stdout_is_fixture(&format!("output/{}", stringify!($name)));
        }
    };
}

// Run ucmd twice to test POSIX conformance: Once where posix is "--posix"
// and once where it has the dummy value "--follow-symlinks".
// This shall be used to test commands that behave differently under POSIX.
macro_rules! check_output_posix {
    ($name:ident, [$($args:expr),* $(,)?]) => {
        #[test]
        fn $name() {
            for posix in ["--posix", "--follow-symlinks"] {
                new_ucmd!()
                    .args(&[posix $(, $args)*]) // prepend posix, then add args
                    .succeeds()
                    .stdout_is_fixture(&format!("output/{}", stringify!($name)));
            }
        }
    };
}

////////////////////////////////////////////////////////////
// Individual command tests

// Input files
const LINES1: &str = "input/lines1";
const LINES2: &str = "input/lines2";
const NO_NEW_LINE: &str = "input/no-new-line.txt";

////////////////////////////////////////////////////////////
// Comments
check_output!(comment, ["-n", "-e", "4p;# comment", LINES1]);
check_output!(comment_silent, ["-e", "#n", "-e", "4p", LINES1]);
check_output!(comment_no_silent, ["-e", "4p;#n comment", LINES1]);

////////////////////////////////////////////////////////////
// Address ranges: One and two, numeric and pattern
check_output!(addr_one_line, ["-n", "-e", "4p", LINES1]);
check_output!(addr_straddle, ["-n", "-e", "20p", LINES1, LINES2]);
check_output!(addr_last_one_file, ["-n", "-e", "$p", LINES1]);
check_output!(addr_last_two_files, ["-n", "-e", "$p", LINES1, LINES2]);

check_output!(addr_append_empty, ["-e", "$a\\\nhello", "input/empty"]);

check_output!(
    addr_last_empty,
    ["-n", "-e", "$p", LINES1, "input/empty", LINES2]
);

check_output!(addr_past_last, ["-n", "-e", "20p", LINES1]);
check_output!(addr_not_found, ["-n", "-e", "/NOTFOUND/p", LINES1]);
check_output!(addr_found, ["-n", "/l1_7/p", LINES1]);
check_output!(addr_found_space, ["-n", " /l1_7/ p", LINES1]);
check_output!(addr_escaped_delimiter, ["-n", "\\_l1\\_7_p", LINES1]);
check_output!(addr_range_numeric, ["-n", "1,4p", LINES1]);
check_output!(addr_range_to_last, ["-n", "1,$p", LINES1, LINES2]);
check_output!(addr_range_to_pattern, ["-n", "1,/l2_9/p", LINES1, LINES2]);
check_output!(
    addr_range_straddle,
    ["-n", "/l1_3/,/l2_3/p", LINES1, LINES2]
);
check_output!(
    addr_range_separate,
    ["-n", "--separate", "/l1_3/,/l2_3/p", LINES1, LINES2]
);
check_output!(addr_range_from_zero_to_pattern, ["-n", "0,/_1/p", LINES1]);
check_output!(addr_pattern_to_last, ["-n", "/4/,$p", LINES1, LINES2]);
check_output!(addr_pattern_to_straddle, ["-n", "/4/,20p", LINES1, LINES2]);
check_output!(addr_pattern_to_pattern, ["-n", "/4/,/10/p", LINES1, LINES2]);
check_output!(
    addr_pattern_straddle,
    ["-n", "/l2_3/,/l1_8/p", LINES1, LINES2]
);
check_output!(addr_range_reverse, ["-n", "12,3p", LINES1, LINES2]);
check_output!(
    addr_pattern_range_reverse,
    ["-n", "/l1_7/,3p", LINES1, LINES2]
);
check_output!(addr_numeric_to_relative, ["-n", "13,+4p", LINES1, LINES2]);
check_output!(
    addr_pattern_to_relative,
    ["-n", "/l1_6/,+2p", LINES1, LINES2]
);
check_output!(addr_numeric_relative_straddle, ["-n", "12,+1p", LINES1]);
check_output!(
    addr_first_separate,
    ["-n", "--separate", "1p", LINES1, LINES2]
);
check_output!(addr_last_separate, ["-ns", "$p", LINES1, LINES2]);
check_output!(addr_two_lines_semicolon, ["-n", "-e", "4p;8p", LINES1]);
check_output!(addr_two_lines_newline, ["-n", "-e", "4p\n8p", LINES1]);
check_output!(addr_three_lines_semicolon, ["-n", "-e", "4p;8p;1p", LINES1]);
check_output!(addr_one_line_negate, ["-n", "-e", "4!p", LINES1]);
check_output!(addr_range_numeric_negate, ["-n", "1,4!p", LINES1]);
check_output!(
    addr_pattern_to_pattern_negate,
    ["-n", "/1_4/,/10/!p", LINES1]
);
check_output!(addr_empty_re_reuse, ["-n", "/_2/,//p", LINES1, LINES2]);
check_output!(addr_simple_negation, ["-e", r"4,12!s/^/^/", LINES1]);
check_output!(addr_range_even, ["-n", "0~2p", LINES1]);
check_output!(addr_range_odd, ["-n", "1~2p", LINES1]);
check_output!(addr_range_step_zero, ["-n", "10~0p", LINES1]);
check_output!(addr_range_end_multiple, ["-n", "/l1_2/,~10p", LINES1]);

#[test]
fn command_may_end_before_closing_brace() {
    for script in ["{p}", "1{p}", "/a/{p}"] {
        new_ucmd!()
            .arg(script)
            .pipe_in("a\n")
            .succeeds()
            .stdout_is("a\na\n");
    }
}

////////////////////////////////////////////////////////////

// Quantifiers: {m,n}
// m and n are considered to be the first and second numbers in the interval, respectively.

const REGEX_QUANTIFIERS_INPUT: &str =
    "Hello World\nHelo World\nHelllllo World\nHeo Word\nHeo Worl}d\n";

#[test]
fn ere_quantifier_exactly_m() {
    new_ucmd!()
        .args(&["-n", "-E", "-e", "/l{2}/p"])
        .pipe_in(REGEX_QUANTIFIERS_INPUT)
        .succeeds()
        .stdout_is("Hello World\nHelllllo World\n");
}

#[test]
fn ere_quantifier_minimum_m() {
    new_ucmd!()
        .args(&["-n", "-E", "-e", "/l{1,}/p"])
        .pipe_in(REGEX_QUANTIFIERS_INPUT)
        .succeeds()
        .stdout_is("Hello World\nHelo World\nHelllllo World\nHeo Worl}d\n");
}

#[test]
fn ere_quantifier_m_to_n() {
    new_ucmd!()
        .args(&["-n", "-E", "-e", "/l{3,4}/p"])
        .pipe_in(REGEX_QUANTIFIERS_INPUT)
        .succeeds()
        .stdout_is("Helllllo World\n");
}

#[test]
fn ere_quantifier_comma_n() {
    new_ucmd!()
        .args(&["-n", "-E", "-e", "/l{,4}/p"])
        .pipe_in(REGEX_QUANTIFIERS_INPUT)
        .succeeds()
        .stdout_is(REGEX_QUANTIFIERS_INPUT);
}

#[test]
fn bre_quantifier_minimum_m() {
    new_ucmd!()
        .args(&["-n", "-e", "/l\\{3,\\}/p"])
        .pipe_in(REGEX_QUANTIFIERS_INPUT)
        .succeeds()
        .stdout_is("Helllllo World\n");
}

#[test]
fn bre_quantifier_comma() {
    new_ucmd!()
        .args(&["-n", "-e", "/l\\{,\\}/p"])
        .pipe_in(REGEX_QUANTIFIERS_INPUT)
        .succeeds()
        .stdout_is(REGEX_QUANTIFIERS_INPUT);
}

#[test]
fn bre_quantifier_only_closing_brace() {
    new_ucmd!()
        .args(&["-n", "-e", "/l\\}/p"])
        .pipe_in(REGEX_QUANTIFIERS_INPUT)
        .succeeds()
        .stdout_is("Heo Worl}d\n");
}

#[test]
fn test_ere_quantifier_n_gt_m() {
    new_ucmd!()
        .args(&["-E", "-e", "/l{3,2}/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Invalid content of \\{\\}");
}

#[test]
fn test_ere_quantifier_negative_m() {
    new_ucmd!()
        .args(&["-E", "-e", "/l{-2,4}/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Invalid content of \\{\\}");
}

#[test]
fn test_ere_quantifier_invalid_m() {
    new_ucmd!()
        .args(&["-E", "-e", "/l{d,}/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Invalid content of \\{\\}");
}

#[test]
fn test_ere_quantifier_m_too_big() {
    new_ucmd!()
        .args(&["-E", "-e", "/l{32768,}/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Regular expression too big");
}

#[test]
fn test_ere_quantifier_empty() {
    new_ucmd!()
        .args(&["-E", "-e", "/l{}/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Invalid content of \\{\\}");
}

#[test]
fn test_ere_quantifier_whitespace() {
    new_ucmd!()
        .args(&["-E", "-e", "/l{ }/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Invalid content of \\{\\}");
}

#[test]
fn test_ere_quantifier_unmatched_brace() {
    new_ucmd!()
        .args(&["-E", "-e", "/l{,/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Unmatched \\{");
}

#[test]
fn test_ere_quantifier_unmatched_brace_2() {
    new_ucmd!()
        .args(&["-E", "-e", "/l{m,n/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Unmatched \\{");
}

#[test]
fn test_bre_quantifier_unmatched_brace() {
    new_ucmd!()
        .args(&["-e", "/l\\{1,2}/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Unmatched \\{");
}

#[test]
fn test_ere_quantifier_leading_comma_n_too_big() {
    // The {,n} form must enforce the RE_DUP_MAX upper bound on n.
    new_ucmd!()
        .args(&["-E", "-e", "/l{,32768}/p"])
        .fails()
        .code_is(1)
        .stderr_contains("Regular expression too big");
}

// A closing brace used as the regex delimiter must terminate the regex
// rather than being treated as a literal quantifier brace.
#[test]
fn ere_closing_brace_delimiter() {
    new_ucmd!()
        .args(&["-E", "-e", "s}x}-}g"])
        .pipe_in("axbxc\n")
        .succeeds()
        .stdout_is("a-b-c\n");
}

#[test]
fn ere_opening_brace_delimiter() {
    new_ucmd!()
        .args(&["-E", "-e", "s{x{-{g"])
        .pipe_in("axbxc\n")
        .succeeds()
        .stdout_is("a-b-c\n");
}

#[test]
fn bre_closing_brace_delimiter() {
    new_ucmd!()
        .args(&["-e", "s}x}-}g"])
        .pipe_in("axbxc\n")
        .succeeds()
        .stdout_is("a-b-c\n");
}

// Substitution: s
check_output!(subst_any, ["-e", r"s/./X/g", LINES1]);
check_output!(subst_any_global, ["-e", r"s,.,X,g", LINES1]);
check_output!(subst_escaped_magic_separator, ["-e", r"s.\..X.g", LINES1]);
check_output!(subst_escaped_braced_separator, ["-e", r"s/[\/]/Q/", LINES1]);
check_output!(subst_escaped_separator, ["-e", r"s_\__X_", LINES1]);
check_output!(subst_whole_match_group, ["-e", r"s/./(&)/g", LINES1]);
check_output!(subst_print, ["-ne", "s/1_1/S&/p", LINES1]);
check_output!(
    subst_escaped_whole_match_group,
    ["-e", r"s/./(\&)/g", LINES1]
);
check_output!(
    subst_numerical_groups,
    ["-e", r"s/\(.\)\(.\)\(.\)/x\3x\2x\1/g", LINES1]
);
check_output!(
    subst_ere_numerical_groups,
    [
        "--regexp-extended",
        "-e",
        r"s/(.)(.)(.)/x\3x\2x\1/g",
        LINES1
    ]
);
check_output!(
    subst_quantifier_zero_or_one,
    ["-e", r"s/_[0-9]\([0-9]\)\?/_x\1/g", LINES1]
);
check_output!(
    subst_quantifier_one_or_more,
    ["-e", r"s/_[0-9]\+/_x/g", LINES1]
);
check_output!(subst_alternation_operator, ["-e", r"s/0\|1/x/g", LINES1]);
check_output!(subst_multiline, ["-e", "s/_/u0\\\nu1\\\nu2/g", LINES1]);
check_output!(subst_numbered_replacement, ["-e", r"s/./X/4", LINES1]);
check_output!(subst_brace, ["-e", r"s/[123]/X/g", LINES1]);
check_output!(subst_case_insensitive, ["-e", r"s/L/Line/", LINES1]);
check_output!(subst_no_new_line, ["-e", r"s/l/L/g", NO_NEW_LINE]);
check_output!(subst_re_reuse, ["-e", r"2s//M/;1s/l/L/", LINES1]);
check_output!(subst_newline_class, ["-n", r"1{;N;s/[\n]/X/;p;}", LINES1]);
check_output!(subst_newline_re, ["-n", r"1{;N;s/\n/X/;p;}", LINES1]);

#[test]
fn subst_dot_matches_newline() {
    new_ucmd!()
        .arg("N;s/foo.*bar/X/")
        .pipe_in("foo\nbar\n")
        .succeeds()
        .stdout_is("X\n");
}

#[test]
fn subst_multiline_dot_does_not_match_newline() {
    new_ucmd!()
        .arg("N;s/foo.*bar/X/m")
        .pipe_in("foo\nbar\n")
        .succeeds()
        .stdout_is("foo\nbar\n");
}

#[test]
fn subst_multiline_flag_matches_embedded_line_start() {
    new_ucmd!()
        .arg("N;s/^./X/gm")
        .pipe_in("foo\nbar\n")
        .succeeds()
        .stdout_is("Xoo\nXar\n");
}

#[test]
fn subst_multiline_flag_matches_embedded_line_end() {
    new_ucmd!()
        .arg("N;s/.$/X/gM")
        .pipe_in("foo\nbar\n")
        .succeeds()
        .stdout_is("foX\nbaX\n");
}

// Check appropriate selection and behavior of fast_Regex matcher
// Literal matcher
check_output!(subst_literal_start, ["-e", r"s/^l1/L1/", LINES1]);
check_output!(subst_literal_end, ["-e", r"s/2$/TWO/", LINES1]);
check_output!(subst_literal, ["-e", r"s/_/-/", LINES1]);

// Fancy matcher
/// Substitute using a backreference under an explicit UTF-8 locale.
#[test]
fn subst_backref() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/l\(.\)_\1/same-number/", LINES1])
        .succeeds()
        .stdout_is_fixture_bytes("output/subst_backref");
}

/// Substitute a Unicode range under an explicit UTF-8 locale.
#[test]
fn subst_greek() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/[α-ω]/G/g", "input/unicode"])
        .succeeds()
        .stdout_is_fixture_bytes("output/subst_greek");
}

/// Substitute the final Unicode scalar under an explicit UTF-8 locale.
#[test]
fn subst_any_unicode() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/.$/:-)/", "input/unicode"])
        .succeeds()
        .stdout_is_fixture_bytes("output/subst_any_unicode");
}

/// Substitute case-insensitive Unicode text under an explicit UTF-8 locale.
#[test]
fn subst_lcase() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/κ/*/gi", "input/unicode"])
        .succeeds()
        .stdout_is_fixture_bytes("output/subst_lcase");
}

/// Substitute Unicode word matches under an explicit UTF-8 locale.
#[test]
fn subst_word() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-E", "-e", r"s/\w+/WORD/g", "input/unicode"])
        .succeeds()
        .stdout_is_fixture_bytes("output/subst_word");
}

/// Reject FancyRegex-only substitution patterns in byte mode.
#[test]
fn subst_backref_rejected_in_c_locale() {
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&["-e", r"s/\(.\)\1/X/"])
        .fails()
        .stderr_contains("back-references")
        .stderr_contains("not supported in byte mode");
}

/// Allow substitution back-references when the locale selects UTF-8 mode.
#[test]
fn subst_backref_allowed_in_c_utf8_locale() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/\(.\)\1/X/"])
        .pipe_in("aa\n")
        .succeeds()
        .stdout_is_bytes(b"X\n");
}

/// Match non-UTF-8 input bytes with byte escapes in byte mode.
#[test]
fn subst_byte_escape_matches_invalid_input_in_c_locale() {
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&["-e", r"s/\xE9/Z/"])
        .pipe_in(b"\xE9\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"Z\n");
}

/// Match raw invalid UTF-8 script bytes as literal bytes in UTF-8 mode.
#[test]
fn subst_raw_invalid_script_bytes_match_literal_in_c_utf8_locale() {
    let mut script = NamedTempFile::new().expect("create temporary sed script");
    script
        .write_all(b"s/\xC2\xE7\xCF\xC2/\xC6\xFC\xCB\xDC/\n")
        .expect("write temporary sed script");
    let script_path = script.path().to_str().expect("temporary path is UTF-8");

    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-f", script_path])
        .pipe_in(b"\xA4\xC4 \xC2\xE7\xCF\xC2\xA4\xCE\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"\xA4\xC4 \xC6\xFC\xCB\xDC\xA4\xCE\n");
}

#[test]
fn subst_write_file() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    let path = temp.path();
    let cmd = format!("s/_1/S_1/w {}", path.display());

    new_ucmd!().args(&["-n", &cmd, LINES1]).succeeds();

    let mut actual = String::new();
    temp.reopen()?.read_to_string(&mut actual)?;

    let expected = fs::read_to_string("tests/fixtures/sed/output/subst_write_file")?;
    assert_eq!(actual, expected, "Output did not match fixture");

    Ok(())
}

#[test]
fn test_subst_e_flag_basic() {
    new_ucmd!()
        .arg("s/.*/echo hi/e")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\n");
}

#[test]
fn test_subst_e_flag_preserves_unmatched_lines() {
    new_ucmd!()
        .args(&["-e", "s/^match$/echo replaced/e"])
        .pipe_in("no\nmatch\nno\n")
        .succeeds()
        .stdout_is("no\nreplaced\nno\n");
}

#[test]
fn test_subst_e_flag_strips_trailing_newline() {
    // echo produces "hello\n", e flag should strip trailing newline
    new_ucmd!()
        .arg("s/.*/echo hello/e")
        .pipe_in("x\n")
        .succeeds()
        .stdout_is("hello\n");
}

#[test]
#[cfg(unix)]
fn test_subst_e_flag_multiline_output() {
    // Command that produces multiple lines
    new_ucmd!()
        .arg(r#"s/.*/printf 'a\nb'/e"#)
        .pipe_in("x\n")
        .succeeds()
        .stdout_is("a\nb\n");
}

#[test]
fn test_subst_e_flag_combined_with_g() {
    // e flag with other flags
    new_ucmd!().arg("s/x/echo y/ge").pipe_in("x\n").succeeds();
}

#[cfg(unix)]
#[test]
fn test_subst_flags_ep_execute_then_print() {
    // 'ep': execute first, then prints the command's result.
    new_ucmd!()
        .arg("s/.*/echo hi/ep")
        .pipe_in("x\n")
        .succeeds()
        .stdout_is("hi\nhi\n");
}

#[cfg(unix)]
#[test]
fn test_subst_flags_pe_print_then_execute() {
    // 'pe': prints the pre-execution text first, then execute. The 'p'
    // and 'e' flags are applied in the order written, matching GNU sed.
    new_ucmd!()
        .arg("s/.*/echo hi/pe")
        .pipe_in("x\n")
        .succeeds()
        .stdout_is("echo hi\nhi\n");
}

#[test]
fn test_subst_e_flag_rejected_with_posix() {
    // GNU's own wording, verified against the oracle: --posix doesn't know the `e` flag exists
    // at all, so it's rejected the same as any other unrecognized flag — a dedicated "not
    // allowed" refusal is --sandbox's own, tested separately below.
    new_ucmd!()
        .args(&["--posix", "s/.*/echo hi/e"])
        .fails()
        .stderr_contains("unknown option to `s'");
}

#[test]
fn test_subst_e_flag_rejected_with_sandbox() {
    new_ucmd!()
        .args(&["--sandbox", "s/.*/echo hi/e"])
        .fails()
        .stderr_contains("e/r/w commands disabled in sandbox mode");
}

#[test]
fn test_subst_e_flag_command_failure() {
    // A non-existent command produces empty output but sed itself succeeds
    // (matching GNU sed behavior: the shell runs, the command inside fails)
    new_ucmd!()
        .arg("s/.*/nonexistent_command/e")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("\n");
}

#[test]
fn test_subst_e_flag_no_match_no_exec() {
    // If substitution doesn't match, command should not execute
    new_ucmd!()
        .arg("s/nomatch/echo bad/e")
        .pipe_in("hello\n")
        .succeeds()
        .stdout_is("hello\n");
}

////////////////////////////////////////////////////////////
// e command (execute)
// The with-argument form writes the shell's raw, unmodified output to the
// stream, so its byte-exact terminator differs by platform: LF from /bin/sh
// on Unix, CRLF from cmd.exe on Windows. sed's own pattern-space auto-print
// always uses LF. Hence the parallel Unix/Windows tests below.
#[cfg(unix)]
#[test]
fn test_e_command_with_arg_basic() {
    // With an argument, the command runs immediately and its output is
    // written to the stream before the (unmodified) pattern space.
    new_ucmd!()
        .arg("e echo hi")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\na\n");
}

#[cfg(windows)]
#[test]
fn test_e_command_with_arg_basic() {
    new_ucmd!()
        .arg("e echo hi")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\r\na\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_with_arg_no_space_required() {
    // No whitespace is required between 'e' and its argument.
    new_ucmd!()
        .arg("eecho hi")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\na\n");
}

#[cfg(windows)]
#[test]
fn test_e_command_with_arg_no_space_required() {
    new_ucmd!()
        .arg("eecho hi")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\r\na\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_with_arg_runs_real_shell_command() -> Result<(), Box<dyn std::error::Error>> {
    // The argument is executed and not just its output captured.
    // Verify a real filesystem side effect, matching GNU sed's own
    // testsuite check for this command (testsuite/sandbox.sh).
    let temp_dir = assert_fs::TempDir::new()?;
    let marker = temp_dir.child("marker");

    new_ucmd!()
        .arg(format!("etouch {}", marker.path().display()))
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("a\n");

    assert!(marker.path().exists());
    Ok(())
}

#[test]
fn test_e_command_no_arg_pattern_space_becomes_command() {
    // With no argument, the pattern space itself is executed and replaced
    // by the command's output.
    new_ucmd!()
        .arg("e")
        .pipe_in("echo hi\n")
        .succeeds()
        .stdout_is("hi\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_no_arg_strips_one_trailing_newline() {
    new_ucmd!()
        .arg("e")
        .pipe_in("printf \"a\\nb\\n\"\n")
        .succeeds()
        .stdout_is("a\nb\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_with_arg_does_not_strip_trailing_newline() {
    // Unlike the no-argument form, e-with-argument writes the child's
    // stdout unmodified (echo's own newline is preserved).
    new_ucmd!()
        .arg("e echo hi")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\na\n");
}

#[cfg(windows)]
#[test]
fn test_e_command_with_arg_does_not_strip_trailing_newline() {
    // The preserved CRLF (rather than a stripped-then-LF "hi\n") is what
    // proves the with-argument form leaves the child's output unmodified.
    new_ucmd!()
        .arg("e echo hi")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\r\na\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_with_address() {
    new_ucmd!()
        .arg("1e echo address")
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("address\na\nb\n");
}

#[cfg(windows)]
#[test]
fn test_e_command_with_address() {
    new_ucmd!()
        .arg("1e echo address")
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("address\r\na\nb\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_semicolon_is_part_of_argument() {
    // Unlike most commands, ';' does not terminate e's argument.
    // Rest of the line is consumed unconditionally, so the shell (not
    // sed) is what splits on the ';' here.
    new_ucmd!()
        .arg("e echo hi; echo bye")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\nbye\na\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_recognized_escape_decoded() {
    // Escape sequences in the argument are decoded by sed itself (\t is
    // the tab character) before the shell ever sees them, same as a/c/i.
    new_ucmd!()
        .arg(r#"e echo "hi\tthere""#)
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\tthere\na\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_unrecognized_escape_falls_back_to_literal() {
    // '\;' is not a recognized escape, so the backslash is dropped and
    // ';' is kept literally. It's then the shell's own ';' that splits
    // the resulting single-line command into two statements.
    new_ucmd!()
        .arg(r"e echo hi\;there")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("hi\na\n")
        .stderr_contains("there");
}

#[cfg(unix)]
#[test]
fn test_e_command_backslash_continuation() {
    // A trailing backslash continues the argument onto the next script
    // line, joined by an embedded newline. The shell then treats that
    // as two separate statements.
    new_ucmd!()
        .arg("e echo hi \\\nthere")
        .pipe_in("x\n")
        .succeeds()
        .stdout_is("hi\nx\n")
        .stderr_contains("there");
}

#[test]
fn test_e_command_dangling_backslash_falls_back_to_no_arg() {
    // A leading backslash with nothing left to continue into at the end
    // of the script is treated the same as no argument at all.
    new_ucmd!()
        .arg(r"e\")
        .pipe_in("echo hi\n")
        .succeeds()
        .stdout_is("hi\n");
}

#[test]
fn test_e_command_rejected_with_posix() {
    // GNU's own wording, verified against the oracle: --posix simply doesn't recognize `e` as a
    // command at all (a GNU extension entirely absent under --posix), the same as any other
    // GNU-only command letter — --sandbox's own dedicated refusal is tested separately below.
    new_ucmd!()
        .args(&["--posix", "e echo hi"])
        .fails()
        .stderr_contains("unknown command: `e'");
}

#[test]
fn test_e_command_rejected_with_sandbox() {
    new_ucmd!()
        .args(&["--sandbox", "e echo hi"])
        .fails()
        .stderr_contains("e/r/w commands disabled in sandbox mode");
}

#[cfg(unix)]
#[test]
fn test_e_command_rejected_with_sandbox_no_side_effect() -> Result<(), Box<dyn std::error::Error>> {
    // Rejection happens at compile time, before any input is processed, so
    // the shell command must never run.
    let temp_dir = assert_fs::TempDir::new()?;
    let marker = temp_dir.child("marker");

    new_ucmd!()
        .args(&[
            "--sandbox",
            "-e",
            &format!("etouch {}", marker.path().display()),
        ])
        .fails();

    assert!(!marker.path().exists());
    Ok(())
}

#[test]
fn test_e_command_with_arg_command_failure() {
    // A failing command's own error goes to stderr. sed itself succeeds.
    new_ucmd!()
        .arg("e nonexistent_command")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("a\n")
        .stderr_contains("nonexistent_command");
}

#[test]
fn test_e_command_no_arg_command_failure() {
    new_ucmd!()
        .arg("e")
        .pipe_in("nonexistent_command\n")
        .succeeds()
        .stdout_is("\n")
        .stderr_contains("nonexistent_command");
}

#[cfg(unix)]
#[test]
fn test_e_command_no_arg_non_utf8_output_passthrough() {
    // Non-UTF-8 shell output passes through as raw bytes, matching GNU
    // sed rather than being rejected. The pattern space is passed to
    // the shell verbatim, so its printf emits raw 0xff.
    new_ucmd!()
        .arg("e")
        .pipe_in("printf '\\377'\n")
        .succeeds()
        .stdout_is_bytes(b"\xff\n");
}

#[cfg(unix)]
#[test]
fn test_e_command_with_arg_non_utf8_output_passthrough() {
    // Same for the with-argument form (a separate execution path). The
    // doubled backslashes survive sed's own escape decoding as single ones,
    // so the shell's printf emits raw 0xff followed by a newline.
    new_ucmd!()
        .arg(r"e printf '\\377\\n'")
        .pipe_in("a\n")
        .succeeds()
        .stdout_is_bytes(b"\xff\na\n");
}

////////////////////////////////////////////////////////////
// Transliteration: y
check_output!(trans_simple, ["-e", r"y/0123456789/9876543210/", LINES1]);
check_output!(
    trans_delimiter,
    ["-e", r"y10\123456789198765432\101", LINES1]
);
check_output!(trans_no_new_line, ["-e", r"y/l/L/", NO_NEW_LINE]);

/// Transliterate non-UTF-8 input bytes using byte escapes in byte mode.
#[test]
fn trans_byte_escape_matches_invalid_input_in_c_locale() {
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&["-e", r"y/\xE9/Z/"])
        .pipe_in(b"\xE9\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"Z\n");
}

/// Transliterate UTF-8 characters as characters when the locale selects UTF-8 mode.
#[test]
fn trans_utf8_character_in_c_utf8_locale() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"y/κ/K/"])
        .pipe_in("κa\n")
        .succeeds()
        .stdout_is_bytes(b"Ka\n");
}

/// GNU's `\xHH` (and `\dNNN`/`\oNNN`) is always a byte escape, even in UTF-8 mode: it never
/// matches a real multi-byte UTF-8 character sharing the same numeric codepoint. `\xE9` (raw
/// byte 0xE9) leaves a genuine 'é' (U+00E9, encoded as the two bytes 0xC3 0xA9) untouched,
/// since neither of its bytes is 0xE9 (verified against real GNU sed; see FB-033).
#[test]
fn trans_utf8_escape_in_c_utf8_locale() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"y/\xE9/Z/"])
        .pipe_in("é\n")
        .succeeds()
        .stdout_is_bytes("é\n".as_bytes());
}

/// The same byte escape does match a genuine raw 0xE9 byte in the input, in UTF-8 mode, just
/// as it does in the C locale (see `trans_byte_escape_matches_invalid_input_in_c_locale`).
#[test]
fn trans_byte_escape_matches_raw_byte_in_c_utf8_locale() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"y/\xE9/Z/"])
        .pipe_in(b"\xE9\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"Z\n");
}

/// The same byte escape also matches in `s///`, both in the pattern and (producing the raw
/// byte back) in the replacement — this is the primary FB-033 case: `\xff` in a script and a
/// raw byte in the data should match and produce the byte, as GNU does, regardless of locale.
#[test]
fn subst_byte_escape_matches_and_produces_raw_byte_in_c_utf8_locale() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/\xff/X/"])
        .pipe_in(b"\xff\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"X\n");
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/x/\xff/"])
        .pipe_in(b"x\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"\xff\n");
}

/// The same byte escape matches and produces the raw byte in ERE mode (`-E`) too, exercising
/// the other half of `push_pattern_escaped_char`'s `RegexMode`-aware emission.
#[test]
fn subst_byte_escape_matches_raw_byte_in_ere_mode() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-E", "-e", r"s/\xff/X/"])
        .pipe_in(b"\xff\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"X\n");
}

/// A `\xHH` byte escape above ASCII inside a bracket expression, in UTF-8 mode, matches
/// nothing at all — verified against the real GNU oracle: `[\xff]` matches neither the raw
/// byte 0xFF nor the Unicode character U+00FF ('ÿ'). Negated, `[^\xff]` matches any (valid)
/// character instead, since the empty positive class negates to "everything".
#[test]
fn subst_byte_escape_in_bracket_never_matches_in_utf8_mode() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/[\xff]/X/"])
        .pipe_in(b"\xff\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"\xff\n");
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-e", r"s/[^\xff]/X/"])
        .pipe_in(b"a\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"X\n");
}

/// The same escape still matches a raw byte inside a bracket expression in the `C` (byte)
/// locale, unaffected by the UTF-8-mode-only behavior above.
#[test]
fn subst_byte_escape_in_bracket_matches_raw_byte_in_c_locale() {
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&["-e", r"s/[\xff]/X/"])
        .pipe_in(b"\xff\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"X\n");
}

/// A raw (non-UTF-8) byte *in the script argument itself* — not a `\xHH` escape, but the
/// literal byte, as arrives from a shell doing `x=$'\xff'; sed "s/$x/X/"` — also matches the
/// same raw byte in the data. This needs `script`/`expression` to be `OsString`-valued clap
/// arguments (not `String`, which would refuse a non-UTF-8 `OsString` outright) and
/// `ScriptValue::StringVal` to carry `Vec<u8>` rather than `String` end to end.
#[cfg(unix)]
#[test]
fn subst_raw_script_byte_matches_raw_data_byte() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let script = OsString::from_vec(b"s/\xff/X/".to_vec());
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .arg("-e")
        .arg(script)
        .pipe_in(b"\xff\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"X\n");
}

/// `-z` writes NUL, not `\n`, as the record terminator on output too, not just when reading
/// input (FB-078/FA-077). Verified against the oracle.
#[test]
fn null_data_terminates_output_records_with_nul() {
    new_ucmd!()
        .arg("-z")
        .arg("s/a/X/")
        .pipe_in(b"a\0b\0".to_vec())
        .succeeds()
        .stdout_is_bytes(b"X\0b\0");
}

/// A compile error names its source the way GNU does: `-e expression #N, char C:` (no line
/// number — GNU counts characters within the one expression, not lines) for both an `-e` and
/// the first-POSIX-form positional script argument (GNU labels that "-e expression #1" too),
/// with `N` matching the expression's own 1-based position among every `-e` given. Root cause
/// was `ScriptLineProvider` resetting to its no-current-source defaults (empty name, line 0)
/// the instant the source that ran out was itself the one whose exhaustion was the news — by
/// the time `next_line` returns `None`, `advance_source` has already moved the state past it.
/// `last_input_name`/`last_line_number` keep the last `Active` source's own location visible
/// once that happens. Verified against the oracle for the message text on the single/`-e`
/// forms; the second-`-e` case checks only the format and index (the oracle's own char count
/// for that exact case wasn't independently reproduced against the same message text yet).
#[test]
fn compile_error_location_names_the_e_expression() {
    new_ucmd!()
        .args(&["-e", "s/a/b"])
        .pipe_in("")
        .fails()
        .code_is(1)
        .stderr_contains("sed: -e expression #1, char");
    new_ucmd!()
        .arg("s/a/b")
        .pipe_in("")
        .fails()
        .code_is(1)
        .stderr_contains("sed: -e expression #1, char");
    new_ucmd!()
        .args(&["-e", "s/x/y/", "-e", "s/a/b"])
        .pipe_in("")
        .fails()
        .code_is(1)
        .stderr_contains("sed: -e expression #2, char");
}

/// `N` reaching end of input on its very first, untouched attempt preserves the final line's
/// own missing terminator — it does not gain one just because `N` never got a next line to
/// join it with (FB-078/FA-077). Verified against the oracle.
#[test]
fn n_at_true_eof_does_not_add_a_missing_terminator() {
    new_ucmd!()
        .arg("N")
        .pipe_in(b"a".to_vec())
        .succeeds()
        .stdout_is_bytes(b"a");
    // With a terminator to begin with, one is of course still there.
    new_ucmd!()
        .arg("N")
        .pipe_in(b"a\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"a\n");
}

/// `-s` inserts the record terminator between two file operands when the first one's last
/// line lacked one, carrying `pending_newline` across `InPlace::begin`'s per-file
/// `OutputBuffer` (FB-078/FA-077's `-s`-interaction discovery) — `N` reaches true end of
/// input at the end of *each* separate file, so this is the "N at EOF" case, not a join.
/// Verified against the oracle.
#[test]
#[cfg(unix)]
fn n_at_eof_terminator_carries_across_file_operands_with_separate() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f1"), b"a").unwrap();
    std::fs::write(dir.path().join("f2"), b"b").unwrap();

    new_ucmd!()
        .arg("-s")
        .arg("N")
        .arg(dir.path().join("f1"))
        .arg(dir.path().join("f2"))
        .succeeds()
        .stdout_is_bytes(b"a\nb");
}

/// A line without a terminator gets one only before the next output, also when that output
/// comes from the next file operand, so only output that ends the run can lack one. Verified
/// against the oracle.
#[test]
#[cfg(unix)]
fn unterminated_file_ends_its_line_before_the_next_file() {
    let dir = tempfile::tempdir().unwrap();
    let nl = dir.path().join("nl");
    let b = dir.path().join("b");
    let empty = dir.path().join("empty");
    std::fs::write(&nl, b"x").unwrap();
    std::fs::write(&b, b"4\n5\n").unwrap();
    std::fs::write(&empty, b"").unwrap();
    for (args, expected) in [
        (vec![String::new()], &b"x\n4\n5\n"[..]),
        (vec!["-n".into(), "p".into()], b"x\n4\n5\n"),
        (vec!["N;N".into()], b"x\n4\n5\n"),
        (vec!["l".into()], b"x$\nx\n4$\n4\n5$\n5\n"),
        (vec!["-n".into(), "1p".into()], b"x"),
        (vec!["1!G;h;$!d".into()], b"5\n4\nx"),
    ] {
        new_ucmd!()
            .args(&args)
            .arg(&nl)
            .arg(&empty)
            .arg(&b)
            .succeeds()
            .stdout_is_bytes(expected);
    }
    new_ucmd!()
        .args(&["-z", ""])
        .arg(&nl)
        .arg(&b)
        .succeeds()
        .stdout_is_bytes(b"x\x004\n5\n");
    new_ucmd!()
        .arg("")
        .arg(&b)
        .arg(&nl)
        .arg(&empty)
        .succeeds()
        .stdout_is_bytes(b"4\n5\nx");
}

/// Without `-s`, two file operands form one continuous stream: `N` reads straight across the
/// boundary as a real join (not an "N at EOF" case at all, so `f1`'s own missing terminator
/// is irrelevant — it is `f2`'s line that `N` actually joins with, using the ordinary
/// delimiter). Verified against the oracle: this happens to look identical to the `-s` case's
/// output, for an unrelated reason (`f2` and `f1` are only one line long each).
#[test]
#[cfg(unix)]
fn n_joins_across_file_operands_without_separate() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f1"), b"a").unwrap();
    std::fs::write(dir.path().join("f2"), b"b").unwrap();

    new_ucmd!()
        .arg("N")
        .arg(dir.path().join("f1"))
        .arg(dir.path().join("f2"))
        .succeeds()
        .stdout_is_bytes(b"a\nb");
}

/// Case conversion follows GNU 4.9. In the C locale it cases ASCII letters, leaves other ASCII
/// bytes, and writes `\xff` for each byte above ASCII it converts; bytes outside a conversion
/// stay. In a UTF-8 locale it converts valid characters one at a time, and invalid UTF-8 stays
/// as it is while still using up a `\u`. Verified against the oracle.
#[test]
fn case_conversion_follows_the_locale() {
    for (locale, script, input, expected) in [
        (
            "C",
            r"s/.*/\U&/",
            &b"\xffa\xe9b\n"[..],
            &b"\xffA\xffB\n"[..],
        ),
        ("C", r"s/.*/\U&/", "éa\n".as_bytes(), b"\xff\xffA\n"),
        ("C", r"s/.*/\U&/", b"a!0\x7f\n", b"A!0\x7f\n"),
        ("C", r"s/.*/\u&/", b"\xffab\n", b"\xffab\n"),
        ("C", r"s/.*/\l&/", b"\x80A\n", b"\xffA\n"),
        ("C", r"s/.*/\L&\E\x80/", b"A\xe9\n", b"a\xff\x80\n"),
        ("C.UTF-8", r"s/a/\U\xff&\xe9/", b"a\n", b"\xffA\xe9\n"),
        ("C.UTF-8", r"s/a/\u\xff&/", b"a\n", b"\xffa\n"),
        (
            "C.UTF-8",
            r"s/.*/\U&/",
            "éa\n".as_bytes(),
            "ÉA\n".as_bytes(),
        ),
        (
            "C.UTF-8",
            r"s/.*/\L&/",
            "ΣΑΣ ΑΣ\n".as_bytes(),
            "σασ ασ\n".as_bytes(),
        ),
    ] {
        new_ucmd!()
            .env("LC_ALL", locale)
            .arg(script)
            .pipe_in(input.to_vec())
            .succeeds()
            .stdout_is_bytes(expected);
    }
}

/// In a UTF-8 locale case conversion maps one character to one character: a character whose
/// full mapping has more than one character keeps its simple mapping, or stays as it is when
/// it has none. Verified against the oracle over every code point.
#[test]
fn case_conversion_maps_one_character_to_one_character() {
    for (script, input, expected) in [
        (r"s/.*/\U&/", "ßﬁŉǰ\n", "ßﬁŉǰ\n"),
        (r"s/.*/\u&/", "ß\n", "ß\n"),
        (r"s/.*/\L&/", "İ\n", "i\n"),
        (r"s/.*/\l&/", "İX\n", "iX\n"),
        (r"s/.*/\U&/", "ᾀᾗᾧᾳῃῳ\n", "ᾈᾟᾯᾼῌῼ\n"),
        (r"s/.*/\L&/", "ᾈᾼ\n", "ᾀᾳ\n"),
        (r"s/.*/\U&/", "éσ\n", "ÉΣ\n"),
    ] {
        new_ucmd!()
            .env("LC_ALL", "C.UTF-8")
            .arg(script)
            .pipe_in(input)
            .succeeds()
            .stdout_is(expected);
    }
}

/// A `\L`, `\U` or `\E` cancels a pending `\u` or `\l`, while a `\u` or `\l` after `\U` or
/// `\L` still converts the next character. Verified against the oracle.
#[test]
fn case_span_conversion_cancels_a_pending_next_character_conversion() {
    for (locale, script, input, expected) in [
        ("C.UTF-8", r"s/.*/\u\L&/", "hELLO\n", "hello\n"),
        ("C", r"s/.*/\u\L&/", "hELLO\n", "hello\n"),
        ("C.UTF-8", r"s/.*/\l\U&/", "hello\n", "HELLO\n"),
        ("C.UTF-8", r"s/foo/\u\Ezap/", "foo\n", "zap\n"),
        (
            "C.UTF-8",
            r"s/\(foo\) \(bar\)/\u\L\1 \U\2/",
            "foo bar\n",
            "foo BAR\n",
        ),
        ("C.UTF-8", r"s/\(x*\)\(ab\)/\u\1\L\2/", "ab\n", "ab\n"),
        ("C.UTF-8", r"s/.*/\L\u&/", "hELLO\n", "Hello\n"),
        ("C.UTF-8", r"s/.*/\U\l&/", "hello\n", "hELLO\n"),
    ] {
        new_ucmd!()
            .env("LC_ALL", locale)
            .arg(script)
            .pipe_in(input)
            .succeeds()
            .stdout_is(expected);
    }
}

/// A `?` or `\?` stacked on a quantifier makes the quantified atom optional, so `X+?` reads as
/// `(X+)?`, greedy, in BREs and EREs alike. Verified against the oracle.
#[test]
fn question_mark_after_a_quantifier_makes_it_optional() {
    for (args, input, expected) in [
        (&["-E", "s/a+?/X/"][..], "b\n", "Xb\n"),
        (&["-E", "s/a{2,3}?b/X/"], "ab\n", "aX\n"),
        (&["-E", "s/a{2,3}?b/X/"], "aaab\n", "X\n"),
        (&["-E", "s/a+?/X/g"], "aaab\n", "XbX\n"),
        (&["-E", "s/(a)+??/X/2"], "aaab\n", "aaabX\n"),
        (&["-E", "s/[a]+?/X/g"], "aaab\n", "XbX\n"),
        (&["-E", "s/é+?/X/g"], "ééb\n", "XbX\n"),
        (&["s/a\\+\\?/X/"], "b\n", "Xb\n"),
        (&["s/a\\{2\\}\\?b/X/"], "ab\n", "aX\n"),
        (&["s/\\(ab\\)\\{2\\}\\?c/X/"], "abc\n", "abX\n"),
        (&["s/a*\\?/X/"], "aaab\n", "Xb\n"),
    ] {
        new_ucmd!()
            .env("LC_ALL", "C.UTF-8")
            .args(args)
            .pipe_in(input)
            .succeeds()
            .stdout_is(expected);
    }
}

/// In a UTF-8 locale `[[:alpha:]]` matches any letter, while `[:alpha:]` after an escaped `[`
/// is literal text. Verified against the oracle.
#[test]
fn alpha_class_is_unicode_only_inside_a_bracket_expression() {
    for (args, input, expected) in [
        (&[r"s/\[:alpha:]/X/"][..], "a[:alpha:]b\n", "aXb\n"),
        (&["-E", r"s/\[:alpha:]/X/"], "a[:alpha:]b\n", "aXb\n"),
        (&["s/[[:alpha:]]/X/g"], "aé1\n", "XX1\n"),
        (&["s/[^[:alpha:]]/X/g"], "aé1\n", "aéX\n"),
    ] {
        new_ucmd!()
            .env("LC_ALL", "C.UTF-8")
            .args(args)
            .pipe_in(input)
            .succeeds()
            .stdout_is(expected);
    }
}

/// Inside a bracket expression a backslash that starts no character escape is a literal
/// backslash, and the character after it is an ordinary member: `[\<]` matches `\` and `<`,
/// and `[\]` closes after the backslash. `\n` and the other character escapes except `\b`
/// still work there. Verified against the oracle.
#[test]
fn backslash_in_a_bracket_expression_is_literal() {
    for (args, input, expected) in [
        (&[r"s/[\<]/X/g"][..], "a<\\b\n", "aXXb\n"),
        (&["-E", r"s/[\>]/X/g"], "a>\\b\n", "aXXb\n"),
        (&[r"s/[\b]/X/g"], "ab\\\n", "aXX\n"),
        (&[r"s/[\w]/X/g"], "aw\\\n", "aXX\n"),
        (&[r"s/[\]/X/g"], "a\\]\n", "aX]\n"),
        (&[r"s/[^\^]/X/g"], "a\\^\n", "X\\^\n"),
        (&[r"s/[\/]/X/g"], "a/\\\n", "aXX\n"),
        (&[r"s/[\é]/X/g"], "é\\b\n", "XXb\n"),
        (&[r"N;s/[\n]/X/"], "a\nb\n", "aXb\n"),
        (&[r"s/[\t]/X/"], "a\tb\n", "aXb\n"),
    ] {
        new_ucmd!()
            .env("LC_ALL", "C.UTF-8")
            .args(args)
            .pipe_in(input)
            .succeeds()
            .stdout_is(expected);
    }
}

/// A `[` inside a bracket expression that starts no `[:`, `[.` or `[=` is a literal member.
/// Verified against the oracle.
#[test]
fn open_bracket_in_a_bracket_expression_is_literal() {
    for (args, input, expected) in [
        (&["s/[[]/X/g"][..], "a[b\n", "aXb\n"),
        (&["s/[a[b]/X/g"], "a[bc\n", "XXXc\n"),
        (&["-E", "s/[[a]/X/g"], "a[b\n", "XXb\n"),
        (&[r"s/[\[]/X/g"], "a[\\b\n", "aXXb\n"),
    ] {
        new_ucmd!()
            .args(args)
            .pipe_in(input)
            .succeeds()
            .stdout_is(expected);
    }
}

/// In a UTF-8 locale the bytes of a `y` operand, from escapes or not, form characters, and a
/// byte that forms none maps only that byte where it forms no character in the input either.
/// Verified against the oracle.
#[test]
fn transliteration_byte_escapes_form_characters_in_utf8() {
    for (script, input, expected) in [
        (r"y/\xc3/X/", &b"a\xc3\xa9b\n"[..], &b"a\xc3\xa9b\n"[..]),
        (r"y/\xc3/X/", b"a\xc3b\n", b"aXb\n"),
        (r"y/a\xc3/XY/", b"a\xc3\xa9b\xc3\n", b"X\xc3\xa9bY\n"),
        (r"y/\xc3\xa9/X/", b"a\xc3\xa9b\n", b"aXb\n"),
        (r"y/é/\xc3/", b"a\xc3\xa9b\n", b"a\xc3b\n"),
        (r"y/\xc3/é/", b"a\xc3b\n", b"a\xc3\xa9b\n"),
        (r"y/ab/\xc3\xa9Z/", b"ab\n", b"\xc3\xa9Z\n"),
        (r"y/é/X/", b"a\xff\xc3\xa9\n", b"a\xffX\n"),
        ("y/\u{ff}/Y/", b"\xc3\xbf\xff\n", b"Y\xff\n"),
    ] {
        new_ucmd!()
            .env("LC_ALL", "C.UTF-8")
            .arg(script)
            .pipe_in(input.to_vec())
            .succeeds()
            .stdout_is_bytes(expected);
    }
    for script in [r"y/\xc3\xa9/XY/", r"y/ab/\xc3\xa9/"] {
        new_ucmd!()
            .env("LC_ALL", "C.UTF-8")
            .arg(script)
            .pipe_in("ab\n")
            .fails()
            .code_is(1)
            .stderr_contains("strings for `y' command are different lengths");
    }
}

/// `\<` and `\>` match only at a word's start and end, in BREs and EREs alike. Verified
/// against the oracle.
#[test]
fn word_start_and_end_match_in_basic_and_extended_regexes() {
    for mode in [None, Some("-E")] {
        for (input, script, expected) in [
            ("xcat a cat\n", r"s/\<cat/X/g", "xcat a X\n"),
            ("ab cd\n", r"s/\</X/g", "Xab Xcd\n"),
            ("ab cd\n", r"s/\>/X/", "abX cd\n"),
            ("xcat cat cats\n", r"s/\<cat\>/X/g", "xcat X cats\n"),
        ] {
            new_ucmd!()
                .env("LC_ALL", "C.UTF-8")
                .args(&mode.into_iter().chain([script]).collect::<Vec<_>>())
                .pipe_in(input)
                .succeeds()
                .stdout_is(expected);
        }
    }
    // In a BRE, a `*` after `\<` or `\>` has nothing to repeat and is a literal `*`.
    for (script, expected) in [(r"s/\>*/X/", "fooXbar\n"), (r"s/\<*/X/", "foo*bar\n")] {
        new_ucmd!()
            .env("LC_ALL", "C.UTF-8")
            .arg(script)
            .pipe_in("foo*bar\n")
            .succeeds()
            .stdout_is(expected);
    }
}

/// Under `-z`, `w`, `W` and the `s///w` flag end each record they write with NUL, for file,
/// pipe and `-i` input. Verified against the oracle.
#[test]
#[cfg(unix)]
fn null_data_write_commands_end_records_with_nul() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("o");
    for (script, expected) in [("w", &b"a\0b\0"[..]), ("W", b"a\0b\0"), ("s/b/B/w", b"B\0")] {
        new_ucmd!()
            .arg("-z")
            .arg("-n")
            .arg(format!("{script} {}", out.display()))
            .pipe_in(b"a\0b\0".to_vec())
            .succeeds();
        assert_eq!(std::fs::read(&out).unwrap(), expected, "{script}");
    }
    let f = dir.path().join("f");
    std::fs::write(&f, b"a\0b\0").unwrap();
    new_ucmd!()
        .arg("-z")
        .arg("-i")
        .arg(format!("w {}", out.display()))
        .arg(&f)
        .succeeds();
    assert_eq!(std::fs::read(&out).unwrap(), b"a\0b\0");
    assert_eq!(std::fs::read(&f).unwrap(), b"a\0b\0");
    new_ucmd!()
        .arg("-n")
        .arg(format!("w {}", out.display()))
        .pipe_in("a\nb\n")
        .succeeds();
    assert_eq!(std::fs::read(&out).unwrap(), b"a\nb\n");
}

/// A `w` file line without a terminator gets one only before the file's next line, so only
/// the file's last line can lack one, with or without `-s`, `-i` and `-z`. Verified against
/// the oracle.
#[test]
#[cfg(unix)]
fn write_file_defers_a_missing_terminator_to_its_next_line() {
    let dir = tempfile::tempdir().unwrap();
    let nl = dir.path().join("nl");
    let b = dir.path().join("b");
    let out = dir.path().join("out");
    for (args, expected) in [
        (&["-n", "w"][..], &b"x\n4\n5\n"[..]),
        (&["-n", "-s", "W"], b"x\n4\n5\n"),
        (&["-i", "w"], b"x\n4\n5\n"),
        (&["-n", "1w"], b"x"),
        (&["-z", "-n", "w"], b"x\x004\n5\n"),
    ] {
        std::fs::write(&nl, b"x").unwrap();
        std::fs::write(&b, b"4\n5\n").unwrap();
        let (script, options) = args.split_last().unwrap();
        new_ucmd!()
            .args(options)
            .arg(format!("{script} {}", out.display()))
            .arg(&nl)
            .arg(&b)
            .succeeds();
        assert_eq!(std::fs::read(&out).unwrap(), expected, "{args:?}");
    }
}

/// Under `-i`, `w /dev/stdout`, `W /dev/stdout` and the `s///w /dev/stdout` flag write to the
/// real standard output, not to the edited file. A missing terminator is written only before
/// the next standard output line. Verified against the oracle.
#[test]
#[cfg(unix)]
fn in_place_write_to_dev_stdout_goes_to_standard_output() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a");
    let nl = dir.path().join("nl");
    for (script, stdout, edited) in [
        ("w /dev/stdout", &b"1\n2\n3\n"[..], &b"1\n2\n3\n"[..]),
        ("s/2/X/w /dev/stdout", b"X\n", b"1\nX\n3\n"),
        ("N;W /dev/stdout", b"1\n", b"1\n2\n3\n"),
    ] {
        std::fs::write(&a, b"1\n2\n3\n").unwrap();
        new_ucmd!()
            .args(&["-i", "-e", "1w /dev/stdout", "-e", script])
            .arg(&a)
            .succeeds()
            .stdout_is_bytes([&b"1\n"[..], stdout].concat());
        assert_eq!(std::fs::read(&a).unwrap(), edited, "{script}");
    }
    std::fs::write(&a, b"1\n2\n3\n").unwrap();
    std::fs::write(&nl, b"x").unwrap();
    new_ucmd!()
        .args(&["-n", "-i", "w /dev/stdout"])
        .arg(&nl)
        .arg(&a)
        .succeeds()
        .stdout_is_bytes(b"x\n1\n2\n3\n");
    std::fs::write(&nl, b"x").unwrap();
    new_ucmd!()
        .args(&["-i", "w /dev/stdout"])
        .arg(&nl)
        .succeeds()
        .stdout_is_bytes(b"x");
    assert_eq!(std::fs::read(&nl).unwrap(), b"x");
}

/// `-z` reads NUL-terminated records from files and pipes, with `-s` and `-i` too; a newline
/// inside a record is ordinary data. Verified against the oracle.
#[test]
#[cfg(unix)]
fn null_data_splits_file_and_pipe_input_at_nul() {
    let dir = tempfile::tempdir().unwrap();
    let (f, g) = (dir.path().join("f"), dir.path().join("g"));
    std::fs::write(&f, b"a\0b\nc\0d").unwrap();
    std::fs::write(&g, b"e\0f\0").unwrap();
    new_ucmd!()
        .args(&["-z", "s/^/X/"])
        .arg(&f)
        .succeeds()
        .stdout_is_bytes(b"Xa\0Xb\nc\0Xd");
    new_ucmd!()
        .args(&["-z", "s/^/X/"])
        .pipe_in(b"a\0b\nc\0d".to_vec())
        .succeeds()
        .stdout_is_bytes(b"Xa\0Xb\nc\0Xd");
    new_ucmd!()
        .args(&["-z", "-s", "1d"])
        .arg(&f)
        .arg(&g)
        .succeeds()
        .stdout_is_bytes(b"b\nc\0d\0f\0");
    new_ucmd!()
        .args(&["-z", "-i", "1d"])
        .arg(&f)
        .arg(&g)
        .succeeds()
        .no_stdout();
    assert_eq!(std::fs::read(&f).unwrap(), b"b\nc\0d");
    assert_eq!(std::fs::read(&g).unwrap(), b"f\0");
    std::fs::write(&f, b"a\nb\n").unwrap();
    new_ucmd!()
        .arg("s/^/X/")
        .arg(&f)
        .succeeds()
        .stdout_is("Xa\nXb\n");
}

/// Output keeps a missing terminator on the last input line when `n` quits there or `N` finds
/// no next line, also after `D` restarts the cycle, with or without `-z`. `q` still adds one.
/// Verified against the oracle.
#[test]
fn unterminated_last_line_stays_unterminated_after_n_and_d() {
    for (script, input, expected) in [
        ("n", "a\nb\nc", "a\nb\nc"),
        ("n;d", "a\nb\nc", "a\nc"),
        ("n;p", "a", "a"),
        ("N;D", "a\nb", "b"),
        ("N;P;D", "a\nb\nc", "a\nb\nc"),
        ("N;N;D", "a\nb\nc", "b\nc"),
        ("N;D", "a\nb\n", "b\n"),
        ("q", "a", "a\n"),
    ] {
        new_ucmd!()
            .arg(script)
            .pipe_in(input)
            .succeeds()
            .stdout_is(expected);
        new_ucmd!()
            .args(&["-z", script])
            .pipe_in(input.replace('\n', "\0"))
            .succeeds()
            .stdout_is(expected.replace('\n', "\0"));
    }
}

/// `l` shows a newline inside the pattern space as `\n`, with or without `-z`, and counts it
/// toward the line width. Verified against the oracle.
#[test]
fn list_writes_embedded_newline_as_escape() {
    new_ucmd!()
        .args(&["-n", "N;l"])
        .pipe_in("a\nb")
        .succeeds()
        .stdout_is("a\\nb$\n");
    new_ucmd!()
        .args(&["-n", "N;l 4"])
        .pipe_in("ab\ncd\n")
        .succeeds()
        .stdout_is("ab\\\n\\nc\\\nd$\n");
    new_ucmd!()
        .args(&["-z", "-n", "N;l"])
        .pipe_in(b"a\nb\0c\0".to_vec())
        .succeeds()
        .stdout_is_bytes(b"a\\nb\\000c$\0");
}

/// With `-s` or `-i`, an `n` or `N` at a file's last line ends there: under `-n` the next
/// file starts its own script from the top. Verified against the oracle.
#[test]
#[cfg(unix)]
fn next_line_continuation_stops_at_separate_file_end() {
    let dir = tempfile::tempdir().unwrap();
    let (f1, f2) = (dir.path().join("f1"), dir.path().join("f2"));
    for (script, expected) in [("n;p", "c\n"), ("N;p", "b\nc\n")] {
        std::fs::write(&f1, b"a\n").unwrap();
        std::fs::write(&f2, b"b\nc\n").unwrap();
        new_ucmd!()
            .args(&["-s", "-n", script])
            .arg(&f1)
            .arg(&f2)
            .succeeds()
            .stdout_is(expected);
        new_ucmd!()
            .args(&["-i", "-n", script])
            .arg(&f1)
            .arg(&f2)
            .succeeds()
            .no_stdout();
        assert_eq!(std::fs::read(&f1).unwrap(), b"");
        assert_eq!(std::fs::read_to_string(&f2).unwrap(), expected);
    }
}

/// A raw script byte that forms no UTF-8 character is a `y` character of its own in UTF-8
/// mode, as with its escape. Verified against the oracle.
#[test]
fn trans_raw_invalid_script_byte_maps_that_byte_in_c_utf8_locale() {
    let mut script = NamedTempFile::new().expect("create temporary sed script");
    script
        .write_all(b"y/\xE9/Z/")
        .expect("write temporary sed script");
    let script_path = script.path().to_str().expect("temporary path is UTF-8");

    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-f", script_path])
        .pipe_in(b"a\xe9b\xc3\xa9\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"aZb\xc3\xa9\n");
}

#[test]
fn pattern_clear_with_z_command() {
    new_ucmd!()
        .arg("z")
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("\n\n");
}

#[test]
fn pattern_clear_with_z_command_silent_print() {
    new_ucmd!()
        .args(&["-n", "z;p"])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("\n\n");
}

#[test]
fn pattern_clear_with_z_preserves_substitution_flag() {
    new_ucmd!()
        .args(&["-n", "s/a/b/;z;t changed;b;:changed;c\\\nchanged"])
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("changed\n");
}

#[test]
fn pattern_clear_with_z_is_non_posix() {
    new_ucmd!()
        .args(&["--posix", "z"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 1: unknown command: `z'\n");
}
check_output!(trans_newline, ["-e", r"1N;2y/\n/X/", LINES1]);

////////////////////////////////////////////////////////////
// Rich diagnostics, drawn for a terminal and controlled by UUTILS_DIAG
#[test]
fn diagnostics_stay_out_of_the_way_of_scripts() {
    // stderr is not a terminal here, so only the plain message is printed.
    for value in [None, Some(""), Some("never")] {
        let mut command = new_ucmd!();
        if let Some(value) = value {
            command.env("UUTILS_DIAG", value);
        }
        command
            .args(&["--posix", "z"])
            .fails()
            .code_is(1)
            .stderr_is("sed: -e expression #1, char 1: unknown command: `z'\n");
    }
}

#[test]
fn diagnostics_underline_the_offending_character() {
    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&["s/a/b/q"])
        .fails()
        .code_is(1)
        .stderr_is(concat!(
            "sed: -e expression #1, char 7: unknown option to `s'\n",
            "   ╭─[ <script argument 1>:1:7 ]\n",
            "   │\n",
            " 1 │ s/a/b/q\n",
            "   │       ─\n",
            "───╯\n",
        ));
}

#[test]
fn diagnostics_point_at_the_last_character_at_end_of_line() {
    // As in the message, GNU's column at end of line is the last character.
    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&["/adrift"])
        .fails()
        .code_is(1)
        .stderr_is(concat!(
            "sed: -e expression #1, char 7: unterminated address regex\n",
            "   ╭─[ <script argument 1>:1:7 ]\n",
            "   │\n",
            " 1 │ /adrift\n",
            "   │       ─\n",
            "───╯\n",
        ));
}

#[test]
fn diagnostics_point_at_a_multibyte_last_character_at_end_of_line() {
    // GNU's column names the last byte of `日`; the underline covers the whole character.
    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&["/日"])
        .fails()
        .code_is(1)
        .stderr_is(concat!(
            "sed: -e expression #1, char 4: unterminated address regex\n",
            "   ╭─[ <script argument 1>:1:4 ]\n",
            "   │\n",
            " 1 │ /日\n",
            "   │  ──\n",
            "───╯\n",
        ));
}

#[test]
fn diagnostics_count_columns_in_bytes_like_the_message() {
    // `é` is two bytes: the header must use byte column 8, not 7.
    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&["s/é/e/z"])
        .fails()
        .code_is(1)
        .stderr_is(concat!(
            "sed: -e expression #1, char 8: unknown option to `s'\n",
            "   ╭─[ <script argument 1>:1:8 ]\n",
            "   │\n",
            " 1 │ s/é/e/z\n",
            "   │       ─\n",
            "───╯\n",
        ));
}

#[test]
fn diagnostics_reach_errors_raised_after_the_line_was_read() {
    // A reference beyond the reused regex's groups is found when the command
    // runs; the gutter shows line 2.
    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&["-e", "p\n/a/s//\\1/"])
        .pipe_in("ab\n")
        .fails()
        .code_is(2)
        .stderr_contains(concat!(
            "   ╭─[ <script argument 1>:2:1 ]\n",
            "   │\n",
            " 2 │ /a/s//\\1/\n",
            "   │ ─\n",
            "───╯\n",
        ));
}

#[test]
fn diagnostics_line_up_under_wide_characters() {
    // `日本` takes four columns: the underline must sit under `q`.
    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&["s/日本/x/q"])
        .fails()
        .code_is(1)
        .stderr_is(concat!(
            "sed: -e expression #1, char 12: unknown option to `s'\n",
            "   ╭─[ <script argument 1>:1:12 ]\n",
            "   │\n",
            " 1 │ s/日本/x/q\n",
            "   │          ─\n",
            "───╯\n",
        ));
}

#[test]
fn diagnostics_underline_a_wide_character_across_its_columns() {
    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&["p日"])
        .fails()
        .code_is(1)
        .stderr_is(concat!(
            "sed: -e expression #1, char 2: extra characters after command\n",
            "   ╭─[ <script argument 1>:1:2 ]\n",
            "   │\n",
            " 1 │ p日\n",
            "   │  ──\n",
            "───╯\n",
        ));
}

#[test]
fn diagnostics_keep_tabs_and_widen_the_gutter() {
    // Line 10 starts with a tab, kept in the indent so the underline lines up.
    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&[format!("{}\tpz", "p\n".repeat(9))])
        .fails()
        .code_is(1)
        .stderr_contains(concat!(
            "    ╭─[ <script argument 1>:10:3 ]\n",
            "    │\n",
            " 10 │ \tpz\n",
            "    │ \t ─\n",
            "────╯\n",
        ));
}

// The command-specific wording replaces the generic message only, even when the script's
// file name holds that message and a newline.
#[test]
#[cfg(unix)]
fn unterminated_wording_leaves_the_script_file_name_alone() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("unterminated regular expression\nx.sed");
    std::fs::write(&script, "y/a").unwrap();
    for mode in ["never", "always"] {
        new_ucmd!()
            .env("UUTILS_DIAG", mode)
            .arg("-f")
            .arg(&script)
            .fails()
            .code_is(1)
            .stderr_contains(format!(
                "sed: {}:1:3: error: unterminated `y' command\n",
                script.display()
            ));
    }
}

#[test]
fn diagnostics_skip_scripts_that_are_not_utf8() {
    // A line that is not valid UTF-8 cannot be quoted: only the message.
    let mut script = NamedTempFile::new().expect("create temporary sed script");
    script
        .write_all(b"s/\xff/x/q\n")
        .expect("write temporary sed script");
    let script_path = script.path().to_str().expect("temporary path is UTF-8");

    new_ucmd!()
        .env("UUTILS_DIAG", "always")
        .args(&["-f", script_path])
        .fails()
        .code_is(1)
        .stderr_is(format!(
            "sed: {script_path}:1:7: error: unknown option to `s'\n"
        ));
}

////////////////////////////////////////////////////////////
// Pattern space manipulation: D, d, H, h, N, n, P, p, q, x
check_output!(pattern_print_to_newline, ["-n", r"1{;N;P;P;p;}", LINES1]);
check_output!(pattern_next_print, ["-n", r"N;N;P", LINES1]);
check_output!(pattern_delete_to_newline, ["-n", r"2N;3p;3D;3p", LINES1]);
check_output!(pattern_delete_no_newline, ["-e", r"2D", LINES1]);
check_output!(pattern_delete_print, ["-n", r"4d;p", LINES1]);

// FreeBSD sed does not produce any output for the following two
check_output!(pattern_append_delete, ["-e", r"N;N;N;D", LINES1]);
check_output!(pattern_append_delete_2, ["-e", r"N;N;N;D", LINES1, LINES2]);

check_output!(
    pattern_append_delete2_separate,
    ["-s", r"N;N;N;D", LINES1, LINES2]
);
check_output!(
    pattern_hold_append_swap,
    ["-e", r"2h;3H;4g;5G;6x;6p;6x;6p", LINES1]
);
check_output!(
    pattern_swap_separate,
    ["--separate", r"4x;6x", LINES1, LINES2]
);
check_output!(pattern_next_output, ["-e", r"4n", LINES1]);
check_output!(pattern_next_no_output, ["-n", "-e", r"4n", LINES1]);
check_output!(pattern_next_print_output, ["-e", r"4n;p", LINES1]);
check_output!(pattern_next_print_no_output, ["-n", "-e", r"4n;p", LINES1]);
check_output!(pattern_quit, [r"5q", LINES1]);
check_output!(pattern_quit_2, [r"5q", LINES1, LINES2]);
check_output!(pattern_re_reuse, ["-n", r"/_1/p;//p", LINES1]);
check_output!(pattern_subst_re_reuse, ["-n", r"/_1/p;s//-N/p", LINES1]);

#[test]
fn test_quit_exit_code() {
    new_ucmd!()
        .args(&["5q 42", LINES1])
        .fails()
        .code_is(42)
        .stdout_is_fixture("output/pattern_quit");
}

#[test]
fn test_quit_now_exit_code() {
    new_ucmd!()
        .args(&["6Q 12", LINES1])
        .fails()
        .code_is(12)
        .stdout_is_fixture("output/pattern_quit");
}

// Test for delete command preventing automatic pattern printing
#[test]
fn test_delete_command_prevents_automatic_printing() {
    // Test 'd' command - delete line 2
    new_ucmd!()
        .args(&["2d"])
        .pipe_in("line1\nline2\nline3")
        .succeeds()
        .stdout_is("line1\nline3");
}

#[test]
fn test_delete_range_prevents_automatic_printing() {
    // Test 'd' command on range - delete lines 2-3
    new_ucmd!()
        .args(&["2,3d"])
        .pipe_in("line1\nline2\nline3\nline4")
        .succeeds()
        .stdout_is("line1\nline4");
}

#[test]
fn test_change_command_prevents_automatic_printing() {
    // Test 'c' command - change line 2
    new_ucmd!()
        .args(&["2c\\replaced"])
        .pipe_in("line1\nline2\nline3")
        .succeeds()
        .stdout_is("line1\nreplaced\nline3");
}

#[test]
fn test_uppercase_delete_prevents_automatic_printing() {
    // Test 'D' command - delete up to newline and restart
    new_ucmd!()
        .args(&["-e", "N", "-e", "D"])
        .pipe_in("line1\nline2\nline3")
        .succeeds()
        .stdout_is("line3");
}

////////////////////////////////////////////////////////////
// Command blocks: {}
check_output!(
    block_simple_range,
    [
        "-e",
        r#"
4,12 {
	s/^/^/
	s/$/$/
	s/_/T/
}"#,
        LINES1
    ]
);

check_output!(
    block_negative_range,
    [
        "-e",
        r#"
4,12 !{
	s/^/^/
	s/$/$/
	s/_/T/
}"#,
        LINES1
    ]
);

check_output!(
    block_negative_range_2,
    [
        "-e",
        r#"
4,12 !{
	s/^/^/
	s/$/$/
	s/_/T/
}"#,
        LINES1,
        LINES2
    ]
);

check_output!(
    block_nested_selection,
    [
        "-e",
        r#"
4,12 {
	s/^/^/
	/6/,/10/ {
		s/$/$/
		/8/ s/_/T/
	}
}"#,
        LINES1
    ]
);

check_output!(
    block_nested_negative_selection,
    [
        "-e",
        r#"
4,12 !{
	s/^/^/
	/6/,/10/ !{
		s/$/$/
		/8/ !s/_/T/
	}
}"#,
        LINES1
    ]
);

check_output!(
    branch_plain,
    [
        "-n",
        "-e",
        r#"
b label4
:label3
s/^/label3_/p
b end
:label4
2,12b label1
b label2
:label1
s/^/label1_/p
b
:label2
s/^/label2_/p
b label3
:end
"#,
        LINES1
    ]
);

////////////////////////////////////////////////////////////
// Branching: :, b, t
check_output!(
    branch_conditional_simple,
    [
        "-n",
        "-e",
        r#"
s/l1_/l2_/
t ok
b
:ok
s/^/tested /p
"#,
        LINES1,
        LINES2
    ]
);

// SunOS and GNU sed behave as follows: lines 9-$ aren"#,t printed at all
check_output!(
    branch_to_block,
    [
        "-n",
        "-e",
        r#"
5,8b inside
1,5 {
	s/^/^/p
	:inside
	s/$/$/p
}
"#,
        LINES1
    ]
);

// Check that t clears the substitution done flag
check_output!(
    branch_test_clears,
    [
        "-n",
        "-e",
        r#"
1,8s/^/^/
t l1
:l1
t l2
s/$/$/p
b
:l2
s/^/ERROR/
"#,
        LINES1
    ]
);

// Check that reading a line clears the substitution done flag
check_output!(
    branch_cycle_clears,
    [
        "-n",
        "-e",
        r#"
t l2
1,8s/^/^/p
2,7N
b
:l2
s/^/ERROR/p
"#,
        LINES1
    ]
);

check_output!(
    branch_conditional_boundary,
    [
        "-e",
        r#"
{
:b
}
s/l/m/
tb"#,
        LINES1
    ]
);

// T branches when NO substitution was made (inverse of t).
// Lines not ending in "2" leave s/2$/X/ with no match, so T branches to
// :skip and keeps the original line; lines ending in "2" fall through and
// get the "SUB " mark.
check_output!(
    branch_no_sub_simple,
    [
        "-n",
        "-e",
        r#"
s/2$/X/
Tskip
s/^/SUB /
:skip
p
"#,
        LINES1
    ]
);

// Check that T also clears the substitution-done flag, matching t.
// After s/// sets the flag, the first T sees a substitution so it does
// not branch but still clears the flag; the second T then sees no
// substitution and branches to :y. Reaching :y (CLEARED) rather than
// falling through to :x (NOTCLEARED) proves the first T cleared the flag.
check_output!(
    branch_no_sub_clears,
    [
        "-n",
        "-e",
        r#"
s/^/^/
Tx
Ty
:x
s/^/NOTCLEARED /p
b
:y
s/^/CLEARED /p
"#,
        LINES1
    ]
);

#[test]
fn test_branch_no_sub_non_posix() {
    new_ucmd!()
        .args(&["--posix", "T"])
        .fails()
        .code_is(1)
        .stderr_contains("unknown command");
}

////////////////////////////////////////////////////////////
// Text: a, c, i

// Check both POSIX and GNU parsing routines.

check_output!(
    text_simple_insert,
    [
        "-e",
        r#"
2,4i\
extra
"#,
        LINES1
    ]
);

check_output!(
    text_simple_append,
    [
        "-e",
        r#"
2,4a\
extra
"#,
        LINES1
    ]
);

check_output_posix!(
    text_insert_quit,
    [
        "-e",
        r#"
5i\
hello
5q
"#,
        LINES1
    ]
);

check_output_posix!(
    text_insert_between_subst,
    [
        "-n",
        "-e",
        r#"
s/^/before_i/p
20i\
inserted
s/^/after_i/p
"#,
        LINES1,
        LINES2
    ]
);

check_output_posix!(
    text_append_between_subst,
    [
        "-n",
        "-e",
        r#"
5,12s/^/5-12/
s/^/before_a/p
/5-12/a\
appended
s/^/after_a/p
"#,
        LINES1,
        LINES2
    ]
);

check_output_posix!(
    text_append_before_next,
    [
        "-n",
        "-e",
        r#"
s/^/^/p
/l1_/a\
appended
8,10N
s/$/$/p
"#,
        LINES1,
        LINES2
    ]
);

check_output_posix!(
    text_change_global,
    [
        "-n",
        "-e",
        r#"
c\
hello
"#,
        LINES1
    ]
);

check_output_posix!(
    text_change_line,
    [
        "-e",
        r#"
8c\
hello
"#,
        LINES1
    ]
);

check_output_posix!(
    text_change_range,
    [
        "-e",
        r#"
3,14c\
hello
"#,
        LINES1
    ]
);

check_output_posix!(
    text_change_reverse_range,
    [
        "-e",
        r#"
8,3c\
hello
"#,
        LINES1
    ]
);

check_output!(text_delete, ["d", LINES1]);

// Check that the pattern space is deleted.
check_output_posix!(
    text_change_print,
    [
        "-n",
        "-e",
        r#"
c\
changed
p
"#,
        LINES1
    ]
);

// GNU syntax extensions:
// Text can follow the initial \.
// Character escapes are supported.
// Invalid escapes result in the escaped character.
check_output!(
    text_insert_gnu,
    ["-e", "i\\>\\h\\elll\x08o\\nto\\\nall\\a", LINES1]
);

////////////////////////////////////////////////////////////
// r, w, W commands
check_output!(read_ok, [format!("4r {LINES2}"), LINES1.to_string()]);
check_output!(read_missing, ["5r /xyzzyxyzy42", LINES1]);
check_output!(read_empty, ["6r input/empty", LINES1]);
check_output!(
    cmd_read_zero_addr,
    [format!("0r {LINES2}"), LINES1.to_string()]
);
check_output!(
    cmd_read_one_addr,
    [format!("1r {LINES2}"), LINES1.to_string()]
);

#[test]
fn sandbox_rejects_read_command() {
    new_ucmd!()
        .args(&["--sandbox", &format!("1r {LINES2}"), LINES1])
        .fails()
        .stderr_contains("e/r/w commands disabled in sandbox mode");
}

#[test]
fn sandbox_rejects_subst_write_flag() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    let cmd = format!("s/l1/x/w {}", temp.path().display());

    new_ucmd!()
        .args(&["--sandbox", &cmd, LINES1])
        .fails()
        .stderr_contains("e/r/w commands disabled in sandbox mode");

    let mut actual = String::new();
    temp.reopen()?.read_to_string(&mut actual)?;
    assert!(actual.is_empty());

    Ok(())
}

#[test]
fn sandbox_rejects_write_command() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    let cmd = format!("w {}", temp.path().display());

    new_ucmd!()
        .args(&["--sandbox", &cmd, LINES1])
        .fails()
        .stderr_contains("e/r/w commands disabled in sandbox mode");

    let mut actual = String::new();
    temp.reopen()?.read_to_string(&mut actual)?;
    assert!(actual.is_empty());

    Ok(())
}

#[test]
fn sandbox_rejects_first_line_write_command() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    let cmd = format!("W {}", temp.path().display());

    new_ucmd!()
        .args(&["--sandbox", &cmd, LINES1])
        .fails()
        .stderr_contains("e/r/w commands disabled in sandbox mode");

    let mut actual = String::new();
    temp.reopen()?.read_to_string(&mut actual)?;
    assert!(actual.is_empty());

    Ok(())
}

#[test]
fn write_single_file() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    let cmd = format!("3,12w {}", temp.path().display());

    new_ucmd!().args(&["-e", &cmd, LINES1]).succeeds();

    let mut actual = String::new();
    temp.reopen()?.read_to_string(&mut actual)?;

    let expected = fs::read_to_string("tests/fixtures/sed/output/write_single_file")?;
    assert_eq!(actual, expected, "Output did not match fixture");

    Ok(())
}

#[test]
fn write_single_file_no_newline() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    let cmd = format!("w {}", temp.path().display());

    new_ucmd!()
        .args(&[cmd.as_str(), "input/no-new-line.txt"])
        .succeeds();

    let mut actual = String::new();
    temp.reopen()?.read_to_string(&mut actual)?;

    assert_eq!(actual, "Hello", "Output did not match expected");

    Ok(())
}

#[test]
fn write_two_files() -> std::io::Result<()> {
    let temp1 = NamedTempFile::new()?;
    let temp2 = NamedTempFile::new()?;
    let cmd = format!(
        "3,12w {}\n1,2w {}",
        temp1.path().display(),
        temp2.path().display()
    );

    new_ucmd!().args(&["-e", &cmd, LINES1]).succeeds();

    let mut actual = String::new();

    temp1.reopen()?.read_to_string(&mut actual)?;
    let expected = fs::read_to_string("tests/fixtures/sed/output/write_two_files_1")?;
    assert_eq!(actual, expected, "Output 1 did not match fixture");

    actual.clear();

    temp2.reopen()?.read_to_string(&mut actual)?;
    let expected = fs::read_to_string("tests/fixtures/sed/output/write_two_files_2")?;
    assert_eq!(actual, expected, "Output 2 did not match fixture");

    Ok(())
}

#[test]
fn write_first_line_newline() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    let cmd = format!("N;W {}", temp.path().display());

    new_ucmd!()
        .args(&["-n", "-e", &cmd])
        .pipe_in("abc\ndef\n")
        .succeeds();

    let mut actual = String::new();
    temp.reopen()?.read_to_string(&mut actual)?;
    assert_eq!(actual, "abc\n");

    Ok(())
}

#[test]
fn write_first_line_no_newline() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    let cmd = format!("W {}", temp.path().display());

    new_ucmd!()
        .args(&["-n", "-e", &cmd])
        .pipe_in("abc")
        .succeeds();

    let mut actual = String::new();
    temp.reopen()?.read_to_string(&mut actual)?;
    assert_eq!(actual, "abc");

    Ok(())
}

#[test]
fn write_first_line_with_w_command_is_non_posix() {
    new_ucmd!()
        .args(&["--posix", "W /tmp/out"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 1: unknown command: `W'\n");
}

#[test]
fn sandbox_rejects_read_one_line_command() {
    new_ucmd!()
        .args(&["--sandbox", "R /tmp/out", LINES1])
        .fails()
        .stderr_contains("e/r/w commands disabled in sandbox mode");
}

#[test]
fn read_one_line_with_r_command_is_non_posix() {
    new_ucmd!()
        .args(&["--posix", "R /tmp/out"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 1: unknown command: `R'\n");
}

#[test]
fn read_one_line_appends_even_with_suppressed_autoprint() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    fs::write(temp.path(), "x1\nx2\n")?;
    let cmd = format!("R {}", temp.path().display());

    // `-n` suppresses the pattern space auto-print, but `R` still queues the
    // file's lines to the output stream (like `a`/`r`).
    new_ucmd!()
        .args(&["-n", "-e", &cmd])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("x1\nx2\n");

    Ok(())
}

#[test]
fn read_one_line_preserves_last_line_without_newline() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    // Final line has no trailing newline.
    fs::write(temp.path(), "N1\nN2")?;
    let cmd = format!("R {}", temp.path().display());

    // The unterminated last line is emitted verbatim, with no newline added.
    new_ucmd!()
        .args(&["-e", &cmd])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("a\nN1\nb\nN2");

    Ok(())
}

#[test]
fn read_one_line_honors_address_and_advances_only_when_run() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    fs::write(temp.path(), "f1\nf2\nf3\n")?;
    let cmd = format!("2R {}", temp.path().display());

    // `R` runs only on the matched cycle, so the cursor advances only then:
    // line 2 pulls the file's first line, other cycles read nothing.
    new_ucmd!()
        .args(&["-e", &cmd])
        .pipe_in("a\nb\nc\n")
        .succeeds()
        .stdout_is("a\nb\nf1\nc\n");

    Ok(())
}

#[test]
fn read_one_line_distinct_files_have_independent_cursors() -> std::io::Result<()> {
    let f1 = NamedTempFile::new()?;
    let f2 = NamedTempFile::new()?;
    fs::write(f1.path(), "f1\nf2\nf3\n")?;
    fs::write(f2.path(), "x1\nx2\n")?;
    let r1 = format!("R {}", f1.path().display());
    let r2 = format!("R {}", f2.path().display());

    // Each `R` reads from its own file and advances its own cursor; the
    // shorter file simply runs out first.
    new_ucmd!()
        .args(&["-e", &r1, "-e", &r2])
        .pipe_in("a\nb\nc\n")
        .succeeds()
        .stdout_is("a\nf1\nx1\nb\nf2\nx2\nc\nf3\n");

    Ok(())
}

////////////////////////////////////////////////////////////
// =, l, F commands
check_output!(number_continuous, ["/l2_/=", LINES1, LINES2]);
check_output!(number_separate, ["-s", "/l._8/=", LINES1, LINES2]);
check_output!(number_range, ["-e", "10,12=", LINES1]);
check_output!(number_range_out_of_bounds, ["-e", "47,60=", LINES1]);

check_output!(list_ascii, ["-n", "l 60", "input/ascii"]);
check_output!(list_empty, ["-n", "l 60", "input/empty"]);

check_output!(filename_file, ["-n", r"F", LINES1]);
// Non-ASCII filename
check_output!(filename_αρχείο1, [r"F", "input/αρχείο1"]);

#[test]
fn filename_stdin() {
    new_ucmd!()
        .args(&["-n", "F"])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("-\n-\n");
}

#[test]
fn filename_non_posix() {
    new_ucmd!()
        .args(&["--posix", "F"])
        .fails()
        .code_is(1)
        .stderr_contains("unknown command");
}

/// List Unicode input under an explicit UTF-8 locale
/// with uutil extensions enabled.
#[test]
fn list_unicode() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["--uutil-extensions", "l 60", "input/unicode"])
        .succeeds()
        .stdout_is_fixture_bytes("output/list_unicode");
}

// List Unicode input without uutil extensions should generate octal bytes.
check_output!(list_unicode_octal, ["l 60", "input/unicode"]);

/// List Unicode input without uutil extensions should generate octal bytes,
/// even under an explicit UTF-8 locale.
#[test]
fn list_unicode_octal_env() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["l 60", "input/unicode"])
        .succeeds()
        .stdout_is_fixture_bytes("output/list_unicode_octal");
}

/// List invalid UTF-8 bytes without decoding in byte mode.
#[test]
fn list_invalid_utf8_byte_locale() {
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&["-n", "l"])
        .pipe_in(b"\xE9\n".to_vec())
        .succeeds()
        .stdout_is_bytes(b"\\351$\n");
}

////////////////////////////////////////////////////////////
// In-place editing
#[test]
fn in_place_edit_replace() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("input");

    std::fs::write(&path, "hello, world\n")?;

    new_ucmd!()
        .args(&["-i", "-e", "s/world/universe/", path.to_str().unwrap()])
        .succeeds();

    let actual = std::fs::read_to_string(&path)?;

    assert_eq!(actual, "hello, universe\n");
    Ok(())
}

// FB-020: `-i` over several files must treat each one as its own address stream (as if
// `-s` were also given), not one continuous stream across all of them — otherwise `1i`
// only reaches the first file and `$a` only the last.
#[test]
fn in_place_edit_addresses_each_file_separately() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    std::fs::write(&a, "a1\na2\n")?;
    std::fs::write(&b, "b1\nb2\n")?;

    new_ucmd!()
        .args(&["-i", "1i# header", a.to_str().unwrap(), b.to_str().unwrap()])
        .succeeds();
    assert_eq!(std::fs::read_to_string(&a)?, "# header\na1\na2\n");
    assert_eq!(std::fs::read_to_string(&b)?, "# header\nb1\nb2\n");

    std::fs::write(&a, "a1\na2\n")?;
    std::fs::write(&b, "b1\nb2\n")?;
    new_ucmd!()
        .args(&["-i", "$a# footer", a.to_str().unwrap(), b.to_str().unwrap()])
        .succeeds();
    assert_eq!(std::fs::read_to_string(&a)?, "a1\na2\n# footer\n");
    assert_eq!(std::fs::read_to_string(&b)?, "b1\nb2\n# footer\n");
    Ok(())
}

#[test]
// FA-082: an unreadable operand must not stop `-i` from editing the rest of the list — GNU
// reports it and keeps going, exiting 2 only once every operand has had its turn.
fn in_place_edit_continues_past_an_unreadable_file() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let a = dir.path().join("a");
    let nope = dir.path().join("nope");
    std::fs::write(&a, "a\n")?;

    let result = new_ucmd!()
        .args(&["-i", "s/a/z/", nope.to_str().unwrap(), a.to_str().unwrap()])
        .fails();
    result.code_is(2);
    result.stderr_contains(format!("can't read {}", nope.display()));
    assert_eq!(std::fs::read_to_string(&a)?, "z\n");
    Ok(())
}

/// Without `-s`, the last line is the last line of the last operand that has one: empty and
/// unreadable operands after it do not hide it, and an unreadable one is still reported once.
/// Verified against the oracle.
#[test]
#[cfg(unix)]
fn last_line_looks_past_empty_and_unreadable_operands() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a");
    let empty = dir.path().join("empty");
    let nope = dir.path().join("nope");
    std::fs::write(&a, b"1\n2\n3\n").unwrap();
    std::fs::write(&empty, b"").unwrap();
    for (script, expected) in [
        ("N", "1\n2\n3\n"),
        ("$d", "1\n2\n"),
        ("$!N;s/\\n/+/", "1+2\n3\n"),
    ] {
        let result = new_ucmd!().arg(script).arg(&a).arg(&nope).fails();
        result.code_is(2);
        result.stdout_is(expected);
        result.stderr_is(format!(
            "sed: can't read {}: No such file or directory\n",
            nope.display()
        ));
    }
    new_ucmd!()
        .args(&["-n", "$p"])
        .arg(&a)
        .arg(&empty)
        .arg(&empty)
        .succeeds()
        .stdout_is("3\n");
    new_ucmd!()
        .args(&["$a X"])
        .arg(&a)
        .arg(&empty)
        .succeeds()
        .stdout_is("1\n2\n3\nX\n");
    let result = new_ucmd!()
        .args(&["-n", "$="])
        .arg(&a)
        .arg(&nope)
        .arg(&empty)
        .fails();
    result.code_is(2);
    result.stdout_is("3\n");
}

/// Looking for the last line keeps no empty operand open, so more empty operands than the
/// descriptor limit allows still let a later operand's last line be found. Verified against
/// the oracle with `ulimit -n 32`.
#[test]
#[cfg(any(target_os = "linux", target_os = "android"))]
fn last_line_looks_past_more_empty_operands_than_open_files() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("first");
    let last = dir.path().join("last");
    std::fs::write(&first, b"1\n2\n").unwrap();
    std::fs::write(&last, b"x\ny\n").unwrap();
    let empties: Vec<_> = (0..60)
        .map(|i| {
            let path = dir.path().join(format!("e{i}"));
            std::fs::write(&path, b"").unwrap();
            path
        })
        .collect();
    new_ucmd!()
        .limit(rlimit::Resource::NOFILE, 32, 32)
        .args(&["-n", "$p"])
        .arg(&first)
        .args(&empties)
        .arg(&last)
        .succeeds()
        .no_stderr()
        .stdout_is("y\n");
}

// `sed -i SCRIPT FILE`: the argument after `-i` is the script, not a suffix.
#[test]
fn in_place_edit_script_after_bare_i() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("input");

    std::fs::write(&path, "hello, world\n")?;

    new_ucmd!()
        .args(&["-i", "s/world/universe/", path.to_str().unwrap()])
        .succeeds();

    let actual = std::fs::read_to_string(&path)?;
    assert_eq!(actual, "hello, universe\n");
    Ok(())
}

// As in GNU sed, BSD's detached suffix is a script or an input file.
#[test]
fn in_place_edit_detached_suffix_is_not_suffix() -> std::io::Result<()> {
    let script = "s/world/universe/";
    let cases: &[(&[&str], &str)] = &[
        (&["-i", "", "-e", script], ""),
        (&["-i", ".bak", "-e", script], ".bak"),
        // The empty argument is the script, and the script is an input file.
        (&["-i", "", script], "s/world/universe/"),
    ];
    for (args, missing) in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("input");
        std::fs::write(&path, "hello, world\n")?;

        new_ucmd!()
            .args(args)
            .arg(&path)
            .fails()
            .code_is(2)
            .stderr_contains(format!("can't read {missing}: "));
    }
    Ok(())
}

#[test]
fn in_place_edit_backup() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("input");

    std::fs::write(&path, b"hello, world\n")?;

    new_ucmd!()
        .args(&["-i.bak", "-e", "s/world/universe/", path.to_str().unwrap()])
        .succeeds();

    // Read edited file
    let actual = std::fs::read_to_string(&path)?;
    assert_eq!(actual, "hello, universe\n");

    // Read backup file
    let backup_path = path.with_file_name(format!(
        "{}.bak",
        path.file_name().unwrap().to_string_lossy()
    ));
    let backup = std::fs::read_to_string(&backup_path)?;
    assert_eq!(backup, "hello, world\n");

    Ok(())
}

#[test]
fn in_place_edit_backup_forms() -> std::io::Result<()> {
    for (arg, expected) in [
        ("-i.bak", "hello, universe\nhello, universe\n"),
        ("--in-place=.bak", "hello, universe\nhello, universe\n"),
        ("-ni.bak", "hello, universe\n"),
    ] {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("input");
        std::fs::write(&path, "hello, world\n")?;

        new_ucmd!()
            .args(&[arg, "s/world/universe/p", path.to_str().unwrap()])
            .succeeds();

        assert_eq!(std::fs::read_to_string(&path)?, expected, "{arg}");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("input.bak"))?,
            "hello, world\n",
            "{arg}"
        );
    }
    Ok(())
}

// As in GNU sed, the value of `-f` is not taken as `-i`.
#[test]
fn script_file_named_like_in_place_option() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("-ifoo.sed"), "s/world/universe/\n")?;
    std::fs::write(dir.path().join("input"), "hello, world\n")?;

    new_ucmd!()
        .current_dir(dir.path())
        .args(&["-f", "-ifoo.sed", "input"])
        .succeeds()
        .stdout_is("hello, universe\n");

    assert_eq!(
        std::fs::read_to_string(dir.path().join("input"))?,
        "hello, world\n"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn in_place_edit_follow_symlink_edits_target() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = assert_fs::TempDir::new()?;
    let target = temp_dir.child("target.txt");
    let link = temp_dir.child("link.txt");

    target.write_str("hello, world\n")?;

    std::os::unix::fs::symlink(target.path(), link.path())?;

    new_ucmd!()
        .args(&[
            "--follow-symlinks",
            "-i",
            "-e",
            "s/world/universe/",
            link.path().to_str().unwrap(),
        ])
        .succeeds();

    let actual = std::fs::read_to_string(target.path())?;
    assert_eq!(actual, "hello, universe\n");

    Ok(())
}

#[cfg(unix)]
#[test]
fn in_place_edit_symlink_replaced_when_not_following() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = assert_fs::TempDir::new()?;
    let target = temp_dir.child("target.txt");
    let link = temp_dir.child("link.txt");

    target.write_str("hello, world\n")?;

    std::os::unix::fs::symlink(target.path(), link.path())?;

    // Run command without --follow-symlinks
    new_ucmd!()
        .args(&[
            "-i",
            "-e",
            "s/world/universe/",
            link.path().to_str().unwrap(),
        ])
        .succeeds();

    // The original target should be untouched
    let original = std::fs::read_to_string(target.path())?;
    assert_eq!(original, "hello, world\n");

    // The symlink path should now contain the edited content
    let edited = std::fs::read_to_string(link.path())?;
    assert_eq!(edited, "hello, universe\n");

    Ok(())
}

#[cfg(unix)]
#[test]
fn in_place_edit_follow_symlink_with_backup() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = assert_fs::TempDir::new()?;
    let target = temp_dir.child("target.txt");
    let link = temp_dir.child("link.txt");

    target.write_str("hello, world\n")?;

    std::os::unix::fs::symlink(target.path(), link.path())?;

    new_ucmd!()
        .args(&[
            "--follow-symlinks",
            "-i.bak",
            "-e",
            "s/world/universe/",
            link.path().to_str().unwrap(),
        ])
        .succeeds();

    // Verify target was modified
    let edited = std::fs::read_to_string(target.path())?;
    assert_eq!(edited, "hello, universe\n");

    // Backup file is created alongside the target
    let backup_path = target.path().with_file_name(format!(
        "{}.bak",
        target.file_name().unwrap().to_string_lossy()
    ));
    let backup = std::fs::read_to_string(&backup_path)?;
    assert_eq!(backup, "hello, world\n");

    Ok(())
}

#[cfg(unix)]
#[test]
fn in_place_edit_symlink_replaced_with_backup() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = assert_fs::TempDir::new()?;
    let target = temp_dir.child("target.txt");
    let link = temp_dir.child("link.txt");

    target.write_str("hello, world\n")?;

    std::os::unix::fs::symlink(target.path(), link.path())?;

    new_ucmd!()
        .args(&[
            "-i.bak",
            "-e",
            "s/world/universe/",
            link.path().to_str().unwrap(),
        ])
        .succeeds();

    // Target should remain untouched
    let unchanged = std::fs::read_to_string(target.path())?;
    assert_eq!(unchanged, "hello, world\n");

    // Symlink path should now contain the updated content
    let edited = std::fs::read_to_string(link.path())?;
    assert_eq!(edited, "hello, universe\n");

    // Backup of the symlink file (not the target) should exist
    let backup_path = link.path().with_file_name(format!(
        "{}.bak",
        link.file_name().unwrap().to_string_lossy()
    ));
    let backup = std::fs::read_to_string(&backup_path)?;
    assert_eq!(backup, "hello, world\n");

    Ok(())
}

// -i implies -s: each file is edited as a separate stream.

/// Create two input files in a fresh temporary directory.
/// The returned directory must be kept alive for the paths to stay valid.
fn two_inputs(
    first: &str,
    second: &str,
) -> std::io::Result<(tempfile::TempDir, std::path::PathBuf, std::path::PathBuf)> {
    let dir = tempfile::tempdir()?;
    let path1 = dir.path().join("input1");
    let path2 = dir.path().join("input2");
    std::fs::write(&path1, first)?;
    std::fs::write(&path2, second)?;
    Ok((dir, path1, path2))
}

#[test]
fn in_place_edit_separate() -> std::io::Result<()> {
    let a = "a1\na2\na3\n";
    let b = "b1\nb2\nb3\n";

    // Arguments, the two inputs, and the two expected results.
    let cases: &[(&[&str], &str, &str, &str, &str)] = &[
        // $ is the last line of each file, and line numbers restart.
        (&["-i", "-e", "$d"], a, b, "a1\na2\n", "b1\nb2\n"),
        (&["-i", "-e", "1d"], a, b, "a2\na3\n", "b2\nb3\n"),
        (
            &["-i", "-e", "="],
            a,
            b,
            "1\na1\n2\na2\n3\na3\n",
            "1\nb1\n2\nb2\n3\nb3\n",
        ),
        // A range left open at the end of a file does not continue into the next.
        (&["-i", "-e", "/a3/,/b2/d"], a, b, "a1\na2\n", b),
        // N does not join the last line of one file with the first of the next.
        (
            &["-i", "-e", r"N;s/\n/+/"],
            a,
            b,
            "a1+a2\na3\n",
            "b1+b2\nb3\n",
        ),
        // Lines collected in the hold space stay in their own file.
        (
            &["-i", "-e", r"H;$!d;x;s/\n/,/g"],
            a,
            b,
            ",a1,a2,a3\n",
            ",b1,b2,b3\n",
        ),
        // Q on the last line of the first file: the second one is never opened.
        (&["-i", "-e", "$Q"], a, b, "a1\na2\n", b),
        // q still quits for good, leaving the second file alone.
        (&["-i", "-e", "2q"], a, b, "a1\na2\n", b),
        // With -n the pending N is dropped rather than carried into the next file.
        (
            &["-n", "-i", "-e", r"N;s/\n/+/;p"],
            a,
            b,
            "a1+a2\n",
            "b1+b2\n",
        ),
        (&["-n", "-i", "-e", "N;p"], "a1\n", b, "", "b1\nb2\n"),
    ];

    for (args, first, second, expected1, expected2) in cases {
        let (_dir, path1, path2) = two_inputs(first, second)?;
        let mut argv = args.to_vec();
        argv.push(path1.to_str().unwrap());
        argv.push(path2.to_str().unwrap());

        new_ucmd!().args(&argv).succeeds();

        assert_eq!(
            std::fs::read_to_string(&path1)?,
            *expected1,
            "first file, {args:?}"
        );
        assert_eq!(
            std::fs::read_to_string(&path2)?,
            *expected2,
            "second file, {args:?}"
        );
    }
    Ok(())
}

#[test]
fn in_place_edit_separate_backup() -> std::io::Result<()> {
    let (dir, path1, path2) = two_inputs("a1\na2\na3\n", "b1\nb2\nb3\n")?;

    new_ucmd!()
        .args(&[
            "-i.bak",
            "-e",
            "$d",
            path1.to_str().unwrap(),
            path2.to_str().unwrap(),
        ])
        .succeeds();

    assert_eq!(std::fs::read_to_string(&path1)?, "a1\na2\n");
    assert_eq!(std::fs::read_to_string(&path2)?, "b1\nb2\n");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("input1.bak"))?,
        "a1\na2\na3\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("input2.bak"))?,
        "b1\nb2\nb3\n"
    );
    Ok(())
}

#[test]
fn join_lines_quiet_separate() -> std::io::Result<()> {
    let (_dir, path1, path2) = two_inputs("a1\na2\na3\n", "b1\nb2\nb3\n")?;

    // The same pending N, with -s instead of -i, writing to standard output.
    new_ucmd!()
        .args(&[
            "-n",
            "-s",
            "-e",
            r"N;s/\n/+/;p",
            path1.to_str().unwrap(),
            path2.to_str().unwrap(),
        ])
        .succeeds()
        .stdout_is("a1+a2\nb1+b2\n");
    Ok(())
}

////////////////////////////////////////////////////////////
// Large complex scripts

// Math expression evaluation
check_output!(math1, ["-f", "script/math.sed", "input/expression1"]);

// Calculate π (scaled) to several decimal places
check_output!(pi, ["-f", "script/math.sed", "input/pi"]);

/// Solve the Towers of Hanoi puzzle under an explicit UTF-8 locale.
#[test]
fn hanoi() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-f", "script/hanoi.sed", "input/hanoi"])
        .succeeds()
        .stdout_is_fixture_bytes("output/hanoi");
}

////////////////////////////////////////////////////////////
// Long-running scripts
// Test with cargo test -- --ignored

// Check the output of Bach's prelude in C major from WTC book I.
// Run with cargo test test_bach_prelude_matches -- --ignored.
#[test]
#[ignore] // Slow; produces 5.8 MB of raw audio.
fn test_bach_prelude_matches() {
    let res = new_ucmd!()
        .args(&["-E", "-f", "script/bach.sed"])
        .pipe_in("\n")
        .succeeds();

    // Compare SHA-256 output against GNU sed output.
    let mut hasher = Sha256::new();
    hasher.update(res.stdout());
    let digest = hasher.finalize();

    let got = hex::encode(digest);
    assert_eq!(
        got,
        "c4e50d6791a60692745e958dc48d43a40bccea2ce5cea31b7125a40604cc3219"
    );
}

// Draw the Mandelbrot set.
#[ignore] // Slow; takes > 15" on an i7 CPU
#[test]
fn test_mandelbrod() {
    new_ucmd!()
        .args(&["-En", "-f", "script/mandelbrot.sed", "input/newline"])
        .succeeds()
        .stdout_is_fixture("output/mandelbrot");
}

////////////////////////////////////////////////////////////
// Error handling
#[test]
fn test_invalid_backreference() {
    new_ucmd!()
        .args(&["-n", "-e", r"s/./X/;s//\1/", LINES1])
        .fails()
        .code_is(2)
        .stderr_is("sed: -e expression #1, char 8: invalid reference \\1 on command's RHS\n");
}

#[test]
fn test_duplicate_label() {
    // GNU doesn't refuse a duplicate label — verified against the oracle.
    new_ucmd!()
        .args(&[":foo;:foo"])
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("a\n");
}

#[test]
fn test_undefined_label() {
    // GNU's own wording, status, and lack of a `-e expression #N, char C:` location prefix —
    // verified against the oracle. An unresolved branch target is a late-binding setup failure
    // (status 4), not a script syntax error.
    new_ucmd!()
        .args(&["b foo"])
        .fails()
        .code_is(4)
        .stderr_is("sed: can't find label for jump to `foo'\n");
}

#[test]
fn test_incomplete_test_command_posix() {
    new_ucmd!()
        .args(&["--posix", "i\\"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 2: incomplete command\n");
}

#[test]
fn test_error_at_end_of_script_keeps_its_position() {
    // The script is exhausted when the error is found: report its last line,
    // as GNU sed does ("-e expression #1").
    new_ucmd!()
        .args(&["s/a/b\\"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 6: unterminated `s' command\n");
}

#[test]
fn test_error_at_end_of_script_file_keeps_its_position() {
    // The replacement on the last line of a script file runs past its end:
    // report that file and line.
    let mut script = NamedTempFile::new().expect("create temporary sed script");
    script
        .write_all(b"p\n$!d\ns/one/two\\")
        .expect("write temporary sed script");
    let script_path = script.path().to_str().expect("temporary path is UTF-8");

    new_ucmd!()
        .args(&["-f", script_path])
        .fails()
        .code_is(1)
        .stderr_is(format!(
            "sed: {script_path}:3:10: error: unterminated `s' command\n"
        ));
}

#[test]
fn test_empty_text_commands_fail() {
    for command in ["a", "c", "i"] {
        new_ucmd!()
            .args(&["-e", command])
            .fails()
            .code_is(1)
            .stderr_contains("expected \\ after `a', `c' or `i'");
    }
}

#[test]
fn test_addr0_non_posix() {
    // GNU's own wording and location for every misuse of line address 0 is the same generic
    // "invalid usage of line address 0", including under --posix (which disables the whole
    // `0,/regexp/` extension, so even an otherwise-valid second regex address still fails) — and
    // GNU only reports it once the *whole* address construct has been parsed (char 8, right
    // after `0,/foo/`), not the instant it sees the `0` (char 2) — verified against the oracle.
    new_ucmd!()
        .args(&["--posix", "0,/foo/p"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 8: invalid usage of line address 0\n");
}

#[test]
fn test_addr0_second_required() {
    new_ucmd!()
        .args(&["0p"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 2: invalid usage of line address 0\n");
}

#[test]
fn test_addr0_second_re_only() {
    new_ucmd!()
        .args(&["0,4p"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 4: invalid usage of line address 0\n");
}

#[test]
fn test_addr0_step_of_zero_is_still_address_0_misuse() {
    // `0~N` for a real step N is a legitimate GNU extension (every Nth line), but `0~0` names no
    // step at all and is address-0 misuse like any other bare `0` address — verified against the
    // oracle: status 1, char 4 (right after `0~0`).
    new_ucmd!()
        .args(&["0~0p"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 4: invalid usage of line address 0\n");
}

#[test]
fn test_addr0_step_nonzero_is_a_valid_extension() {
    // The counterpart to the above: `0~2` is not address-0 misuse, and picks every even line,
    // verified against the oracle.
    new_ucmd!()
        .args(&["-n", "0~2p"])
        .pipe_in("a\nb\nc\nd\n")
        .succeeds()
        .stdout_is("b\nd\n");
}

#[test]
fn test_step_match_non_posix() {
    // Under --posix, `~` isn't address syntax at all (not even to report it as a disabled
    // extension) — it just falls through and reads as the next command, which isn't a real
    // one — verified against the oracle.
    new_ucmd!()
        .args(&["--posix", "3~2p"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 2: unknown command: `~'\n");
}

#[test]
fn test_step_end_non_posix() {
    new_ucmd!()
        .args(&["--posix", "3,~2p"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 4: ~step is invalid in POSIX mode\n");
}

#[test]
fn test_step_without_number_is_zero() {
    // `N~` and `N,~` select line N alone, like a step of 0.
    for script in ["3~=", "3,~=", "3,~0="] {
        new_ucmd!()
            .args(&["-n", script])
            .pipe_in("q\nr\ns\nt\n")
            .succeeds()
            .stdout_is("3\n");
    }
}

#[test]
fn test_step_match_zero_closes_range() {
    // `3~0` selects line 3 alone, so `c` prints its text there.
    new_ucmd!()
        .args(&["3~0c\\X"])
        .pipe_in("1\n2\n3\n4\n5\n")
        .succeeds()
        .stdout_is("1\n2\nX\n4\n5\n");
}

#[test]
fn test_step_non_numeric() {
    for (script, column) in [("1~/x/p", 6), ("1,~/x/p", 7)] {
        new_ucmd!()
            .args(&[script])
            .fails()
            .code_is(1)
            .stderr_is(format!(
                "sed: -e expression #1, char {column}: ~step can only be specified through numeric values\n"
            ));
    }
}

#[test]
fn test_step_without_number_at_end_of_line() {
    new_ucmd!()
        .args(&["7~"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 2: missing command\n");
}

#[test]
fn test_addr0_step_zero() {
    // A missing ~step counts as 0, so `0~` is address-0 misuse like `0~0`.
    new_ucmd!()
        .args(&["0~p"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 3: invalid usage of line address 0\n");
}

#[test]
fn test_comma_without_second_address() {
    for (script, column) in [("5,", 2), ("5,=", 3), ("5, x", 4)] {
        new_ucmd!()
            .args(&[script])
            .fails()
            .code_is(1)
            .stderr_is(format!(
                "sed: -e expression #1, char {column}: unexpected `,'\n"
            ));
    }
}

// The following test diverse ways in which regexes are matched.
// Search for 'regex\.' to find them in the code.
#[test]
fn test_fancy_regex_is_match_error() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-E", r"/(\.+)+\1b$/p", "input/dots-4k.txt"])
        .fails()
        .code_is(2)
        .stderr_is("sed: <script argument 1>:1:1: 'input/dots-4k.txt':1 error: Error executing regex: Max limit for backtracking count exceeded\n");
}

#[test]
fn test_fancy_regex_find_error() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-E", r"p;s/(\.+)+\1b$/X/", "input/dots-4k.txt"])
        .fails()
        .code_is(2)
        .stderr_is("sed: <script argument 1>:1:3: 'input/dots-4k.txt':1 error: Error executing regex: Max limit for backtracking count exceeded\n");
}

#[test]
fn test_fancy_regex_captures_error() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-E", r"p;s/(\.+)+\1b$/\1/", "input/dots-4k.txt"])
        .fails()
        .code_is(2)
        .stderr_is("sed: <script argument 1>:1:3: 'input/dots-4k.txt':1 error: Error executing regex: Max limit for backtracking count exceeded\n");
}

#[test]
fn test_fancy_regex_captures_iter_error() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-E", r"p;s/(\.+)+\1b$/\1/3", "input/dots-4k.txt"])
        .fails()
        .code_is(2)
        .stderr_is("sed: <script argument 1>:1:3: 'input/dots-4k.txt':1 error: error retrieving RE captures: Error executing regex: Max limit for backtracking count exceeded\n");
}

#[test]
fn test_unterminated_y_command_matches_gnus_wording() {
    // Verified against the oracle: an unterminated `y` command gets its own wording, the same
    // way an unterminated `s` command does, rather than the generic "unterminated transliteration
    // string" `parse_transliteration_bytes` raises internally.
    new_ucmd!()
        .args(&["y/a", LINES1])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 3: unterminated `y' command\n");
}

#[test]
fn test_unterminated_posix_class_in_s_pattern_matches_gnus_wording() {
    // Verified against the oracle: an unclosed POSIX class inside an `s` pattern is reported as
    // the same `` unterminated `s' command `` as any other unterminated regex, not a
    // class-specific message.
    new_ucmd!()
        .args(&["s/[[:alpha/x/", LINES1])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 13: unterminated `s' command\n");
}

#[test]
fn test_write_file_failure() {
    // Status 4 and this bare, unquoted, unprefixed wording, verified against the oracle: a `w`
    // target that can't be opened is the same "couldn't set up a needed file" family as a
    // missing `-f` script file, not a script syntax error and not the generic status-2 a `w`
    // write that starts out fine but later fails would get.
    new_ucmd!()
        .args(&["w /xyzzy/xyzy", LINES1])
        .fails()
        .code_is(4)
        .stderr_is("sed: couldn't open file /xyzzy/xyzy: No such file or directory\n");
}

#[test]
fn test_write_file_to_directory_failure() {
    // A `w` target that names an existing directory, verified against the oracle: same status-4
    // family and message shape as a `w` target whose parent doesn't exist, just a different
    // underlying OS reason ("Is a directory" rather than "No such file or directory").
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("a_directory");
    ucmd.args(&["w a_directory", LINES1])
        .fails()
        .code_is(4)
        .stderr_is("sed: couldn't open file a_directory: Is a directory\n");
}

#[test]
fn test_missing_substitute_re() {
    new_ucmd!()
        .args(&["l;s//foo/", LINES1])
        .fails()
        .code_is(2)
        .stderr_is("sed: <script argument 1>:1:3: 'input/lines1':1 error: no previous regular expression\n");
}

#[test]
fn test_missing_address_re() {
    new_ucmd!()
        .args(&["l\np;//s/foo/bar/", LINES1])
        .fails()
        .code_is(2)
        .stderr_is("sed: <script argument 1>:2:3: 'input/lines1':1 error: no previous regular expression\n");
}

////////////////////////////////////////////////////////////
// issue #143: p with no trailing newline
#[test]
fn test_print_command_adds_newline() {
    new_ucmd!()
        .args(&["-e", "p"])
        .pipe_in("foo")
        .succeeds()
        .stdout_is("foo\nfoo");
}

#[test]
fn test_print_command_multiline_no_newline() {
    new_ucmd!()
        .args(&["-e", "p"])
        .pipe_in("a\nfoo")
        .succeeds()
        .stdout_is("a\na\nfoo\nfoo");
}

// -n p must not add a trailing newline when input has none
#[test]
fn test_print_command_silent_no_newline() {
    new_ucmd!()
        .args(&["-n", "p"])
        .pipe_in("foo")
        .succeeds()
        .stdout_is("foo");
}

// sanity: normal newline-terminated input is unaffected
#[test]
fn test_print_command_with_newline() {
    new_ucmd!()
        .args(&["-e", "p"])
        .pipe_in("foo\n")
        .succeeds()
        .stdout_is("foo\nfoo\n");
}

// issue #254: 2x missing newline
#[test]
fn test_exchange_command_adds_newline() {
    new_ucmd!()
        .args(&["2x"])
        .pipe_in("a\nb\nc\n")
        .succeeds()
        .stdout_is("a\n\nc\n");
}

// issue #306: 1x with no-newline input should output an empty line
#[test]
fn test_exchange_no_newline_outputs_empty_line() {
    new_ucmd!()
        .args(&["1x"])
        .pipe_in("abc")
        .succeeds()
        .stdout_is("\n");
}

// q with no newline input must not drop the trailing newline
#[test]
fn test_quit_no_newline() {
    new_ucmd!()
        .args(&["q"])
        .pipe_in("foo")
        .succeeds()
        .stdout_is("foo\n");
}

// P with single line no newline input
#[test]
fn test_print_first_line_no_newline() {
    new_ucmd!()
        .args(&["-n", "P"])
        .pipe_in("foo")
        .succeeds()
        .stdout_is("foo");
}

#[test]
fn test_expected_newer_version() {
    new_ucmd!()
        .args(&["v4.10"])
        .fails()
        .stderr_is("sed: -e expression #1, char 5: expected newer version of sed\n");
}

#[test]
fn test_invalid_version() {
    new_ucmd!()
        .args(&["v4.a"])
        .fails()
        .stderr_is("sed: -e expression #1, char 4: invalid version of sed\n");
}

#[test]
fn test_valid_version() {
    new_ucmd!().args(&["v4.9"]).succeeds();
}

#[test]
fn test_valid_only_major_version() {
    // v4.0.0
    new_ucmd!().args(&["v4"]).succeeds();
}

#[test]
fn test_invalid_only_major_version() {
    // v999.0.0
    new_ucmd!()
        .args(&["v999"])
        .fails()
        .stderr_is("sed: -e expression #1, char 4: invalid version of sed\n");
}

#[test]
fn test_default_version() {
    // defaults to v4.9.0
    new_ucmd!().args(&["v"]).succeeds();
}

//--posix should reject GNU substitute flags i/I https://github.com/uutils/sed/issues/401
#[test]
fn test_posix_reject_flags() {
    new_ucmd!()
        .args(&["--posix", "s/a/b/i"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 7: unknown option to `s'\n");

    new_ucmd!()
        .args(&["--posix", "s/a/b/m"])
        .fails()
        .code_is(1)
        .stderr_is("sed: -e expression #1, char 7: unknown option to `s'\n");
}

// GNU word-boundary escapes are RE assertions, not the C `\b` (backspace) character
// escape. FB-022/FA-072: `\b`, `\<` and `\>` used to never match.
#[test]
fn test_word_boundary_escape() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&[r"s/\bcat\b/dog/g"])
        .pipe_in("cat catalog cat\n")
        .succeeds()
        .stdout_is("dog catalog dog\n");
}

#[test]
fn test_word_start_end_escapes() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-E", r"s/\<old_name\>/new_name/g"])
        .pipe_in("old_name and old_name2\n")
        .succeeds()
        .stdout_is("new_name and old_name2\n");
}

// Byte mode (the plain `C`/`POSIX` locale) can't run the lookaround `\<`/`\>` need,
// for the same reason it already can't run back-references: fancy_regex requires
// valid UTF-8 text. It must refuse with a clear error, not silently mismatch.
#[test]
fn test_word_start_end_escapes_refuse_in_byte_mode() {
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&["-E", r"s/\<old_name\>/new_name/"])
        .pipe_in("old_name\n")
        .fails()
        .stderr_contains("not supported in byte mode");
}

// FB-023: `c` on a two-address range must delete the whole range and print the
// replacement text exactly once, at the range's last line.
#[test]
fn test_change_command_on_line_range() {
    new_ucmd!()
        .args(&["2,3c X"])
        .pipe_in("alpha\nbeta\ngamma\ndelta\n")
        .succeeds()
        .stdout_is("alpha\nX\ndelta\n");
}

#[test]
fn test_change_command_on_relative_range() {
    new_ucmd!()
        .args(&["2,+1c X"])
        .pipe_in("alpha\nbeta\ngamma\ndelta\n")
        .succeeds()
        .stdout_is("alpha\nX\ndelta\n");
}

// FB-078/FA-077: a bare `l` wraps at the `-l` length (default 70), which is not tied
// to any controlling terminal width (there is none under WASI).
#[test]
fn test_l_command_default_width_is_70() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-n", "l"])
        .pipe_in(format!("{}\n", "a".repeat(80)))
        .succeeds()
        .stdout_is(format!("{}\\\n{}$\n", "a".repeat(69), "a".repeat(11)));
}

#[test]
fn test_l_command_honors_dash_l() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-n", "-l", "10", "l"])
        .pipe_in("abcdefghij\n")
        .succeeds()
        .stdout_is("abcdefghi\\\nj$\n");
}

/// A line length of 0, from `l 0` or `-l 0`, means no wrapping; a length of 1 folds before
/// every character. Verified against the oracle.
#[test]
fn test_l_command_length_zero_does_not_wrap() {
    let long = "a".repeat(100);
    for args in [
        &["-n", "-l", "0", "l"][..],
        &["-n", "l 0"],
        &["-n", "-l", "1", "l 0"],
    ] {
        new_ucmd!()
            .args(args)
            .pipe_in(format!("{long}\n"))
            .succeeds()
            .stdout_is(format!("{long}$\n"));
    }
    for args in [&["-n", "-l", "1", "l"][..], &["-n", "-l", "0", "l 1"]] {
        new_ucmd!()
            .args(args)
            .pipe_in("abc\n")
            .succeeds()
            .stdout_is("\\\na\\\nb\\\nc$\n");
    }
}

// FA-077: `--posix` disables the GNU BRE/ERE extensions `\+`, `\?` and `\|`, so they
// match as literal characters instead of one-or-more/zero-or-one/alternation.
#[test]
fn test_posix_disables_backslash_plus_extension() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["--posix", r"s/a\+/X/"])
        .pipe_in("aaa+\n")
        .succeeds()
        .stdout_is("aaX\n");
}

#[test]
fn test_non_posix_keeps_backslash_plus_extension() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&[r"s/a\+/X/"])
        .pipe_in("aaa+\n")
        .succeeds()
        .stdout_is("X+\n");
}

// FA-069: nested `{` blocks compile through several native-recursive tree walks with no
// explicit stack. GNU sed handles thousands of levels of nesting (it doesn't recurse for
// this at all); a plausible depth must not trap the embedder, and a truly pathological
// depth must fail cleanly instead.
#[test]
fn test_deeply_nested_blocks_compile() {
    let script = format!("{}p{}", "{".repeat(2000), "}".repeat(2000));
    new_ucmd!()
        .args(&[&script])
        .pipe_in("x\n")
        .succeeds()
        .stdout_is("x\nx\n");
}

// `compile_sequence` parses nesting with its own heap frame stack now (not the native
// call stack), so several times the depth GNU sed is known to handle — far beyond what
// any hand-written script would use — compiles and runs cleanly.
#[test]
fn test_very_deeply_nested_blocks_compile() {
    let script = format!("{}p{}", "{".repeat(4_000), "}".repeat(4_000));
    new_ucmd!()
        .args(&[&script])
        .pipe_in("x\n")
        .succeeds()
        .stdout_is("x\nx\n");
}

// Beyond `MAX_BLOCK_NESTING`, compilation refuses cleanly rather than succeeding and
// later overflowing the stack when the compiled command chain is dropped (`Command`'s
// `.next`/`.data` links are still freed by the derived, recursive `Drop` glue).
#[test]
fn test_pathologically_nested_blocks_are_a_compile_error_not_a_crash() {
    let script = format!("{}p{}", "{".repeat(200_000), "}".repeat(200_000));
    new_ucmd!()
        .args(&[&script])
        .fails()
        .stderr_contains("nested too deeply");
}

/// An `r` after a line without a terminator first writes the terminator, even when the file
/// is missing or empty. Verified against the oracle.
#[test]
#[cfg(unix)]
fn test_r_writes_a_missing_terminator_before_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let t2 = dir.path().join("t2");
    let empty = dir.path().join("empty");
    std::fs::write(&t2, b"p\nq\n").unwrap();
    std::fs::write(&empty, b"").unwrap();
    let nope = dir.path().join("nope");
    for (args, input, expected) in [
        (
            vec!["-e".into(), format!("n;r {}", t2.display())],
            &b"x\ny"[..],
            &b"x\ny\np\nq\n"[..],
        ),
        (
            vec!["-e".into(), format!("$r {}", nope.display())],
            b"x\ny",
            b"x\ny\n",
        ),
        (
            vec!["-e".into(), format!("$r {}", empty.display())],
            b"x\ny",
            b"x\ny\n",
        ),
        (
            vec!["-n".into(), format!("$p;$r {}", t2.display())],
            b"x\ny",
            b"y\np\nq\n",
        ),
        (
            vec!["-z".into(), format!("$r {}", t2.display())],
            b"a\0b",
            b"a\0b\0p\nq\n",
        ),
    ] {
        new_ucmd!()
            .args(&args)
            .pipe_in(input.to_vec())
            .succeeds()
            .stdout_is_bytes(expected);
    }
}

// FA-076: GNU's `R` command queues one line from a file per invocation (unlike `r`,
// which queues the whole file), and a missing file behaves as empty, not an error.
#[test]
fn test_r_capital_reads_one_line_per_invocation() -> std::io::Result<()> {
    let temp = NamedTempFile::new()?;
    write!(temp.as_file(), "x\ny\nz\n")?;
    let cmd = format!("R {}", temp.path().display());

    new_ucmd!()
        .args(&["-e", &cmd])
        .pipe_in("a\nb\nc\nd\n")
        .succeeds()
        .stdout_is("a\nx\nb\ny\nc\nz\nd\n");
    Ok(())
}

#[test]
fn test_r_capital_missing_file_is_silently_empty() {
    let cmd = "R /nonexistent/does-not-exist-either";
    new_ucmd!()
        .args(&["-e", cmd])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("a\nb\n");
}

/// All `R` commands that name the same file share one reader of it. A last line without a
/// terminator is appended as it is, and the next output follows it directly. Under `-z`, `R`
/// reads NUL-terminated records. Verified against the oracle.
#[test]
#[cfg(unix)]
fn test_r_capital_shares_one_reader_per_file_and_appends_lines_as_read() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().join("r");
    let ru = dir.path().join("ru");
    let rz = dir.path().join("rz");
    std::fs::write(&r, b"r1\nr2\n").unwrap();
    std::fs::write(&ru, b"r1\nr2").unwrap();
    std::fs::write(&rz, b"r1\0r2\0").unwrap();
    let r_cmd = format!("R {}", r.display());
    new_ucmd!()
        .args(&["-e", &r_cmd, "-e", &r_cmd])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("a\nr1\nr2\nb\n");
    new_ucmd!()
        .arg(format!("R {}", ru.display()))
        .pipe_in("a\nb\nc\n")
        .succeeds()
        .stdout_is("a\nr1\nb\nr2c\n");
    new_ucmd!()
        .args(&["-z", &format!("R {}", rz.display())])
        .pipe_in(b"a\0b\0c\0".to_vec())
        .succeeds()
        .stdout_is_bytes(b"a\0r1\0b\0r2\0c\0");
    new_ucmd!()
        .args(&["-z", &r_cmd])
        .pipe_in(b"a\0b\0".to_vec())
        .succeeds()
        .stdout_is_bytes(b"a\0r1\nr2\nb\0");
}

/// With `-s` or `-i`, `R` reads its file from the start again for each input file, as it
/// was when sed opened it. Verified against the oracle.
#[test]
#[cfg(unix)]
fn test_r_capital_restarts_for_each_separate_input_file() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().join("r");
    let f1 = dir.path().join("f1");
    let f2 = dir.path().join("f2");
    std::fs::write(&r, b"r1\nr2\n").unwrap();
    std::fs::write(&f1, b"a\nb\nc\n").unwrap();
    std::fs::write(&f2, b"p\nq\n").unwrap();
    new_ucmd!()
        .args(&["-s", &format!("R {}", r.display())])
        .arg(&f1)
        .arg(&f2)
        .succeeds()
        .stdout_is("a\nr1\nb\nr2\nc\np\nr1\nq\nr2\n");
    new_ucmd!()
        .args(&["-i", &format!("R {}", f1.display())])
        .arg(&f1)
        .arg(&f2)
        .succeeds();
    assert_eq!(std::fs::read(&f1).unwrap(), b"a\na\nb\nb\nc\nc\n");
    assert_eq!(std::fs::read(&f2).unwrap(), b"p\na\nq\nb\n");
}
