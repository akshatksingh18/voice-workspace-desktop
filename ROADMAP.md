# Product roadmap (enhancement loop)

The working file for the continuous enhancement loop: the current batch, completed iterations,
rejected ideas and the enhancement backlog. Acceptance gates, live tests and the meeting-notes
phases stay in [todo.md](todo.md); what the app does now and its evidence stay in
[features.md](features.md). Every third iteration is consolidation and polish only.

Standing limits for the loop: work lands on `main` and CI checks it; no release, install,
change to Akshat's installed settings, model download, meeting-notes (G2) code or screen control
without Akshat; local speech only, English only, no Natively code.

## Current iteration

**Iteration 1 (features).** Benchmarks: Wispr Flow (opt-in auto-learned dictionary, editable
entries, a Dictionary page of its own), VoiceInk (per-app Power Modes with a default mode),
Superwhisper and MacWhisper (history and file focus; an intrusive overlay is a common complaint).

1. A **Dictionary** page in the sidebar for Custom Words and Word Replacements (out of Advanced),
   with editing a rule in place and a filter once the list grows.
2. **Learn from fixes:** edit a History entry's text; each changed word or short phrase is offered
   as a one-click Word Replacement. Nothing is learned without the click.
3. **This week** on the Status panel: dictations, words and minutes saved against typing.
4. A **Saved** filter in History.
5. **Spoken Corrections timing** in the log, for its latency check.

Status: all five built with tests; pushed to `main`, CI pending. On the next release the lab's
`testing-guide.md` and `test-cases.md` must say Dictionary instead of Advanced → Custom Words.

## Completed iterations

None yet.

## Backlog

- Per-app style: formatting profile by foreground app (technical formatting and no final period
  in editors and terminals), opt-in, with a default profile.
- Light cleanup preset grouping filler removal, the final period and spoken layout.
- Selected-text voice edit (needs a local text model: download approval).
- Snippets: a spoken trigger that pastes a saved block of text.

## Rejected ideas

- Silent auto-learning from edits in other apps: the app cannot read text after it pastes, and
  learning without a click breaks the opt-in rule.
