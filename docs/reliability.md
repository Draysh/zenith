# Zenith reliability checks

This checklist follows the original 22 findings. It distinguishes repeatable software tests from checks that require a particular device, desktop or release environment.

## Protect recordings, edits and releases

| ID | Change | Regression check |
|---|---|---|
| 01 | Each recorder generation gets a private staging directory. Cleanup only removes an empty directory. A receipt beside the index records a completed save before filing. Recovery retries only that file with its matching stamp. | Block the destination, leave an unrelated file in staging, restore the destination with a conflicting file, recover twice. The recorder tests also check shutdown and folder changes. |
| 02 | Rescan matches moves by file stamp and bounded content sample. Replacements at the same path receive new IDs, with old rows retained in `replaced_clips`. | Rename, replace, disconnect, change root, introduce equal-size files and ambiguous hard links. Check which clips retain edits. |
| 03 | Schema 4 preserves existing IDs and prevents reuse. Edit writes compare the expected state. Export, move, copy and trash validate the live source. | Migrate v1 and v2, remove and reimport clips, race edits from stale views, replace a file before trash is claimed. |
| 04 | Undo belongs to one persisted batch. Recovery claims expired batches under a write lock. Other notifications leave Undo available. | Open another window during Undo while a notification and scan occur. Restore all four clips. Claim an expired batch twice. |
| 05 | Save, import, move and export publish without replacement. Contested names receive a suffix and callers get the actual path. Cross-volume recorder copies stage on the destination. | Race five writers against a sentinel. Run a real export with an occupied destination and check both files. |
| 06 | The recorder generation owns its original folder, buffer and ordered tracks. Filing compares the track count with the file. | Change the mic and folder while a delayed save is pending. Check the first and next clip separately. |
| 07 | Setup describes display capture and the game-exit grace period. Live status reports the capture target and countdown when known. | Exercise game detection and grace time with the fake recorder. Test real display changes and fallback separately. |
| 08 | Separate voice chat is explicit. Mixed output and unidentified streams have distinct labels. New profiles start with the mic off. Unsupported Windows exclusion silences game audio and reports a warning. | Simulate multiple voice apps, exclusion failure and route recovery. Measure muted and audible test tones. |
| 09 | Release jobs serialize. A failed or ambiguous lookup stops the release. Existing drafts are rechecked. Retry never deletes a release. | Run `tests/release-state.sh` with its local CLI stub for missing, published, draft, malformed, duplicate and failed responses. |
| 10 | Linux trials require the expected version and registered PID. Trial writes use a lock and atomic replacement. The UI checks that it drew a frame and could read the library. | Exercise old windows, failed starts, concurrent starts, PID reuse and successful confirmation with temporary binaries. |

## Interface and operations

