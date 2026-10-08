// tallow.process — Process management
//
// Shell execution requires can_execute in agent context.

/// Execute a shell command
fn exec(cmd: String) -> Result<ProcessResult> {
    // native: runs command in default shell
}

/// Execute with arguments
fn exec(cmd: String, args: []String) -> Result<ProcessResult> {
    // native: runs command with arguments
}

/// Command output (matches the runtime struct returned by exec/run)
struct ProcessResult {
    stdout:  String,
    stderr:  String,
    status:  i32,     // process exit status; -1 when killed by a signal
    success: bool,    // status == 0
}

/// Spawn a background process
fn spawn(cmd: String, args: []String) -> Result<ChildProcess> {
    // native: starts process without waiting
}

/// Process handle
struct ChildProcess {
    pid: u32,
}

impl ChildProcess {
    /// Wait for process to finish
    fn wait(self) -> Result<ProcessResult> {
        // native: blocks until process exits
    }

    /// Kill the process
    fn kill(self) -> Result<()> {
        // native: sends SIGKILL
    }

    /// Check if still running
    fn is_running(self) -> bool {
        // native: checks process status
    }
}

/// Exit current process with code
fn exit(code: i32) {
    // native: exits with status code
}

/// Get current process ID
fn pid() -> u32 {
    // native: returns current PID
}
