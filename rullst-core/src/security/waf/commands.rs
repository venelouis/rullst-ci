//! The commands of the shell signatures: a name behind a metacharacter.

use super::detect::{is_word_byte, run_end, skip_spaces};
use super::first_byte::FirstByteIndex;

/// Commands an injected shell fragment typically runs.
pub(super) const SHELL_COMMANDS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "cat",
    "ls",
    "id",
    "whoami",
    "curl",
    "wget",
    "nc",
    "ncat",
    "ping",
    "rm",
    "python",
    "perl",
    "php",
    "powershell",
    "cmd",
];

/// Bytes that may end a command name.
pub(super) const COMMAND_END: &[u8] = b" ;|&`)<>$'\"";

static SHELL_COMMAND_INDEX: FirstByteIndex = FirstByteIndex::of(SHELL_COMMANDS);

/// A command name, optionally behind a path such as `/bin/`, starting at
/// `at` after a shell metacharacter.
pub(super) fn runs_command(text: &[u8], at: usize) -> bool {
    let start = skip_spaces(text, at);
    let Some(token) = text.get(start..) else {
        return false;
    };
    let token_length = token
        .iter()
        .take_while(|byte| is_word_byte(**byte) || matches!(byte, b'/' | b'.' | b'-'))
        .count();
    // Nor does a command start with another byte.
    if token_length == 0 {
        return false;
    }
    let name = token[..token_length]
        .iter()
        .rposition(|byte| *byte == b'/')
        .map_or(start, |slash| start + slash + 1);
    let Some(&first) = text.get(name) else {
        return false;
    };
    SHELL_COMMAND_INDEX.starting_with(first).any(|command| {
        if !text[name..].starts_with(command.as_bytes()) {
            return false;
        }
        let end = run_end(text, name + command.len(), |byte| byte.is_ascii_digit());
        text.get(end).is_none_or(|byte| COMMAND_END.contains(byte))
    })
}