| ID | Change | Regression check |
|---|---|---|
| 11 | Diagnostics distinguish an absent recorder from a failed probe. Starting the recorder once and starting at sign-in have separate controls. | Run doctor tests and inspect setup with the daemon stopped. Repeat with actual desktop permissions before release. |
| 12 | Settings and daemon reload validate the destination. A folder picker avoids manual path entry. | Reject relative paths and regular files as folders. Accept spaces. Confirm the daemon retains its previous destination on rejection. |
| 13 | Copy original is explicit and edited clips require confirmation. Export results expire when the edit changes. A stale completion cannot automatically copy the old revision. | Use the actual export panel, undo after completion and assert the result disappears. Copying an old file manually from a system clipboard remains possible. |
| 14 | Details scroll inside a bounded sheet with fixed actions. Audio rows can scroll without consuming the preview. | At 900 × 600, supply 14 long tags and eight tracks. Check the Save bounds, preview height and rendered frames. |
| 15 | Setup keeps navigation and microphone status visible. Compact library and editor layouts prioritize titles, preview and kept time. | Inspect the minimum size and a 1360-pixel editor with a cut. |
| 16 | Metadata commits together. Errors distinguish failed persistence, changed files, local saves and failed recorder reloads. Failed edits can be retried or explicitly discarded. | Abort a metadata write with a database trigger. Verify rollback and stale-edit rejection. Race eight initial database opens. |
| 17 | Keyboard focus and range anchors follow clip IDs. Controls expose more names and values. | Reverse a list during selection, check IDs and exercise range selection. Check platform screen readers separately. |
| 18 | Large lists and the editor feed use background requests. Superseded results are ignored. Grouping runs in batches and formats dates once per day. | Run `--scrolltest` against an isolated populated test directory and compare list, layout, paint, frames and card creation. |
| 19 | Empty-state text has no write side effects. Helper deadlines kill and reap stalled processes. Probe startup errors are retried. Export inputs use local-file protocols. | Stall a local process, run the next job, retry an unchanged clip and check native test logs for binding or assignment errors. |
| 20 | Pull requests run Linux checks. Release builds exercise the installed package. The Windows job runs synthetic install, update and recording checks on a disposable runner. Quit allows an in-progress save to finish. | Run the Linux package test and the Windows workflow. A real Windows desktop recording requires separate opt-in. |
| 21 | A blank custom size disables export. Budgets use decimal MB. Preview and export share the limiter threshold. Short streams receive silence and each exported stream ends at the kept duration. | Check size, final bytes, tones, positive and negative sync offsets, unequal stream lengths and muted tracks. |
| 22 | Both distribution recipes stage the project license, font notices, dependency licenses and runtime inventories. | Compare installed Linux files to the inventory. The Windows smoke check verifies each listed path after installation. Review upstream redistribution terms separately. |

## Second audit regression matrix

| Finding | Safeguard | Regression coverage |
|---|---|---|
| B1 | Schema 4 binds a library to its directory identity. A scanner rechecks before writing. Capture and imports refuse a mismatched root. | Swap a mount for an empty, staging-only or populated placeholder. Reconnect and verify ID, title, notes and mute. Check real manual deletion and a prior destination. |
| B2 | Registration archives a displaced row and assigns fresh identity. A claimed path stays reserved. Trash validates identity and lease at dispatch. | Replace a file before and after the claim. Test two connections, a competing rescan, new export naming and an expired worker. |
| H1 | Confirm copying originals against the live selection and edits. Cards show audio edits. | Use separate editor and library connections. Change an edit during confirmation and inspect the offscreen clipboard before and after approval. |
| H2 | Resolve media by ID when opening, then validate the source. | Give the editor a stale path to a different video. Check the actual player source and exported dimensions. |
| H3 | Compare visible and persisted edits before automatic copy. | Finish during a drag, start before sync settles and change SQLite from another process during rendering. |
| H4 | Keep named inputs separate from the default. Surface a paused input and refresh devices. | Fake missing input, reconnect and disconnect. Test named-device retries in the audio backend. |
| H5 | Keep device probes off the dispatch loop, cancel obsolete requests and distinguish a timeout from a stopped recorder. | Delay two probes while requesting status and a newer configuration. Test startup, stale replies and shutdown. |
| H6 | Validate the requested file on a separate connection. | Block an unrelated probe, open an indexed file and require waveform work to start. Test pending and replaced paths. |
| M1 | Keyboard actions require a visible cursor or selection. | Call the grid key handler after Ctrl deselection and verify remaining selected IDs. |
| M2 | Persist batches and hand off pending deletion on close. Recheck expired claims every 11 seconds. | Close the window while Undo is active with a delayed fake Trash. Check one file delivered and the remaining DB count. Simulate an interrupted lease with a test clock. |
| M3 | Both restart controls commit the focused field and check the save result before launching an update. | Test an invalid path with a launch counter, then discard and retry. |
| M4 | New profiles require acknowledgment before capture. | Test a detected game and a manual request before setup, then acknowledge. Test compact setup with and without permission. |
| M5 | Report waiting, starting and ready separately. Defer Windows audio until recording begins. | Simulate a delayed game window, first segment and monitor transition. Check actual FFmpeg segment readiness with synthetic video. |
| M6 | A single waveform job covers all tracks per media identity and resolution. Superseded queued work is dropped. | Force failure on an eight-track input and count one extraction. Test queued cancellations and cache behavior. |
| M7 | Poll directory timestamps every four seconds, reconcile every minute and index move candidates. | Test idle skips, directory changes, retries, ambiguous links and a full rescan after the deadline. In-place file changes can take up to about a minute to appear. |
| M8 | Compare draft names and digests against both build jobs before signing, then recheck before release. | Run release inventory fixtures with missing, extra, hidden, stale and altered assets, empty installers and valid retries. |
| L1 | Compact setup offers audio review and a fixed summary. The path field preserves both ends and wraps the full text on focus. | Verify the review action reaches the audio choices at 900 × 600. Inspect a long destination and keyboard focus at minimum width. |

