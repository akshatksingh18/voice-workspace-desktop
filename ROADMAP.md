# Product roadmap (enhancement loop)

The working file for the continuous enhancement loop: the current batch, completed iterations,
rejected ideas and the enhancement backlog. Acceptance gates, live tests and the meeting-notes
phases stay in [todo.md](todo.md); what the app does now and its evidence stay in
[features.md](features.md). Every third iteration is consolidation and polish only.

Standing limits for the loop: work lands on `main` and CI checks it; no release, install,
change to Akshat's installed settings, model download, meeting-notes (G2) code or screen control
without Akshat; local speech only, English only, no Natively code.

## Current iteration

**Iteration 4 (features, benchmarked against Wispr Flow).**

1. Snippets inside a sentence: a snippet with a cue of two or more words can be marked to
   expand wherever it is said (Wispr expands snippets inside dictation); one-word cues stay
   whole-dictation only so a common word never fires.
2. Dictionary export and import as one JSON file, merging without duplicates (Wispr's
   dictionary is synced across devices; a file is the local-only equivalent).
3. All time on Status: total words and the day streak (Wispr's Insights show both). History
   keeps no durations, so no words-per-minute figure.
4. Add selected words from a History entry to Custom Words with one click.

Status: built; local checks pass (tsc, eslint, prettier, cargo fmt); Rust compile, Rust tests
and Playwright run on CI after the push.

## Completed iterations

1. **Iteration 1** (`73231575`, CI green: code quality, Rust tests, Playwright): Dictionary page
   with rule editing and a filter; editing History text with Word Replacement suggestions added
   only by a click; Last 7 days usage on Status; a Saved filter in History; Spoken Corrections
   timing in the log. Playwright screenshots checked. Unreleased. On the next release the lab's
   `testing-guide.md` and `test-cases.md` must say Dictionary instead of Advanced → Custom Words.
2. **Iteration 2** (`58f06360`, `99c5c6b7`; CI green: code quality, Rust tests, Playwright and
   the Windows ARM64 build): Snippets; pasting several Word Replacements; "Use the original text
   instead" in History; Ctrl+F; the Style page (Wispr Flow's Styles, Windows, opt-in). Playwright
   screenshots of the Style page and Snippets checked. Unreleased.
3. **Iteration 3** (`633c63bb`, consolidation; CI green: code quality, Playwright): the
   Snippets heading reads "Saved text", text boxes honor a lighter weight, the Excited card fits
   one line, and todo.md has the live check for Snippets and Styles.

## Backlog

- Light cleanup preset grouping filler removal, the final period and spoken layout.
- Selected-text voice edit (needs a local text model: download approval).

- **Phone (Wispr Flow's iPhone keyboard).** Wispr's keyboard now records by itself once Full
  Access is on and its app has the microphone permission (it began by hopping to its app for each
  session), and it transcribes in the cloud. A local-speech iPhone version would be a native app
  plus a keyboard extension with an on-device English model, sideloaded like the other iPhone
  apps; whether a model fits a keyboard's memory limit has to be measured first. A separate
  project and plan, started only once Akshat decides it, after the laptop app passes G1.
- Styles on macOS (the foreground app needs the Accessibility or NSWorkspace route there).
- Website rules by URL rather than tab title (Wispr reads the page address).

## Rejected ideas

- Silent auto-learning from edits in other apps: the app cannot read text after it pastes, and
  learning without a click breaks the opt-in rule.
