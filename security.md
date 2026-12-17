# Security and privacy review

What the app protects, how, and what is still open. Owner of the app's threat model; `architecture.md`
owns the privacy constraints, `features.md` the user-visible behavior. Review again when a network
call, a Tauri permission, a stored data kind or the release process changes.

## What is protected

Dictation audio and text, History, notes, meetings (transcripts and speaker names), custom words,
snippets and prompts, and AI-provider keys. All of it stays on this computer: speech is recognized
locally, and the only outside connections are downloads the user clicks for and the opt-in AI
cleanup providers (Experimental, off by default, the user's own key). About's Check for updates
asks GitHub for the latest version only when clicked and downloads nothing.

Threats in scope: a web page or file content reaching the app's web view (script injection), text
leaking into logs or crash reports, a hidden network call, deleted text that can still be read from
disk, a tampered download or release, and another program on the same account. Out of scope: an
attacker who already runs code as the user (they can read the app's files directly).

## Controls in place

| Area      | Control                                                                                                                                                                                | Checked by                                 |
| --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------ |
| Network   | Every web address in the source must be on `src-tauri/src/egress_check.rs`'s allowed list with its reason; no analytics or crash-report package; AI cleanup off and keyless by default | Rust tests in CI                           |
| Network   | Local Cleanup's llama.cpp server listens on 127.0.0.1 with a random key per start                                                                                                      | `local_cleanup_server.rs`                  |
| Downloads | Models, llama.cpp and the cleanup model are checked against published SHA-256 sums before use                                                                                          | model and pinned-download tests            |
| Web view  | Content Security Policy: scripts only from the app, no frames, forms, objects or outside connections                                                                                   | `tauri.conf.json`                          |
| Web view  | The asset protocol reads only the recordings folder (allowed at start); recording names from the web view must be plain file names                                                     | `commands/history.rs` test                 |
| Web view  | No HTML from user content is rendered (`dangerouslySetInnerHTML` and `eval` are unused)                                                                                                | source search                              |
| Files     | The fs plugin may read only the app's data folder; exports go only where the user picks                                                                                                | `capabilities/default.json`                |
| Logs      | Dictated text is `[REDACTED]` in release logs; settings are logged as counts only; cleanup and edit checks log counts                                                                  | source audit                               |
| Clipboard | Text the app pastes is excluded from Windows clipboard history and cloud clipboard                                                                                                     | `paste_tx/windows.rs`                      |
| Deletion  | `notes.db` and `history.db` use SQLite `secure_delete`, so deleted text is overwritten                                                                                                 | `managers/notes.rs`, `managers/history.rs` |
| Retention | Keep Meetings, Keep Notes and Empty Notes Trash (default Keep forever) delete on start and when changed, after a confirmation                                                          | notes and meetings store tests             |
| Meaning   | Cleanup and voice-edit answers that change a number, drop a name or flip a "not" are not used (cleanup) or flagged (voice edit)                                                        | `edit_check.rs` tests                      |

## Open findings

| Finding                                                                                | Risk                                                                | Recommendation                                                                                                                                                                                                            |
| -------------------------------------------------------------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| AI-provider keys are stored in plain text in `settings_store.json` (logs redact them)  | Medium if AI cleanup is used; none by default                       | Move keys to Windows Credential Manager / macOS Keychain (needs a new crate, such as `keyring`, approved first)                                                                                                           |
| Releases are not Authenticode-signed                                                   | Windows SmartScreen warns; a swapped zip is not detected by Windows | A code-signing certificate (paid, owner's decision). Until then each release zip has a GitHub build-provenance attestation (`gh attestation verify <zip> --repo akshatksingh18/voice-workspace-desktop`) and SHA-256 sums |
| Updates are manual: Check for updates opens the release page; there is no auto-updater | The user installs each update by hand                               | Tauri's updater needs a new crate and a signing-key secret, both the owner's decision; a signed in-app install would follow from it                                                                                       |
| `notes.db`, `history.db` and recordings are not encrypted at rest                      | Readable by anyone with the disk and no device encryption           | Keep Windows device encryption/BitLocker on; app-level encryption is not planned                                                                                                                                          |
| An AI provider's error reply is logged as received                                     | Low: a provider could echo part of the request                      | Trim provider error bodies before logging                                                                                                                                                                                 |
| A hand-started Local Cleanup server on port 8189 has no key                            | Low: another program on the account could answer on that port       | Lab use only; the app's own server uses a random key                                                                                                                                                                      |
| The CSP and narrowed asset scope are new                                               | A missed source would break a screen, not leak data                 | Verify every screen and History playback in a CI build before release                                                                                                                                                     |