## Final audit regression matrix

| ID | Behavior to preserve | Regression coverage |
|---|---|---|
| B1 | Setup and Settings compare both consent and configuration under the same lock. Conflicts reload current values for review. | Qt self-tests cover an untouched stale setup page, a queued mic change after approval and an unrelated stale FPS change. |
| B2 | Turning capture off retires the buffer even if it is switched back on during a save. Saving again is blocked until the next buffer is ready. | Supervisor success, failure and timeout tests. Daemon tests check the next buffer’s timestamp and the startup interval. A synthetic FFmpeg test holds the join while capture stops. |
| B3 | A disconnected root retains its identity when reselected or scanned through a parent. | Simulate empty and populated mount points and a failed settings write. Reconnect and verify ID, title, notes and edit. |
| H1 | Archive installation owns the trial lock through staging, probing, switching and cleanup. An older window must check the installed version again. | Race two installs and retry before and after confirmation. Exercise probe failures and rollback. |
| H2 | A held wheel gesture or trim is saved before leaving. A conflict keeps the editor open. | Qt library tests cover successful and stale saves before navigation. |
| H3 | Shutdown honors the writer’s deadline and allows time for filing. An updater can defer at 60 seconds while the daemon continues. | Exercise signal shutdown, repeated signals, IPC Quit and stuck writers. Check the service unit and the maximum configured buffer. |
| H4 | A failed process snapshot pauses voice-dependent tracks until separation is known. | Mixer fixtures simulate unavailable and recovered snapshots with 440 Hz and 880 Hz tones and check for stale samples. |
| H5 | Recorder tests keep their Windows data under a per-test temporary folder. CI also isolates the test step. | Check the actual ring location and its cleanup, then run installer smoke checks in the original clean runner profile. |
| H6 | Setup uses the incoming quit client. Only acknowledged shutdown or confirmed absence allows replacement. | CLI tests cover absent, OK, refused, unexpected and timed-out responses. Windows smoke uses a locked endpoint and then a normal update. |
| M1 | Changes to game programs and effective waiting policy reach the running recorder. | Exercise adding, renaming and removing games, forcing capture while waiting and returning to automatic mode. |
| M2 | Upgrading an all-renamed library verifies stamps and samples before binding the folder. | Recover verified v3 moves without a manual path change. Reject unrelated replacement media. |
| M3 | Relaunch, installer cleanup and daemon save count toward the smoke verdict. Desktop capture checks count only when explicitly selected. | Run `pwsh -NoProfile -File tests/windows-smoke.ps1` for all 112 verdict combinations and installer checks. |
| M4 | The result card describes the saved file independent of clipboard ownership. | Export a trim, approve Copy original, verify the clipboard and result label separately. |
| M5 | Compact clip details leave the scrollable library available after export. | The 900 × 600 Qt editor self-test checks feed height and the current row after exporting. |
| L1 | The estimate uses the planned audio bitrate to distinguish a mix from video only. | Qt self-test covers all muted, zero gain and an audible track. |
| L2 | The highlighted row uses the current committed title for both display and accessibility. | Rename the open clip and check both names before a database refresh. |
| L3 | Resuming a draft publishes the same notes file used for the manifest. | Release-state fixtures use a local GitHub CLI stub to compare the edited body and reject missing or already published releases. |

