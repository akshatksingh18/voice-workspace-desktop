# Product roadmap (enhancement loop)

The working file for the continuous enhancement loop: the current batch, completed iterations,
rejected ideas and the enhancement backlog. Acceptance gates, live tests and the meeting-notes
phases stay in [todo.md](todo.md); what the app does now and its evidence stay in
[features.md](features.md). Every third iteration is consolidation and polish only.

Standing limits for the loop: work lands on `main` and CI checks it; no release, install,
change to Akshat's installed settings, model download, meeting-notes (G2) code or screen control
without Akshat; local speech only, English only, no Natively code.

## Current iteration

**Iteration 2 (features).** Benchmarks: Wispr Flow Snippets (a spoken cue inserts a saved block)
and Styles (Formal, Casual, Very casual by app category: email, work and personal messaging),
VoiceInk Power Mode (per-app settings with a default), Wispr's bulk dictionary import.

1. **Snippets** on the Dictionary page: a dictation that is only a cue ("my address") writes the
   saved text as is.
2. **Bulk add** Word Replacements by pasting lines such as `cuba ernets -> Kubernetes`.
3. **Restore the original** in History after an edit or a Spoken Correction.
4. **Ctrl+F** focuses History search.

Status: all four built (Rust and bun tests); pushed to `main`, CI pending. Playwright coverage for
Snippets, bulk add and Restore is still to write.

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

- Per-app style (Windows, opt-in): the app in front when dictation stops picks Formal, Casual (no
  final period) or Very casual (also a lowercase start) by category, with Other as the default.

## Rejected ideas

- Silent auto-learning from edits in other apps: the app cannot read text after it pastes, and
  learning without a click breaks the opt-in rule.
