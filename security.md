# Security and privacy review

What the app protects, how, and what is still open. Owner of the app's threat model; `architecture.md`
owns the privacy constraints, `features.md` the user-visible behavior. Review again when a network
call, a Tauri permission, a stored data kind or the release process changes.

## What is protected

Dictation audio and text, History, notes, meetings (transcripts and speaker names), custom words,
snippets and prompts, and AI-provider keys. All of it stays on this computer: speech is recognized
locally, and the only outside connections are downloads the user clicks for and the opt-in AI
cleanup providers (Experimental, off by default, the user's own key). About's Check for updates
asks GitHub for the latest version only when clicked and downloads nothing. On Windows, Microsoft's
WebView2 runtime, which draws the window, also keeps its own connection to Microsoft; the app does
not make it and cannot see what it carries. The v0.13.2 bench run's network log had only the app's
own addresses in it, and turning off WebView2's background networking did not stop the connection.

To fit a paste, the app reads the text around the cursor in the app in front (Windows UI
Automation, the interface screen readers use). Asking makes browsers and other Chromium apps build
their accessibility tree, which can cost them a little memory while they run. A secret typed into
an ordinary text box is not marked as a password, so it can be read like other text; it still stays
in memory on this computer. The switch and the excluded apps are on the Style page.

While a dictation is recorded its audio is also written to the recordings folder, so a crash does
not lose it. That file is deleted when the dictation ends or is cancelled; after a crash it becomes
a normal recording in History at the next start, and History's keep-for setting then applies to it.
A cancelled dictation stays in memory for the 6 seconds its notice offers Undo, and then is dropped.

Threats in scope: a web page or file content reaching the app's web view (script injection), text
leaking into logs or crash reports, a hidden network call, deleted text that can still be read from
disk, a tampered download or release, and another program on the same account. Out of scope: an
attacker who already runs code as the user (they can read the app's files directly).

## Controls in place

| Area      | Control                                                                                                                                                                                                                                                                                                   | Checked by                                        |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
| Network   | Every web address in the source must be on `src-tauri/src/egress_check.rs`'s allowed list with its reason; no analytics or crash-report package; AI cleanup off and keyless by default                                                                                                                    | Rust tests in CI                                  |
| Network   | Local Cleanup's llama.cpp server listens on 127.0.0.1 with a random key per start                                                                                                                                                                                                                         | `local_cleanup_server.rs`                         |
| Downloads | Models, llama.cpp and the cleanup model are checked against published SHA-256 sums before use                                                                                                                                                                                                             | model and pinned-download tests                   |
| Web view  | Content Security Policy: scripts only from the app, no frames, forms, objects or outside connections                                                                                                                                                                                                      | `tauri.conf.json`; v0.13.2 bench run              |
| Web view  | The asset protocol reads only the recordings folder (allowed at start); recording names from the web view must be plain file names                                                                                                                                                                        | `commands/history.rs` test                        |
| Web view  | No HTML from user content is rendered (`dangerouslySetInnerHTML` and `eval` are unused)                                                                                                                                                                                                                   | source search                                     |
| Web view  | Each window holds only the Tauri permissions it uses: the dictation bar may only listen to events; the main window may not reach the settings store, shortcuts or autostart directly and opens only this project's GitHub pages. Reading files is Linux-only and limited to the recordings folder         | `capabilities/`, a Rust test in `egress_check.rs` |
| Files     | Exports go only where the user picks                                                                                                                                                                                                                                                                      | source audit                                      |
| Commands  | A spoken command lists file names (never contents) in the folders on the Commands page, in memory for that command only, never logged. Only document, picture, sound and video kinds open (an allowlist); programs, scripts and all other kinds are only shown in their folder                            | `voice_command/files.rs` tests                    |
| Logs      | Dictated text is `[REDACTED]` in release logs; settings are logged as counts only; cleanup and edit checks log counts                                                                                                                                                                                     | source audit                                      |
| Clipboard | Text the app pastes is excluded from Windows clipboard history and cloud clipboard                                                                                                                                                                                                                        | `paste_tx/windows.rs`                             |
| Deletion  | `notes.db` and `history.db` use SQLite `secure_delete`, and the notes and meetings search index FTS5 `secure-delete`, so deleted text is overwritten. One deleted dictation goes 8 seconds later, after its Undo                                                                                          | `managers/notes.rs`, `managers/history.rs`        |
| Cursor    | Up to about 12 words before and 3 after the cursor are read to fit a paste (on by default; Style page), used for that paste only, never logged or saved, and sent only to the local cleanup server. Password boxes, terminals, password managers and excluded apps are not read                           | `cursor_text.rs` tests                            |
| Cursor    | Correcting the last dictation (on with Spoken Corrections; Advanced page) keeps the last pasted text in memory until the next dictation, uses it for two minutes at most and looks for exactly that text before the cursor, under the same limits. Never logged or saved                                  | `correct_last.rs` tests                           |
| Cursor    | Suggesting corrected words (off by default; Dictionary page) reads the box just pasted into again for up to two minutes, under the same limits. The text is dropped after each look, never logged or saved; only the corrected name and what it replaced are kept in the settings, until the user answers | `learn_fixes.rs` tests                            |
| Cursor    | Using names from the text box (off by default; Dictionary page) reads that box when a dictation starts, under the same limits. The names are kept in memory for that dictation only, never logged or saved                                                                                                | `box_names.rs` tests                              |
| Retention | Keep Meetings, Keep Notes and Empty Trash (notes and meetings; default Keep forever) delete on start and when changed, after a confirmation; pinned notes stay                                                                                                                                            | notes and meetings store tests                    |
| Meaning   | Cleanup and voice-edit answers that change a number, drop a name or flip a "not" are not used (cleanup, unless the speaker took it back or repeated it) or flagged (voice edit); new text written by voice is never pasted without being shown                                                            | `edit_check.rs` tests                             |

## Open findings

| Finding                                                                                | Risk                                                                | Recommendation                                                                                                                                                                                                            |
| -------------------------------------------------------------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| AI-provider keys are stored in plain text in `settings_store.json` (logs redact them)  | Medium if AI cleanup is used; none by default                       | Move keys to Windows Credential Manager / macOS Keychain (needs a new crate, such as `keyring`, approved first)                                                                                                           |
| Releases are not Authenticode-signed                                                   | Windows SmartScreen warns; a swapped zip is not detected by Windows | A code-signing certificate (paid, owner's decision). Until then each release zip has a GitHub build-provenance attestation (`gh attestation verify <zip> --repo akshatksingh18/voice-workspace-desktop`) and SHA-256 sums |
| Updates are manual: Check for updates opens the release page; there is no auto-updater | The user installs each update by hand                               | Tauri's updater needs a new crate and a signing-key secret, both the owner's decision; a signed in-app install would follow from it                                                                                       |
| `notes.db`, `history.db` and recordings are not encrypted at rest                      | Readable by anyone with the disk and no device encryption           | Keep Windows device encryption/BitLocker on; app-level encryption is not planned                                                                                                                                          |
| An AI provider's error reply is logged as received                                     | Low: a provider could echo part of the request                      | Trim provider error bodies before logging                                                                                                                                                                                 |
| A hand-started Local Cleanup server on port 8189 has no key                            | Low: another program on the account could answer on that port       | Lab use only; the app's own server uses a random key                                                                                                                                                                      |
