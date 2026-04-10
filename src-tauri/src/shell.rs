// Shell — helpers for running command-line tools from a GUI app
// without flashing visible console windows at the user.
//
// Background: on Windows, std::process::Command::new("powershell")
// (or schtasks / reg / sc / any other console program) will allocate
// a brand-new console window for the child process. For a normal CLI
// app that's fine. For a GUI app like ours, it means every PowerShell
// query visibly flashes a window on screen — which makes the app
// look like malware running a background campaign, even though it's
// just reading system info.
//
// The fix is the Windows CREATE_NO_WINDOW creation flag (0x08000000).
// Setting it tells the OS not to allocate a console for the child —
// the command runs completely invisibly in the background, which is
// what a GUI app should always do.
//
// Every place in the codebase that shells out to a console tool
// MUST use hidden_command() instead of std::process::Command::new()
// directly, or the user sees flickering terminals.

use std::process::Command;

/// Create a `Command` for the given program with console-window
/// creation suppressed on Windows. On non-Windows platforms this is
/// equivalent to `Command::new(program)`.
///
/// Marked dead_code on non-Windows because every caller is gated
/// behind `#[cfg(target_os = "windows")]` — the function itself is
/// portable but the Unix code paths don't need window suppression.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
    let mut cmd = Command::new(program);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW = 0x08000000
        // Documented at:
        // https://learn.microsoft.com/en-us/windows/win32/procthread/process-creation-flags
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd
}
