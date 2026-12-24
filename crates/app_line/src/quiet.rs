//! Starting programs that have no window.

use std::process::Command;

/// Without the black box Windows opens for them otherwise.
#[cfg(windows)]
pub fn without_a_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn without_a_window(_: &mut Command) {}