On Linux the external signal-based recorder does not support stopping its encoder independently during a save. Zenith reports a pending stop, rejects further saves and retires that process when the outstanding save completes. The startup grace period also shows as Starting. The stdin recorder can stop taking frames while its pending join finishes.

## Fourth audit regression matrix

| Finding | Safeguard | Regression coverage |
|---|---|---|
| B1 | Replan Windows audio when the process list changes. Drop obsolete buffered audio, including a change during a device read. | Recorder audio tests start a recognized app between healthy scans and during a read. |
| B2 | Only forget absent clips within the scanned library. | Rescan a second root after a rename, reopen the database, and verify ID, notes and mute in the first root. |
| B3 | Verify all registered ancestors of the final destination. Keep the staged recording and retry when the drive returns. | Daemon IPC, recovery and import tests swap a nested directory for a writable stand-in. |
| H1 | Record file identity and a bounded sample before publishing. Revalidate output and edit at copy or drag time. | Core tests remove and replace numbered exports. The Qt suite checks Copy again and preserves a different clipboard selection on failure. |
| H2 | Reconcile occupied destinations and archive unresolved source metadata. | Replace an existing path, then repeat ambiguous hard-link scans and verify the archived edit. |
| H3 | Merge edits to independent fields, reject conflicting updates, and keep renames consistent with the details transaction. | Library tests use separate connections and failed writes. Qt saves a stale details form. |
| H4 | Write a save's pieces down before joining them, apart from the live buffer in memory, and check space first. | Delay a real synthetic FFmpeg join. Verify that its pieces stay as they were, the buffer in memory is bounded, and the saved duration. Simulate low disk space. |
| H5 | Verify every rollback backup and restoration before retiring the journal or runtime. | Remove either backup, fail a restore, and retry. Malformed trial records require repair. |
| H6 | Write a recovery journal before the first program replacement. Wait for in-progress commits when exiting. | Child processes exit at six switch boundaries. Restart checks the installed pair. |
| H7 | Migrate the known old Linux unit, preserve overrides and require a successful quit before restarting an active service. | Installer tests cover stock and customized units, a busy recorder and service command order. |
| H8 | At confirmed uninstall, require the Windows quit client to succeed before cleanup. | PowerShell checks the guard. The disposable VM smoke test holds the endpoint open and checks that uninstall retains the buffer. |
| M1 | Commit focused input before flushing Settings. | Qt tests cover valid and invalid input, restart, leaving the page and closing the window. |
| M2 | End wheel groups before subsequent gestures and reject obsolete releases. | Qt tests exercise two sliders, mute, sync, trim, the timeout and Undo. |
| M3 | Serialize manual Linux installs with the updater and retire stale trial state after replacement. | Start a trial, reinstall a different version and perform another in-app update. |
| M4 | Windows command-line update launches the verified installer while the offer is live and reports launch status. | Qt tests use a successful launcher, a failed launcher and a Linux handoff. |
| M5 | Offer explicit recovery for a matching file with a changed timestamp and no new work. | Library and Qt tests cover timestamp changes, same-size replacements, stale requests and original-copy review. |
| M6 | Include the track in each mute and unmute action. | Inspect eight distinct Qt accessible names and check the changed action after a toggle. |
| L1 | Fail the release test explicitly on forbidden workflow text. | Test an inert negative fixture before checking the actual workflow. |

## Run the Linux checks

Use a machine with the dependencies in the README, FFmpeg with libx264, ffprobe, the sqlite3 CLI and a working local socket directory. The UI tests create temporary profiles with synthetic media. The package check substitutes a local systemctl stub and installs twice into a temporary home.

