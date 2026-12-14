# Product roadmap (enhancement loop)

The working file for the continuous enhancement loop: the current batch, completed iterations,
rejected ideas and the enhancement backlog. Acceptance gates, live tests and the meeting-notes
phases stay in [todo.md](todo.md); what the app does now and its evidence stay in
[features.md](features.md). Every third iteration is consolidation and polish only.

Standing limits for the loop: work lands on `main` and CI checks it; no release, install,
change to Akshat's installed settings, model download, meeting-notes (G2) code or screen control
without Akshat; local speech only, English only, no Natively code.

## Current iteration

**Iteration 2 (features).** Akshat asked for the app to work mainly the way Wispr Flow does,
laptop first and the phone later. Benchmarks: Wispr Flow Snippets (a spoken cue inserts a saved
block) and Styles (Formal, Casual, Very casual and Excited for personal messages, work messages,
email and other apps), VoiceInk Power Mode (per-app settings with a default), Wispr's bulk
dictionary import.

1. **Snippets** on the Dictionary page: a dictation that is only a cue ("my address") writes the
   saved text as is.
2. **Paste several** Word Replacements as `cuba ernets -> Kubernetes` lines.
3. **Use the original text instead** in History after an edit, a Spoken Correction or a style.
4. **Ctrl+F** focuses History search.
5. **Style page** (Windows, opt-in): the app in front picks the style for its kind.

Status: items 1–4 are on `main` (`58f06360`, CI green); item 5 and the Playwright tests for all
five are built and pushed, with CI pending.

## Completed iterations

1. **Iteration 1** (`73231575`, CI green: code quality, Rust tests, Playwright): Dictionary page
   with rule editing and a filter; editing History text with Word Replacement suggestions added
   only by a click; Last 7 days usage on Status; a Saved filter in History; Spoken Corrections
   timing in the log. Playwright screenshots checked. Unreleased. On the next release the lab's
   `testing-guide.md` and `test-cases.md` must say Dictionary instead of Advanced → Custom Words.

## Backlog

- Light cleanup preset grouping filler removal, the final period and spoken layout.
- Selected-text voice edit (needs a local text model: download approval).
- Snippets that expand inside a longer dictation (Wispr does this); whole-dictation cues come
  first because a cue phrase inside ordinary speech would fire by accident.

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
