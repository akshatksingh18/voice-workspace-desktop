# Product roadmap (enhancement loop)

The working file for the continuous enhancement loop: the current batch, completed iterations,
rejected ideas and the enhancement backlog. Acceptance gates, live tests and the meeting-notes
phases stay in [todo.md](todo.md); what the app does now and its evidence stay in
[features.md](features.md). Every third iteration is consolidation and polish only.

Standing limits for the loop: work lands on `main` and CI checks it; no release, install,
change to Akshat's installed settings, model download, meeting-notes (G2) code or screen control
without Akshat; local speech only, English only, no Natively code.

## Current iteration

**Iteration 5 (features, benchmarked against Wispr Flow's desktop releases to December 2026).**

1. No-sound warning: when the microphone sends nothing but silence for 3 seconds after capture
   starts, the overlay says "No sound from the mic yet" in place of the waveform, and the
   waveform returns once sound arrives (Wispr added this warning in October 2026). It needs the
   overlay to be on, since the overlay is what receives the levels.
2. Custom Words take several words at once, separated by commas, semicolons or line breaks;
   repeats are found ignoring case, as import and History already do.
3. Custom Words get a filter box above 20 words, as Word Replacements have above 8.
4. All time on Status also counts dictations.

Wispr's other recent desktop changes are meeting notes (G2), cloud sync, its own models or
other languages, all outside this loop's limits.

Status: built; local checks pass (tsc, eslint, prettier, cargo fmt, the two new bun tests);
Rust tests and Playwright run on CI after the push.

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
4. **Iteration 4** (`5c844fd5`, `ac7ac490`; CI green: code quality, Rust tests, Playwright):
   Snippets inside a sentence (cues of two or more words), Dictionary export and import, All
   time words and day streak on Status, adding selected History words to Custom Words.
   Playwright screenshots of Status, Dictionary and Snippets checked. Unreleased.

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
