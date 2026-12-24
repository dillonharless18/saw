# 119. A test's scratch paths are removed when its thread ends

## Context

Bugs ticket 454. Forty-three places in the Rust tests each built their own path under the system temp folder, `std::env::temp_dir().join(format!("saw-…-{pid}-…"))`, and nothing removed it. A day of relay legs running the suites left 36,514 such folders, 33 GB, and macOS clears them only after about three days unused.

## Decision

One crate, `saw-test-folders`, used only as a dev-dependency, gives every test its scratch path: `scratch(label)` returns `saw-test-<pid>-<mark>-<label>` under the temp folder, where the mark is a hash of the asking thread's name (libtest names each test's thread after the test, so two tests sharing a process and a label still get paths of their own), cleared of anything an earlier run left and not yet made. The path is kept in a list held by the thread that asked. When that thread ends the list is dropped and removes every path in it, folder or file, whether the test passed, failed or panicked; libtest runs each test on its own thread and joins it before the process reports, so the removal finishes first. If a path is still there after removing, the process aborts with the path named, so the test fails.

A test in the crate reads every `.rs` file in the workspace and fails if any other names a way to the temp folder (`temp_dir`, `"TMPDIR"`, `"/tmp`, `tempfile`, `NSTemporaryDirectory`). Another runs a test that leaves a path it cannot remove, in a child process, and checks that it fails naming the path.

Considered and not taken: a guard each test holds, removed when it drops. Every helper's signature and call site would change, and a guard made as a temporary (`settings_file_in(&scratch("x"))`) drops at the end of its statement while the test goes on writing at the path, which leaves it behind with no failure.

## Consequences

- A path asked for on a thread the test spawned is removed when that thread ends, not when the test does: ask on the test's own thread.
- A thread or child process the test leaves running that writes at the path after the test's thread has ended puts it back unseen; none does today.
- A test killed from outside (nextest's timeout, a signal) still leaves its path behind; nothing in the process runs then.
- Tests that write under `CARGO_TARGET_TMPDIR` (`target/tmp`) are not covered; that folder goes with the build folder.