```sh
cargo clippy --locked --workspace --all-targets -- -D warnings
ZENITH_REQUIRE_FFMPEG=1 cargo test --locked --workspace --no-fail-fast
cargo build --locked -p zenith
sh tests/ui.sh "${CARGO_TARGET_DIR:-target}/debug/zenith-clips"
sh tests/release-state.sh
sh tests/release-inventory.sh
out=$(mktemp -d)
ZENITH_RELEASE_OUT="$out" ./dist/release/build-linux.sh
sh tests/package-linux.sh "$out"/*.tar.gz
```

## Forma release checks

Run the optimized build with the same lockfile that will be packaged. For the graphics test, use a private X display with OpenGL or a quiet desktop. The test compiles a temporary Qt 6 plugin, generates a nine-second clip, pauses at four seconds, discards the scene graph and verifies the playhead after the window returns. A timeout is a failure, including when a display cannot invalidate the scene graph.

```sh
cargo build --locked --release --workspace
app="${CARGO_TARGET_DIR:-target}/release/zenith-clips"
sh tests/virtual-rows.sh
sh tests/ui.sh "$app"
sh tests/ui.sh "$app" --forma-editor
sh tests/ui.sh "$app" --forma-editor --forma-still
sh tests/ui.sh "$app" --forma-track
sh tests/graphics-recovery.sh "$app"
ZENITH_REQUIRE_FFMPEG=1 cargo test --locked -p zenith-core --features bundled-sqlite
cargo audit --file Cargo.lock
```

For upgrade testing, verify the previous Linux package signature first and use a trusted candidate archive with a higher version. Set `ZENITH_PREVIOUS` and `ZENITH_CANDIDATE` to their absolute paths. The test runs both applications and the installer in a temporary home. Use a short writable `TMPDIR` outside any directory named `target`. It generates its own clips unless `ZENITH_MIGRATION_CLIPS` points to a folder containing three three-track MP4 files of at least five seconds each. It copies those files before indexing.

```sh
cargo test --locked -p zenith-core --test portable_migration -- --ignored --nocapture
```

On a disposable Windows machine, follow the installer smoke test with `tests/windows-forma.ps1` using the installed application directory and a temporary work directory. Check actual video output and hardware capture separately. The automated UI check uses software rendering.

## Remaining platform checks

- Use a fresh Windows VM for `dist/windows/smoke.ps1 -DisposableVM`. It installs and updates the app and attempts a blocked uninstall. It defaults to generated pictures and tones. The Windows job uses this mode. Check a normal uninstall separately after the save finishes. Test `--update` with a signed upgrade and confirm the installed version after setup exits.
- In a controlled desktop session, verify display changes, focus changes, game exit, mic input, two voice apps and fallback with a visible test marker. Check the resulting file against the status text. Display capture can include other windows. An unrecognized voice application can remain in game sound.
- Run a long save during a Windows update alongside an unrelated encoder. Confirm upgrade deferral on failure. Repeat collision and recovery tests on separate volumes, including an exhausted destination and abrupt power loss.
- Review keyboard-only use, screen reader announcements, scaling and the compact layout with a first-time user. Listen to the hardware audio output and compare the rendered file.
- Review the signed packages and their licenses before distributing them. CI checks the contents and release state. It cannot establish license compliance.

## Data recovery boundaries

A file stamp and sample are evidence of continuity. They cannot reconstruct a file's history before its first indexed stamp. Existing one-to-three-track labels may come from older guesses. Unacknowledged or changed files in hidden staging are left untouched. If automatic recovery cannot file one, check the daemon log and inspect the file after stopping the recorder.

When a clip shows **Review edits**, open its details before making new edits. Confirm that it is the same recording before restoring previous edits and details. Check all cuts and muted tracks before sharing. Ambiguous hard links keep their earlier metadata in the recovery archive for manual review. Work from a copy of the database with the original media available.

Clipboard file URLs refer to paths. If an export changes after a successful copy, re-export before pasting. Zenith can reject a stale result at the next share action, but it cannot recall a file already handed to another application.
