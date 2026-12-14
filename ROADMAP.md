# Product roadmap (enhancement loop)

The working file for the continuous enhancement loop: the current batch, completed iterations,
rejected ideas and the enhancement backlog. Acceptance gates, live tests and the meeting-notes
phases stay in [todo.md](todo.md); what the app does now and its evidence stay in
[features.md](features.md). Every third iteration is consolidation and polish only.

Standing limits for the loop: work lands on `main` and CI checks it; no release, install,
change to Akshat's installed settings, model download, meeting-notes (G2) code or screen control
without Akshat; local speech only, English only, no Natively code.

## Current iteration

**Iteration 19 (features; Wispr Flow's Insights, using Iteration 16's program names).** Built;
local checks pass (Rust does not build on this laptop), CI after the push.

1. Status's _Last 7 days_ adds "Most dictated into: Slack (70 words), …": the top three programs
   by words that week (`UsageStats.top_apps`), case-insensitive, unnamed entries left out.
2. The Playwright stand-in uses one History filter (title, text and program) for listing,
   counting and _Delete shown_, as the backend does; a stale `usage_week` doc comment fixed.
3. Rust test of the ranking and the week window; Playwright checks the line.

Iteration 20 (features) and 21 (consolidation and polish only) follow. The backlog below is mostly blocked on Akshat (download,
macOS, phone, live browser checks); a release and the G4/G5 live check in todo.md would
validate Iterations 4–18 before more features pile up.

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
5. **Iteration 5** (`2001fe29`; CI green: code quality, Rust tests, Playwright; benchmarked
   against Wispr Flow's desktop releases to December 2026): the overlay's no-sound warning
   after 3 seconds of silence (Wispr added one in October 2026), several Custom Words at once
   with repeats found ignoring case, a Custom Words filter above 20 words, and dictations in
   All time. Wispr's other recent desktop changes (meeting notes, cloud sync, its own models,
   other languages) are outside this loop's limits. Unreleased.
6. **Iteration 6** (`b953e029`, consolidation; CI green: code quality, Rust tests, Playwright):
   the Custom Words placeholder fits its box, the Snippets page leaves out "um" and other
   hesitations when comparing cues (as the backend does), and History's add-word and the
   inline two-word rule reuse the shared Custom Words and `cue_can_be_inline` rules.
7. **Iteration 7** (`123823f0`; CI green: code quality, Rust tests, Playwright; Wispr Flow's
   Insights): speaking speed from the recordings still kept, a words-per-day strip for the
   week, and Last 7 days counted by local calendar day. Status screenshot checked. Unreleased.
8. **Iteration 8** (`7f47fa2b`; CI green: code quality, Rust tests, Playwright; Wispr Flow's
   Styles): your own apps and sites put into a kind, checked before the built-in lists, with
   the same name cleaning in Rust and on the page. Style screenshot checked. Unreleased.
9. **Iteration 9** (polish; `38664b71`; CI green: code quality, Playwright): Your own apps and
   sites moved under the switch, each kind lists the apps added to it, and todo.md's live check
   covers own apps and the Status speed and week strip. Style screenshot checked. Unreleased.
10. **Iteration 10** (`7c7f35be`; CI green: code quality, Rust tests, Playwright; Wispr Flow's
    Snippets): `{date}`, `{day}`, `{time}` and `{isodate}` in snippet text are filled with the
    local date and time when written, with a hint under the text box. Unreleased.
11. **Iteration 11** (`353cbbeb`; CI green: code quality, Rust tests, Playwright): History's
    Export writes the entries the page shows (search and Saved filter) to a Markdown file with
    local times. Unreleased.
12. **Iteration 12** (polish; `1f7bfae9`; CI green: code quality, Playwright): snippet wording
    after fields, the duplicate notice names the saved snippet, History Export tooltip, doc
    audit of Iterations 10–11. Unreleased.
13. **Iteration 13** (`b2afc1dc`, `7169b354`; CI green: code quality, Rust tests, Playwright):
    History's _Delete shown_ deletes the entries the page lists (search and Saved filter, saved
    ones included) and their recordings after a dialog naming the count, stopping their
    transcriptions first (benchmark: Wispr Flow's delete-all history). Unreleased.
14. **Iteration 14** (`cc981873`; CI green: code quality, Rust tests, Playwright): the
    Dictionary file also carries Style's own apps and sites (version 2; version 1 files still
    import; names already set keep their kind; at most 50), so one file moves the setup to the
    other laptop. Unreleased.
15. **Iteration 15** (polish; `2a1077b6`; CI green: code quality, Rust tests, Playwright):
    _Delete shown_ deletes only if the count still matches the one its dialog named (a dictation
    arriving meanwhile cancels it with a notice); Style's own apps and sites say they move with
    the Dictionary file; over-long lines in features.md and todo.md rewrapped. Unreleased.
16. **Iteration 16** (`48dbb18d`; CI green: code quality, Rust tests, Playwright): History
    records the program each dictation went into (Windows; executable name only, in a new
    nullable `app_name` column), shows it beside the time, and search, _Delete shown_ and
    Export include it. Unreleased.
17. **Iteration 17** (`1e588f4e`; CI green: code quality, Rust tests, Playwright): History's
    program name opens _Style for …_ to put that program into a kind (browsers point to the
    Style page); the Style switch, `app_style.rs` and features.md no longer say the app name is
    never saved (History keeps the program name, never the title). Unreleased.
18. **Iteration 18** (polish; `fe096dd1`; CI green: code quality, Playwright): _Style for …_
    wording ("Slack counts as:", the Styles-off note), the dialog mounts only when opened, and
    CLAUDE.md's tests line and todo.md's live check cover Iterations 16–17. Unreleased.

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
