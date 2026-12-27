# Product roadmap (enhancement loop)

The working file for the continuous enhancement loop: the current batch, completed iterations,
rejected ideas and the enhancement backlog. Acceptance gates, live tests and the meeting-notes
phases stay in [todo.md](todo.md); what the app does now and its evidence stay in
[features.md](features.md). Every third iteration is consolidation and polish only.

Standing limits for the loop: work lands on `main` and CI checks it; no release, install,
change to Akshat's installed settings or screen control without Akshat (model downloads and local
testing are approved; models stay out of Git); local speech only, English only, no Natively code.
Akshat approved meeting-transcript (G2) code alongside G1 in December 2026. Any new screen or
page gets a mockup and Akshat's pick before it is built, and a crate that is not already in
`Cargo.lock` needs his OK. **Batch each run:** build several items, commit each with its tests and
docs, and push once at the end of the run so CI checks them together; only a fix for a broken
`main` goes alone.

**Priority (Akshat, December 2026): accuracy and everyday text quality first** (recognition,
sentence punctuation, spoken corrections and small daily-use fixes); interface work comes second.
**Every iteration's audit starts with market research:** refresh the parts of
[market-research.md](market-research.md) the batch touches (Wispr Flow's changelog and user
discussions, competitors, their architecture, new local models), then pick the batch from it.

## Current iteration

**Continuous loop (Akshat, December 2026), from Iteration 104.** Each round tests the current
version, refreshes the market research, builds five or more features together, tests them and
releases when all of it passes. Akshat asked for this to run on the agent's own judgment, so a
round may pick designs, release, and restart or update the installed app while it is idle; the
other limits above stay.

**Gap-closing and live-meeting batch (Akshat, December 2026), from Iteration 89.** Iterations
89 and 90 are features, 91 polish, and so on. Close the Wispr Flow gaps and build live meeting
transcripts together, in this order within each run:

1. **Live meeting transcripts** ([plans/meeting-notes.md](plans/meeting-notes.md)): the block
   engine and the `meetings`/`blocks` tables with search; Windows system-audio capture beside the
   microphone (cpal's WASAPI loopback; cpal is already in `Cargo.lock`) on one session timebase
   with level meters; live transcription of both sources into "You"/"Others" blocks; then the
   Meetings page (mockup first). Diarization after that, from a lab comparison on synthetic
   multi-voice calls (Sortformer won; the lab's performance.md).
2. **Cleanup on by default, ready to flip:** a Light preset (filler removal, final period, spoken
   layout, Local Cleanup when downloaded) beside Raw; the default changes only after Akshat's
   live test.
3. **Selected-text voice edit:** a lab comparison of small local instruction models on synthetic
   edit commands (the cleanup model cannot follow instructions), then a separate shortcut that
   reads the selection, previews the change and replaces it with undo (mockup first).
4. **Mac:** a macOS build in CI (public repository, unsigned), then Styles' foreground app on
   macOS. Physical Mac tests stay deferred.
5. **Style by tone:** rejected after the lab's meaning check (Iteration 98): Granite changed or
   padded about one dictation in ten, so Styles stay rule-based.

Not in this batch: other languages (English only stays Akshat's decision) and the iPhone app (its
own project).

**Where the batch stands (Iteration 99):** items 1 (the Meetings page, live transcripts and
speakers in system audio, with the speaker model downloaded from the start card), 2, 3 and 4 are
built (Completed iterations 89–96; features.md). Item 3, the voice edit, follows Akshat's mockup
A (the change marked inline, Enter replaces, Esc keeps the original) and sits in Advanced →
Experimental until he tests it live. Iteration 97 was polish; Iteration 98 closed item 5 as
rejected. All of it shipped in v0.13.0 (`5ef52fdf`). Iteration 99 fixed the echo the v0.13.0
meeting check found (passed on speakers), released in v0.13.1 (`e563bfcc`), installed on the
ARM64 laptop. Iteration 100 closed Akshat's gap list (safeguards, privacy, security review,
release provenance), released in v0.13.2 and installed on the ARM64 laptop. Iteration 101 tested
that release and fixed the two problems it found, released in v0.13.3 and installed there.
Iteration 102, the first catch-up item, fits a paste to the text at the cursor,
released in v0.14.0 and installed there. Iteration 103, the second, suggests names corrected in
other apps, and Iteration 104 is the everyday-reliability batch; both released in v0.15.0
(`720e52fd`) and installed there. Iterations 105 and 106 were released in v0.16.0
(`4d7c78a3`) and installed there. Iteration 107 was released in v0.17.0 (`ed42e659`) and
Iteration 108 in v0.18.0 (`0a58543d`), both installed there. Iterations 109
and 110 were released in v0.20.0 (`2866f2cc`) and installed there; v0.19.0 was built but never
published. Iterations 111 and 112 were released in v0.21.0 (`c79e01d3`) and installed there.
Iterations 113 to 115 were released in v0.22.0 (`f2db71c0`) and installed there. Iteration 116
was released in v0.23.0 (`7a4746d5`) and installed there. Iterations 117 and 118
were released in v0.24.0 (`f33354c8`) and installed there. Iteration 119
was released in v0.25.0 (`551a3de9`) and installed there. Iteration 120 was released in
v0.26.0 (`bf3e7d3b`) and installed there. Iteration 121 was released in v0.27.0
(`b6ead574`) and installed there. Iteration 122 was released in v0.28.0 (`26e962ae`) and
installed there. Iteration 123 was released in v0.29.0 (`ca1be74e`) and installed there.
Iteration 124 was released in v0.30.0 (`c4efdb9e`) and installed there. Iteration 125 was
released in v0.31.0 (`d781ad70`) and installed there. Iteration 126, a restarted thought said in
other words, comes from a live dictation where the abandoned start stayed; it was released in
v0.32.0 (`5d69f1d1`) and installed there. Iterations 127 (misses from the first
spoken pass of the acceptance sentences), 128 (edge cases) and 129 (spoken commands) were released
in v0.33.0 (`d5b07273`) and installed there.
Iterations 130 to 136 (more spoken commands, "Hey Bhoji", the engine for questions about the screen, and no sound lost on a busy
computer) were released in v0.34.0 (`84a9e314`) and installed there.
Iterations 137 and 138 (questions about the screen, the notch) were released in v0.35.0 (`628dd49c`) and installed there.
Iteration 139 (faster screen answers) was released in v0.36.0 (`6865f4f6`) and installed there.
Iteration 140 (the step-by-step helper) was released in v0.37.0 (`fabd424a`) and installed there.
Iteration 141 (the helper in more windows, and hearing a voice over other sound in the room) was released in v0.38.0 (`b28334e0`) and installed there.
Iteration 142 (thoughts broken off anywhere in a sentence, and the notch's lighter look at what plays) was released in v0.39.0 (`667d564a`) and installed there.
Iteration 143 (text rules checked on two million everyday sentences) was released in v0.40.0 (`f4115bf3`) and installed there.
Waiting on Akshat: his first live meeting test and voice edit test.

**Candidates for the next batch** (market-research.md, December looks): a hint to use a
wired microphone after a dictation over Bluetooth; British spelling; correcting before the paste; a
marked-up screenshot sent with the words; a headset's
Play/Pause key as the shortcut (Windows sends no release for it, so it needs a headset to test). Later: a model for each shortcut. Opus files
in _Transcribe a file_ need a decoder that is not in `Cargo.lock`, so they need Akshat's OK.

## Completed iterations

1. **Iteration 1** (`73231575`, CI green: code quality, Rust tests, Playwright): Dictionary page
   with rule editing and a filter; editing History text with Word Replacement suggestions added
   only by a click; Last 7 days usage on Status; a Saved filter in History; Spoken Corrections
   timing in the log. Playwright screenshots checked. In v0.13.0. On the next release the lab's
   `testing-guide.md` and `test-cases.md` must say Dictionary instead of Advanced → Custom Words.
2. **Iteration 2** (`58f06360`, `99c5c6b7`; CI green: code quality, Rust tests, Playwright and
   the Windows ARM64 build): Snippets; pasting several Word Replacements; "Use the original text
   instead" in History; Ctrl+F; the Style page (Wispr Flow's Styles, Windows, opt-in). Playwright
   screenshots of the Style page and Snippets checked. In v0.13.0.
3. **Iteration 3** (`633c63bb`, consolidation; CI green: code quality, Playwright): the
   Snippets heading reads "Saved text", text boxes honor a lighter weight, the Excited card fits
   one line, and todo.md has the live check for Snippets and Styles.
4. **Iteration 4** (`5c844fd5`, `ac7ac490`; CI green: code quality, Rust tests, Playwright):
   Snippets inside a sentence (cues of two or more words), Dictionary export and import, All
   time words and day streak on Status, adding selected History words to Custom Words.
   Playwright screenshots of Status, Dictionary and Snippets checked. In v0.13.0.
5. **Iteration 5** (`2001fe29`; CI green: code quality, Rust tests, Playwright; benchmarked
   against Wispr Flow's desktop releases to December 2026): the overlay's no-sound warning
   after 3 seconds of silence (Wispr added one in October 2026), several Custom Words at once
   with repeats found ignoring case, a Custom Words filter above 20 words, and dictations in
   All time. Wispr's other recent desktop changes (meeting notes, cloud sync, its own models,
   other languages) are outside this loop's limits. In v0.13.0.
6. **Iteration 6** (`b953e029`, consolidation; CI green: code quality, Rust tests, Playwright):
   the Custom Words placeholder fits its box, the Snippets page leaves out "um" and other
   hesitations when comparing cues (as the backend does), and History's add-word and the
   inline two-word rule reuse the shared Custom Words and `cue_can_be_inline` rules.
7. **Iteration 7** (`123823f0`; CI green: code quality, Rust tests, Playwright; Wispr Flow's
   Insights): speaking speed from the recordings still kept, a words-per-day strip for the
   week, and Last 7 days counted by local calendar day. Status screenshot checked. In v0.13.0.
8. **Iteration 8** (`7f47fa2b`; CI green: code quality, Rust tests, Playwright; Wispr Flow's
   Styles): your own apps and sites put into a kind, checked before the built-in lists, with
   the same name cleaning in Rust and on the page. Style screenshot checked. In v0.13.0.
9. **Iteration 9** (polish; `38664b71`; CI green: code quality, Playwright): Your own apps and
   sites moved under the switch, each kind lists the apps added to it, and todo.md's live check
   covers own apps and the Status speed and week strip. Style screenshot checked. In v0.13.0.
10. **Iteration 10** (`7c7f35be`; CI green: code quality, Rust tests, Playwright; Wispr Flow's
    Snippets): `{date}`, `{day}`, `{time}` and `{isodate}` in snippet text are filled with the
    local date and time when written, with a hint under the text box. In v0.13.0.
11. **Iteration 11** (`353cbbeb`; CI green: code quality, Rust tests, Playwright): History's
    Export writes the entries the page shows (search and Saved filter) to a Markdown file with
    local times. In v0.13.0.
12. **Iteration 12** (polish; `1f7bfae9`; CI green: code quality, Playwright): snippet wording
    after fields, the duplicate notice names the saved snippet, History Export tooltip, doc
    audit of Iterations 10–11. In v0.13.0.
13. **Iteration 13** (`b2afc1dc`, `7169b354`; CI green: code quality, Rust tests, Playwright):
    History's _Delete shown_ deletes the entries the page lists (search and Saved filter, saved
    ones included) and their recordings after a dialog naming the count, stopping their
    transcriptions first (benchmark: Wispr Flow's delete-all history). In v0.13.0.
14. **Iteration 14** (`cc981873`; CI green: code quality, Rust tests, Playwright): the
    Dictionary file also carries Style's own apps and sites (version 2; version 1 files still
    import; names already set keep their kind; at most 50), so one file moves the setup to the
    other laptop. In v0.13.0.
15. **Iteration 15** (polish; `2a1077b6`; CI green: code quality, Rust tests, Playwright):
    _Delete shown_ deletes only if the count still matches the one its dialog named (a dictation
    arriving meanwhile cancels it with a notice); Style's own apps and sites say they move with
    the Dictionary file; over-long lines in features.md and todo.md rewrapped. In v0.13.0.
16. **Iteration 16** (`48dbb18d`; CI green: code quality, Rust tests, Playwright): History
    records the program each dictation went into (Windows; executable name only, in a new
    nullable `app_name` column), shows it beside the time, and search, _Delete shown_ and
    Export include it. In v0.13.0.
17. **Iteration 17** (`1e588f4e`; CI green: code quality, Rust tests, Playwright): History's
    program name opens _Style for …_ to put that program into a kind (browsers point to the
    Style page); the Style switch, `app_style.rs` and features.md no longer say the app name is
    never saved (History keeps the program name, never the title). In v0.13.0.
18. **Iteration 18** (polish; `fe096dd1`; CI green: code quality, Playwright): _Style for …_
    wording ("Slack counts as:", the Styles-off note), the dialog mounts only when opened, and
    CLAUDE.md's tests line and todo.md's live check cover Iterations 16–17. In v0.13.0.
19. **Iteration 19** (`c32dd280`; CI green: code quality, Rust tests, Playwright): Status's
    _Last 7 days_ names the three programs dictated into most ("Most dictated into: Slack (70
    words), …"); the Playwright stand-in filters History the backend's way. In v0.13.0.
20. **Iteration 20** (`077a741b`; CI green: code quality, Rust tests): questions the recognizer
    ends with "." get "?" (auxiliary or question-word openings, tag endings) and decimal clock
    times get a colon ("3.30 pm", "Thursday at 3.30"), from the lab's T07 and E01 failures;
    `audio_toolkit/punctuation.rs`, with must-stay prose tests. Released in v0.13.0; not live-tested.
21. **Iteration 21** (polish; `82524445` Rust tests green, formatting fixed in `29096106`): the
    question rule also takes a name or number as the subject ("Is John coming", "Is 5 enough";
    not "Will Smith is here") and whole-sentence check-ins ("Any questions", "Sound good"; not
    "Sounds good"); Styles keep "?"; code quality now also runs on Markdown-only pushes, since
    its Prettier check covers Markdown. Released in v0.13.0; not live-tested.
22. **Iteration 22** (`93eb3f4e`; CI green: code quality, Rust tests): Backtrack parity in
    `audio_toolkit/spoken_repair.rs`: "Never mind." / "Forget that." drop the sentence before,
    inline number swaps ("coffee at 2 actually 3"), cue-and-number sentences ("No, 6.") and
    "Wait,"; 14 repair tests, 14 must-stay sentences. Released in v0.13.0; not live-tested.
23. **Iteration 23** (accuracy; `d3a75655`, `bf186c15`, `ad7f67a0`, CI green): recognizer and
    punctuation-model comparison (lab performance.md; the punctuation model is not adopted, no
    engine change yet); Custom Words match first letters that sound alike ("Cuba Ernets" →
    Kubernetes); Spoken Corrections on for new installs; the formatter writes NumPy, PyTorch,
    FastAPI and "CI slash CD" as CI/CD. The `93eb3f4e` build measured on the lab clips: clock
    times fixed, nothing else changed. Released in v0.13.0; not live-tested.
24. **Iteration 24** (polish; `4131185d`, CI green: code quality, Rust tests, Playwright):
    Settings and its Playwright stand-in show Spoken Corrections on as new installs have it; a
    Rust test pins the default (saved settings without the key stay off); market research adds
    Voice Arena's Dictation Bench and the lab scorer counts ready-to-send clips. The `6e0c67d9`
    build on the lab clips: Kubernetes, NumPy, FastAPI and CI/CD now right, WER 0.9% synthetic
    and 0.0% on Akshat's three, ready to send 64/70 (was 56/70 for v0.12.4). In v0.13.0.
25. **Iteration 25** (features; `fd98f8cb`, CI green: code quality, Rust tests): spoken
    punctuation ("comma", "period" / "full stop", "question mark", "exclamation point" / "mark",
    "colon", "semicolon") becomes marks, as Wispr documents; naming words stay. Released in v0.13.0; not
    live-tested.
26. **Iteration 26** (features; `e89c3f67`, CI green: code quality, Rust tests): spoken numbered
    lists ("number one …", the recognizer's digits, "first … second … third") become "1. …"
    lines after a lead-in with a colon, as Wispr documents; number words alone and lone markers
    stay. Released in v0.13.0; not live-tested.
27. **Iteration 27** (polish; `4e80546d`, CI green: code quality, Rust tests): the `3bef962a`
    ARM64 build changed none of the lab's 101 outputs and wrote 34/40 spoken-formatting clips as
    expected (was 14/40); "Kama" now counts as a comma beside another spoken mark. The lab gained
    `formatting.txt` and `check_formatting.py`. In v0.13.0.
28. **Iteration 28** (features; `4f9b2d03`, CI green: code quality, Playwright): after an edit in
    History, a name or term written over a mishearing is offered as "Add “X” to Custom Words"
    beside the Word Replacement (`learnFromEdit.ts` `suggestCustomWords`; Bun and Playwright
    tests). In v0.13.0.
29. **Iteration 29** (features; `382f7805`, `111d0f7f`, CI green: code quality, Rust tests, ARM64
    build): `transcribe-cpp` 0.6.0 sends Custom Words into Parakeet's decoder as phrase boosting,
    with fuzzy matching still after it (skipped only for Whisper's prompt). The 101 lab clips
    scored as before; the boost alone wrote 16/36 Custom Words terms and changed no control.
    In v0.13.0.
30. **Iteration 30** (polish; `acd979c3`, CI green): fuzzy Custom Words leave a single common
    English word alone (ESDB size 35 list, `common_words.txt`), so the 12 sound-alike controls
    all stay while 28/36 terms are still written; the 101 lab outputs are unchanged. In v0.13.0.
31. **Iteration 31** (features; `aceafb57`, `256f76df`, `8b0cc99a`, CI green): spoken email
    addresses ("priya at gmail dot com", Indian English "at the rate") and web paths ("example
    dot com slash docs") are written in the technical formatter; a plain "at" after a common
    word with no email cue stays prose. Address clips 5/16 → 14/16; nothing else changed.
    In v0.13.0.
32. **Iteration 32** (features; `62b0972e`, CI green): spoken numbers measured on 24 synthetic
    clips (Parakeet already writes money, percentages, decimals, dates and phone digits); the one
    fix spaces a time from am/pm ("5:30pm" → "5:30 pm"). Two saved recordings gained only that
    space. In v0.13.0.
33. **Iteration 33** (polish; `1117e393`, CI green): the recognizer's "Kamma" counts like "Kama"
    beside another spoken mark and "semicol and" is the semicolon; formatting clips 74/80; the
    technical formatter entry in features.md rewritten by topic. In v0.13.0.
34. **Iteration 34** (features; `b173518e`, CI green): Custom Words count a first vowel as any
    vowel ("Alama" → Ollama, "Ukshut" → Akshat): Custom Words clips 31/36 (was 28) with 12/12
    controls kept; the 101 lab outputs unchanged. In v0.13.0.
35. **Iteration 35** (features; `1713a16f`, `881314d3`, `bca76df4`, CI green): Spoken
    Corrections measured on 18 synthetic speech clips and fixed for the recognizer's output:
    number words, a carried unit ("5 p.m., actually 6" → "6 p.m."), weekday swaps and a
    comma-less "Scratch that"; "at eleven: thirty" → "at 11:30". Correction clips 26/36 → 36/36;
    the 101 lab outputs unchanged. In v0.13.0.
36. **Iteration 36** (polish, docs `d0dd1fe2`): the Spoken Corrections entry in features.md
    rewritten by topic with v0.12.4 kept apart from main; Wispr's December changelog researched.
37. **Iteration 37** (features; `9c1e8da5`, CI green): a false start with no cue ("Let's meet at
    the, let's meet in the lobby") keeps only the restart; checked first on 43,164 book
    sentences and 2,365 lab outputs (none changed); new clips 20/20, the 101 lab outputs
    unchanged. In v0.13.0.
38. **Iteration 38** (features; `e58c7482`, `1d6196a5`, CI green): spoken punctuation on
    recognizer output: "Kama" with "period", spoken quotes, prose parentheses, a spoken period
    over the question rule, lowercase after a stray "Kama." break. Formatting clips 150/158; the
    101 lab outputs unchanged. In v0.13.0.
39. **Iteration 39** (polish; `69d3d82c`, CI green): Windows voice typing research, the Spoken
    punctuation entry by topic, spoken marks read in one pass. No behavior change.
40. **Iteration 40** (features; `e0e59e20`, CI green): "ellipsis" writes "...", the
    recognizer's "well-hyphen known" and glued "m-" em dash become "well-known" and "—". New
    clips 10/10, formatting 160/168; the 101 lab outputs unchanged. In v0.13.0.
41. **Iteration 41** (features; `81845b25`, `38223d5a`, CI green): spoken layout measured for
    the first time (F88–F94); a comma spoken before "new line" is kept and two "period"s beside
    a layout command count. Layout clips 14/14, formatting 174/182; the 101 lab outputs
    unchanged. In v0.13.0.
42. **Iteration 42** (polish; `0b1f549d`, CI green): cross-platform spoken-command research,
    the spoken punctuation module docs by topic. No behavior change.
43. **Iteration 43** (features; `80ed1a40`, `e3a6e672`, CI green): Mac and iPhone's bare "quote
    … end quote", quotes paired in order, the final period after a closing quote. New clips
    10/10, formatting 184/192; the 101 lab outputs unchanged. In v0.13.0.
44. **Iteration 44** (features; `5379bff9`, CI green): a name or month swapped in mid-sentence
    ("flying to Boston, sorry, Denver"). New clips 12/12, formatting 196/204; the 101 lab outputs
    unchanged; one of 43,164 book sentences changed, itself a correction. In v0.13.0.
45. **Iteration 45** (polish; `f026f0e9`, CI green): market research refreshed with Wispr's
    December changes, spoken repair module docs by kind of repair. No behavior change.
46. **Iteration 46** (features; `96f515eb`, CI green): a bare spoken "dash" between words, or the
    recognizer's glued "-I", writes an em dash. Formatting 204/214; the 101 lab outputs
    unchanged. In v0.13.0.
47. **Iteration 47** (features; `119dd364`, CI green): a dictation's last spoken "period" counts
    on its own unless it is a noun ("the grace period"). Formatting 217/226; the 101 lab outputs
    unchanged. In v0.13.0.
48. **Iteration 48** (polish; `0b86c6d6`, CI green): market research (Superwhisper's import from
    rivals), spoken punctuation module docs regrouped. No behavior change.
49. **Iteration 49** (features; `4609f613`, CI green): a bare spoken "period" before a word that
    opens a clause counts ("update period I will review it"). Formatting 225/234; the 101 lab
    outputs unchanged. In v0.13.0.
50. **Iteration 50** (features; `55abc7b8`, CI green): a flag the recognizer glues to its command
    is split off ("git commit-m" → "git commit -m"); a product name before a final "period" ends
    the sentence. Formatting 232/242; the 101 lab outputs unchanged. In v0.13.0.
51. **Iteration 51** (polish; `7efacbce`, CI green): market research (Wispr's Email style,
    Superwhisper's open S1-mini cleanup model), features.md rewrapped, formatter docs. No behavior
    change.
52. **Iteration 52** (features; `5d4c4adc`, CI green): a dictation that opens with a greeting
    naming someone and ends with a sign-off is laid out as an email (greeting, body, sign-off and
    name on their own lines); in an email app the greeting alone is enough. Lab F125–F130 12/12;
    formatting 244/254; the 101 lab outputs unchanged. In v0.13.0.
53. **Iteration 53** (features, lab only; lab `494f82b`): local cleanup-model bake-off on 28
    messy synthetic clips: Superwhisper S1-mini 18/28 at about 0.55 s on the Snapdragon CPU, the
    app's rules 5/28, Qwen3-1.7B with a generic prompt 5/28. On clean text S1-mini rewrites number
    and time style, so it needs a gate or format guard. No app code changed.
54. **Iteration 54** (polish; `266a80f1`, CI green): market research refreshed, development.md's
    module map lists the text stages. No behavior change.
55. **Iteration 55** (features; `97deb434`, CI green): a repaired false start keeps the abandoned
    start's lowercase words when the recognizer capitalizes the restart ("Let's Meet in the
    lobby"). Messy clips 5/28 → 7/28; the 101 lab outputs unchanged. In v0.13.0.
56. **Iteration 56** (features, lab only; lab `134409f`): a messy-text gate and a format guard
    around S1-mini: messy clips 17/28 exact (7/28 for the rules), clean text left alone. No app
    code changed.
57. **Iteration 57** (polish; `6a1ee6d6`, CI green): market research refreshed (Quill 0.8B is the
    second cleanup candidate); product-framework.md and architecture.md name the measured S1-mini
    design as chosen and not built.
58. **Iteration 58** (features; `dbd67eb3`, CI green): the lab's messy-text gate and format guard
    in Rust (`audio_toolkit/cleanup_gate.rs`) with the lab's cases as unit tests; not called yet.
59. **Iteration 59** (features, lab only; lab `50feb80`): Quill 0.8B and 2B behind the same gate
    and guard, 11/28 and 14/28 messy clips exact against S1-mini's 17/28 and slower; S1-mini stays.
60. **Iteration 60** (polish; `5ffabaed`): market research found Spokenly Cleanup 1;
    features.md and todo.md name the chosen cleanup design.
61. **Iteration 61** (features, lab only; lab `dfe7c20`, `904dc09c`): Spokenly Cleanup 1 behind
    the gate and guard, 17/28 messy clips exact and 0/78 clean texts changed (S1-mini 2/78),
    median 0.57 s; it replaced S1-mini.
62. **Iteration 62** (features; `ffc966bd`, `c95dfe75`, CI green): the experimental Local Cleanup
    setting (Spokenly Cleanup 1 on a loopback llama.cpp server started by hand, behind the gate
    and guard; the guard refuses a lowercased name). End to end: 17/28 messy clips exact, 0/78
    clean texts changed, 466 ms median when sent.
63. **Iteration 63** (polish; `91f5616a`): market research (Herald and Halo cleanup models, none
    ahead of Spokenly; llama.cpp v1.0.0's server hardening); READMEs and the lab's testing guide
    name Local Cleanup and keep it off for G1.
64. **Iteration 64** (features; `b9e217dd`, CI green): the app runs Local Cleanup's llama.cpp
    server from `Data/local-cleanup/` (free loopback port, random API key, no web page or
    network; a Windows job object ends it if the app dies). End to end: 17/28 messy exact, 0/78
    clean changed, 465 ms median when sent; no server left running.
65. **Iteration 65** (features; `0f355dbc`, `abef9130`, CI green): Local Cleanup Files, the
    opt-in download of llama.cpp b13341 and Spokenly Cleanup 1 with its LICENSE and NOTICE,
    each pinned to a URL, size and SHA-256, with progress, Cancel and Remove. Every pin matched
    by hand, and a bench copy holding that layout gave the same 106 texts as Iteration 64.
66. **Iteration 66** (polish; `f895bd66`, `3cd0c35f`): market research (Cohere Transcribe 2 and
    Nano, TranscribePsy2); the Local Cleanup Files row checked in a Playwright screenshot; a
    cancelled download ends without an error.
67. **Iteration 67** (features, lab only; lab `5973c64`): Cohere Transcribe 2 Nano measured
    through the app: about 45% faster than Parakeet with equal or slightly better words, but
    215/254 formatting clips against 244 and 29/36 Custom Words terms against 31/36.
68. **Iteration 68** (features; `52061cd1`, `27d0781b`, CI green): formatting rules for Nano's
    output (its capitalized "M-We" as an em dash, a spoken flag before "and"/"or" after a named
    program, "at eleven thirty" without a colon as 11:30) and nine fixture alternates for its
    standard written forms: Nano 239/254 (215 before), Parakeet unchanged at 244; Nano's own
    remaining misses are recognition errors.
69. **Iteration 69** (polish; `49790e96`, `e37b57df`): the Rust CI job drops the runner's
    Microsoft apt source; the lab's rule for formatting-fixture alternates; features.md's
    formatting evidence names the latest build.
70. **Iteration 70** (features; `454169f5`, CI green): Cohere Transcribe 2 Nano in the model
    list from upstream's catalog 0.5.0, pinned to the revision the lab measured; English picks
    unchanged, so a manual choice; formatting 239/254, the same texts as Iteration 68.
71. **Iteration 71** (features; `b0d2ed7d`, CI green): "Tuesday no actually Wednesday" swaps
    the value, a clause-joining "but" before a subject pronoun gets its comma (598 of 606 such
    places in eight public-domain books), an email address at the end gets the final period.
    Messy clips with the rules alone 7/28 → 10/28; formatting Parakeet 243/254 (an old
    wrong-word alternate removed), Nano 239.
72. **Iteration 72** (polish; `614d86d5`): the docs budget check's history flags fixed
    (CLAUDE.md Status in two lines, snippet date formats, the Notes live-test date moved to the
    lab); architecture.md's source-review date stays.
73. **Iteration 73** (features; `4c04cd49`, CI green): an opening "If/When/Once/Unless/As soon
    as" clause gets a comma before a pronoun-and-modal main clause (93 of 133 such book clauses
    have it), and a clause-joining "otherwise" starts a sentence. Messy clips with the rules alone
    10/28 → 12/28; formatting Parakeet 243 and Nano 239 with every text unchanged.
74. **Iteration 74** (features; `3893c9e5`, CI green): a phrase said twice in a row ending on a
    word that cannot end a thought keeps one copy ("we need to we need to finish"); no book
    sentence changes, only messy clip M02 (still inexact for its filler). Messy clips 12/28;
    formatting unchanged.
75. **Iteration 75** (polish; `2b799a26`, lab `3205cd0`): the lab's budget-check flags fixed
    (two-line Status lines, no release run ID, the bench-copy list as a naming pattern).
76. **Iteration 76** (features; `b4ac8701`, CI green): a clause that runs on after a word that
    ends a thought ("late", "today", "done", …) starts a sentence before "there's", "it's",
    "I'm" and like contractions. Messy clips 12/28 → 14/28 (M09); formatting unchanged.
77. **Iteration 77** (features; `359aca82`, CI green): the run-on split also follows "good",
    "fine" and weekdays, starts at "I think" plus a pronoun or a closing "what do you think", and
    accepts a noun subject before "good"/"fine". Messy clips 14/28 → 15/28 (M06); formatting
    unchanged.
78. **Iteration 78** (polish; `928ca840`, lab `c651e65`): one `sentence_start` helper for the
    punctuation rules, and the lab's `check_messy.py` in place of the hand-run messy-clip loop.
79. **Iteration 79** (features; `87aa1e7c`, CI green): the recognizer's comma after a greeting
    line before "new line" stays ("Hi Sam,"); none is added when none was written. Nano
    formatting 239/254 → 241/254 (F88); Parakeet and messy clips unchanged.
80. **Iteration 80** (features; `073074a0`, CI green): "type script", "java script", "git hub"
    and "git lab" get their developer casing ("which type script" stays). Formatting +1 on each
    model (F121): Parakeet 244/254, Nano 242/254.
81. **Iteration 81** (polish; `54501bc1`): the email and spoken layouts share one pattern for
    the people a greeting names (`GREETED`).
82. **Iteration 82** (features; `3bd65ef3`, CI green): a lowercase name after a greeting or
    sign-off gets its capital ("Thanks, Priya!"). Parakeet formatting 245/254 (F09).
83. **Iteration 83** (features; `7807bba6`, CI green): after `ls`, "law" (heard for "la") is
    `-la`. Formatting Parakeet 247/254, Nano 244/254 (F122 on both voices).
84. **Iteration 84** (polish; `b69b53a7`, CI green): a Rust test for the pipeline order (names
    are capitalized before the email layout); features.md's formatting evidence names
    `7807bba6`; no competitor change since Iteration 79.
85. **Iteration 85** (features; `cdde7476`, CI green): twelve new messy fixtures (M15–M26);
    Spoken Corrections take "wait no", a new value's own "$" and a mid-sentence "scratch that"
    that starts the sentence over. New fixtures 9/24 → 15/24.
86. **Iteration 86** (features; `d2808409`, `29f1610e`, CI green): a question and a statement
    that run on are split either way round, as are "Thanks for … I really appreciate it" and
    "when you get a chance also …". New messy fixtures 15/24 → 21/24; formatting unchanged.
87. **Iteration 87** (polish; `1b3cb9d6`, CI green): the run-on rules share one ending check and
    one capitalization helper.
88. **Iteration 88** (features; `694da749`, CI green): an email said without pauses is laid out
    (unmarked greeting, named sign-off, a run-on question in the body split off); M07 passes on
    both voices, all messy fixtures 38/52, formatting unchanged. Left: M26, M19-Zira, list commas
    (M08), recognizer errors (M04, M14) and fillers (M01, M02, M10).
89. **Iteration 89** (features; `2fc7c325`…`71a56eb9`, CI green: tests, code quality,
    Playwright, Windows ARM64 and macOS builds): the meeting plan narrowed to live transcripts; the block
    engine, meeting tables with search, Windows system-audio capture by WASAPI loopback, the
    meeting runtime (Silero VAD utterances, one transcriber behind dictation, blocks saved and
    sent live, level meters), the Raw/Light cleanup presets, the manual macOS build and the
    Meetings page (one column like Notes; Akshat left the layout to the agent).
90. **Iteration 90** (features; `e54cc0b1`…`44f7daa5`, CI green including the macOS and Windows
    ARM64 builds): meetings use the microphone chosen in Settings; the lab's `--diarize-file`
    check; Sortformer beat "Others" on five synthetic calls (DER 8.7% live against 55.5%, every
    turn labelled right; lab performance.md), so system-audio text moves from "Others" to
    "Speaker N" about ten seconds later when `models/diarizer/` holds the model; Styles on macOS
    (CI-built only). Main broke once on `cargo fmt` module order, fixed in `44f7daa5`.
91. **Iteration 91** (polish; `187528fb`): a frontend test that a relabelled block's split
    pieces show in time order; this file's Iteration 89–90 notes moved here.
92. **Iteration 92** (features, lab only): the selected-text edit comparison (lab `e79fbd6`,
    performance.md): of five local instruction models, Granite 4.0 H Micro (Apache-2.0, 1.9 GB)
    passed 24/28 synthetic edits at about 1.6 s on the Snapdragon CPU, so it is the candidate,
    always behind a preview; mockups for the edit preview and the speaker-model download.
93. **Iteration 93** (features; Akshat picked option A of both mockups): the start card's
    speakers row downloads the Sortformer model on a click (139 MB, pinned revision and SHA-256,
    NVIDIA Open Model License and notice beside it), then switches it on or off
    (`meeting_speakers_enabled`); downloads share `pinned_download.rs`; the voice edit's first
    pieces (prompt, answer checks, pinned Granite file, word diff for the preview).
94. **Iteration 94** (polish): README brought up to date (meetings built, macOS built in CI), a
    test that the speakers switch stays on for older settings, and the lab's testing guide
    points to the start card's speaker model download (lab `501b38b`).
95. **Iteration 95** (features): the voice edit's backend: the llama.cpp server code now runs a
    second server for the edit model on demand (all stop when the app quits), the pinned Granite
    download into `Data/voice-edit/` with status, cancel and remove commands, the edit request
    with its refusals as messages, and the selection copy that restores the clipboard.
96. **Iteration 96** (features): the voice edit works end to end: the `voice_edit` shortcut
    (`alt+shift+e`) copies the selection when it stops, the model rewrites it, and the overlay's
    card (mockup A) shows the change; Enter or Esc while it shows, a changed window sends the
    edit to the clipboard instead; the Voice Edit Model row and the shortcut sit in Advanced →
    Experimental.
97. **Iteration 97** (polish): starting a new dictation keeps the original of a voice edit
    preview still waiting, so Enter and Esc are not held; the replacement paste's key choice is
    a tested function; two long doc lines rewrapped.
98. **Iteration 98** (lab): tone by kind's meaning check: Granite rewrote 32 synthetic
    dictations in a formal and a casual tone with two prompts; read by hand, it replied instead
    of rewriting, flipped "not against", swapped who paid or added letters and invented reasons,
    so item 5 is rejected (the lab's performance.md and `scripts/tone-check/`).
99. **Iteration 99** (fix): echo. The v0.13.0 meeting check on laptop speakers repeated every
    call line under "You"; a microphone utterance that repeats system audio from the same
    moment, most of its words in order, is now dropped or taken out of its block, and the
    interrupted "Others" block continues (`meeting/echo.rs`, 11 new unit tests). Rerun on the
    laptop speakers with a CI build: no "You" block and all the call's text (lab performance.md).
    Released in v0.13.1.
100. **Iteration 100** (features; Akshat's gap list): the voice edit's answer is checked for a
     changed number, name or "not" (`d9550a0f`); cleanup safeguards: the same check on Local and
     AI cleanup, an AI cleanup time limit, History undo of a cleanup and the Structured preset
     (`fc554537`); keep-for settings for meetings, notes and the trash, secure delete, count-only
     settings logs and the egress test (`a40005b4`); the CSP, a recordings-only asset scope and
     `security.md` (`b0966a3b`); build provenance on release zips and About's Check for updates
     (`32d018cd`). CI green after a format and allowlist fix. A bench copy of the v0.13.2 build
     loaded every page, played History audio and checked for updates with no CSP violation or
     error. Released in v0.13.2 (`c62ae247`; both zips' provenance verifies) and installed on the
     ARM64 laptop; not live-tested.
101. **Iteration 101** (testing v0.13.2 without speech): two problems found and fixed, CI green. The
     search index kept the words of deleted notes and meetings readable in `notes.db`
     (`c2efbd91`). The meaning check refused real spoken corrections, 4/24 correction clips exact
     against 18/24 without it; it now lets go what the speaker took back or repeated
     (`28db1a63`): 18/24, and the fix changed no clean text (the lab's performance.md). Keep-for settings,
     their start-up run, _Use the original text instead_ and Paragraphs passed in a bench copy.
     Released in v0.13.3 (`89f86d08`; both zips' provenance verifies) and installed on the ARM64
     laptop; not live-tested.
102. **Iteration 102** (catch-up item 1, Akshat's yes): a paste fits the text at the cursor
     (`6c915f46`), and Local Cleanup gets the cursor's line (`3d34fe1e`): on 12 synthetic
     mid-text dictations 8 came out with the right words against 4 without it, at the same speed
     (the lab's performance.md). CI green (553 Rust tests, the page test); in a bench copy of the
     ARM64 build the switch and the excluded apps saved. Released in v0.14.0
     (`f0a748a1`; both zips' provenance verifies) and installed on the ARM64 laptop; not live-tested.
103. **Iteration 103** (catch-up item 2, Akshat's yes): names corrected in other apps are offered
     as Custom Words on the Dictionary page, opt-in (`88f8ff64`,
     `e564dfe2`). CI green (560 Rust tests, the page test, the Windows ARM64 build); the reader
     followed four kinds of box on an Edge test page. In v0.15.0; not tried with speech.
104. **Iteration 104** (catch-up item 4 and market requests; `8658f639`): Backup Microphones, "Send
     it" by voice, Paste Where I Started, the administrator-window notice, the Add Highlighted Word
     shortcut, dictionary import from CSV and text lists, and mouse buttons as shortcuts
     (features.md). CI green (566 Rust tests, 42 page tests, the Windows ARM64 build).
     In v0.15.0; not live-tested.
105. **Iteration 105** (market requests): a dictation goes on after a lost microphone and survives a
     crash, other sound can be turned down instead of muted, a Word for Word shortcut, and
     recordings without words are not kept (features.md). CI green on the batch branch (571 Rust
     tests, the page tests). In v0.16.0; not live-tested.
106. **Iteration 106** (catch-up item 7 and market requests): names from the text box as Custom Words
     for one dictation, Fix Highlighted Text, Save Highlighted Text as a snippet, recent dictations
     in the tray, meeting export (Markdown, `.srt`), and a question before a very long file
     (features.md). CI green (587 Rust tests, 46 page tests, the Windows ARM64 build); in a bench copy the
     switch, the snippet shortcut row and the file length worked. In v0.16.0; not live-tested.
107. **Iteration 107** (catch-up item 3 and market requests): meetings go on after a lost device
     and leave dictations out, Saved Edits, new text by voice, search by any word, and a screen
     lock ends a recording (features.md). CI green (594 Rust tests, 47 page tests, the Windows ARM64
     build); in a bench copy the search, Saved Edits and both cards worked. In v0.17.0; not
     live-tested.
108. **Iteration 108** (market requests and notes in meetings): own notes in a meeting, correcting
     a transcript block, pinned notes, no shortcuts in chosen apps, a notice for lost microphone
     sound, and History playback that stops with the window (features.md). CI green (599 Rust
     tests, 53 page tests, the Windows ARM64 build); in a bench copy every one of them worked (the
     lost-sound notice by a sent event) and 161 clips came out unchanged. In v0.18.0; not
     live-tested.
109. **Iteration 109** (market requests, working with a finished meeting): moving a block to
     another speaker, deleting a block, find in a transcript, the meeting's time in your notes,
     names given before, and Export all (features.md). CI green on the batch branch (602 Rust
     tests, 58 page tests, the Windows ARM64 build); in a bench copy all but the export's folder
     picker worked and 161 clips came out unchanged. In v0.20.0; not live-tested.
110. **Iteration 110** (market requests, meetings and the shortcut): Hold or double-tap, splitting
     and joining blocks, tags for meetings, no lone period, the time on the small overlay, and days
     in History (features.md). CI green on the batch branch (609 Rust tests, 63 page tests, the
     Windows ARM64 build); all of it worked in a bench copy (the shortcut option was only set
     and read back) and 161 clips came out unchanged (one hit the cleanup time limit while the
     laptop was busy, and matched when run alone). In v0.20.0; not live-tested.
111. **Iteration 111** (market requests, meetings and moving to another computer): a recording opened
     as a meeting, marks with a shortcut, talk time, a reminder in a quiet meeting, and settings
     saved to a file (features.md). It also takes the window library's fix for a freeze at sign-in,
     when Explorer builds the taskbar (Handy #2673; `tao` in `Cargo.toml`). In a bench copy a
     made-up four-person call of 2:16 became a meeting in 44 s with its four speakers; Pause and Stop
     had waited for speech already read, and now act after the sentence in progress. 161 clips
     came out unchanged (two changed under load and matched when run alone). In v0.21.0; not
     live-tested.
112. **Iteration 112** (Akshat's request: an interface unlike Handy's and Wispr Flow's): the whole
     look and layout redone (features.md, _Look and layout_): tabs across the top, Dictation as the
     first page, Snippets and Insights on pages of their own, a new dictation bar, first start and
     icons. CI green on the batch branch (618 Rust tests, 68 page tests, the Windows ARM64
     build). In a bench copy all eleven pages opened without an error or sideways scrolling, and Pause
     and Stop on an opened recording now act promptly. 161 clips came out unchanged (one changed
     under load and matched when run alone). In v0.21.0; not live-tested.
113. **Iteration 113** (features.md, _Finding your way_): a settings search, keys for the tabs, text
     size, words compared with the week before, meeting files named by date, and an optional stop
     after silence. Chosen from the eighth market look. CI green on the batch branch (619 Rust
     tests, 73 page tests, the Windows ARM64 build). In a bench copy the search, the keys, the text
     size (kept after a reload) and the silence setting worked, with no page error, and all 161 lab
     clips came out unchanged. In v0.22.0; not live-tested.
114. **Iteration 114** (consolidation, no new features): each window now holds only the Tauri
     permissions it uses (security.md): neither window can touch the stored settings, shortcuts or
     autostart directly, links open only this project's pages, and a Rust test keeps it that way. Six
     unused packages, three unused texts, two unused date functions and unused colors are gone.
     In v0.22.0.
115. **Iteration 115** (Akshat's report from real use): Spoken Corrections missed "at quarter to 2
     p.m. today. Sorry, quarter to 3 p.m. today." Clock times, ranges, words after the new number,
     greetings before a restatement and corrections of a question now work (features.md, _Clock times
     and what follows them_). Eight new lab clips (F131–F138, two voices): 16/16; v0.21.0 wrote none
     of the 12 correction clips right. The 161 earlier clips came out unchanged. In a bench copy the
     permissions Iteration 114 removed are refused and every page works. In v0.22.0; passed with
     synthetic speech, not yet repeated with Akshat's own voice.
116. **Iteration 116** (follow-up to 115): 59 ways of correcting oneself were tried; v0.22.0 missed
     many. Corrections that line up with the words before them now work (features.md, _Anything that
     lines up with what it corrects_): 55 of the 59, with controls that must stay. Left on purpose:
     "John. Sorry, Jane." and "Change that to". Fourteen new lab clips (F139–F152). With it, from the
     ninth market look: a new dictation corrects the last one or takes it back (features.md,
     _Correcting the last dictation_), a daily goal on Insights, and _Try your rules_ on the
     Dictionary page. Caps Lock already worked as a shortcut key; only the documents lacked it.
     Clips F139–F152 in two voices: 27/28 (v0.22.0's rules 10/28; the miss is "one p.m." in words).
     The highlighting passed 24 cases on two kinds of Windows text box, and the new screens work in a
     bench copy of the app. In v0.23.0; correcting the last dictation is not live-tested.
117. **Iteration 117** (tenth market look): commands for the last dictation (features.md): take
     back the last sentence or words, swap named words, "Wednesday, not Tuesday", and reshape it
     (question, capitals, quotes, list); a notice after each change; hours in words before p.m. as
     digits; and _What you can say_ on the Dictation page. "Delete that", "Undo that" and "Replace
     X with Y" were left out: they are ordinary sentences to a coding assistant.
     Twelve new lab clips of the commands (F161–F172): 23/24 heard as spoken ("Tupriya" for "to
     Priya" once). In v0.24.0; not live-tested.
118. **Iteration 118** (Akshat's feedback on the look): the whole interface follows Wispr Flow's
     layout and feel (features.md, _Look and layout_): sidebar, one white sheet, a first page with a
     greeting and a cream panel, dictations as cards by day, a black dictation pill, and new icons.
     It ends the earlier wish for a look unlike Wispr Flow's. In v0.24.0.

119. **Iteration 119** (eleventh market look; how Wispr Flow operates): the bar stays on screen
     between dictations with a click to dictate and a menu (paste last, quick note, open the app,
     hide for an hour), leaves full-screen apps alone, has a finish button, offers Undo after a
     cancel, and dictation can have a second shortcut (features.md).
120. **Iteration 120** (twelfth market look): the bar can be dragged along the screen's edge or
     placed in Advanced, its menu chooses the microphone, and _Check Before Pasting_ shows a
     dictation on a card first (features.md). A long shortcut no longer squeezes the bar's hint,
     and the main window opens no larger than a small enlarged screen.
121. **Iteration 121** (thirteenth market look found nothing to add; a polish round): dictation
     stays quick while other programs keep the processor busy, side notices no longer cover a
     dictation or a waiting card, a change typed on the check card is kept when nobody answers it,
     and a slow microphone list or an older overlay message no longer reopens what was closed
     (features.md). In v0.27.0.
122. **Iteration 122** (Akshat asked for both): past meetings as a daily timeline, and folders for
     them: made, renamed, deleted, exported, and filled from a meeting's row or page, or by starting
     a meeting in one (features.md). The Meetings page has the same width as the others. In v0.28.0.
123. **Iteration 123** (fourteenth market look): a meeting whose title was used before goes into that
     one's folder, with earlier titles offered while typing; the meetings in no folder as a list of
     their own; several meetings moved or deleted at once; each folder's total time; and the main
     window opens larger when Windows' text size is raised (features.md). In v0.29.0.
124. **Iteration 124** (fifteenth market look; "find it and get it back"): one search over
     dictations, meetings, notes and settings (Ctrl+K); a trash for meetings; Undo after deleting or
     moving them; picked meetings copied and exported; the meetings list from a chosen day back; and
     meetings in Insights (features.md). In v0.30.0.
125. **Iteration 125** (polish; "Undo everywhere"): Undo after deleting a dictation, moving a note
     to the trash (its pin comes back too) and removing a word, replacement, snippet, saved edit or
     a program's style; the notes trash gives a note back from the list and can be emptied at once
     (features.md). In v0.31.0.
126. **Iteration 126** (from a live dictation): a thought started again in other words keeps only the
     restart ("I am" and "I'm" count as the same, and the start may end in more ways or be a
     sentence of its own), and an opening said twice keeps one copy (features.md). In v0.32.0.
127. **Iteration 127** (from the first spoken pass of the acceptance sentences; lab performance.md):
     a number cut by a pause is recognized again as one piece, "deploy to production I mean deploy
     to staging" keeps the second try without a full stop before "I mean", and "the fast API
     service" beside a Python tool is FastAPI (features.md). In v0.33.0.
128. **Iteration 128** (edge cases; Akshat: "now we just need some edge cases to figure out"): 70
     made-up correction phrasings and 16 sentences cut at a pause. Corrected names, days, counts,
     directions and units without full stops, and small words said twice, now keep one version; a
     pause inside a sentence no longer leaves a full stop there (features.md). Over 123,208 book
     and lab sentences the new rules change 5 more, each a real self-correction or a doubled word,
     and undo 1 wrong change. From the popular GitHub apps (market-research.md, eleventh look):
     spoken emoji, and "one half cup" no longer comes out as "1 half cup". In v0.33.0.
129. **Iteration 129** (spoken commands; Akshat picked design C): the shortcut, volume and media
     commands, the Commands page and the bar's result line (features.md). 68 of 68 synthetic
     command clips right, 24 ordinary sentences left alone, none wrong. Then opening and
     switching apps, with a card to choose from when several fit: 57 of 62 app clips right,
     none wrong. Then timers: 44 of 44 clips right, none wrong. Then finding and
     opening files: 54 of 54 clips right, none wrong. The check in the
     running app found that a timer which ended while the app was closed rang without its card; fixed.
     The plan is retired into architecture.md; the
     open checks are in todo.md. In v0.33.0.
130. **Iteration 130** (the first three of eight command additions Akshat approved; todo.md): websites
     by name, reminders and alarms at a clock time, and to-do lists kept in Notes (features.md). 54 of
     56 synthetic clips right, 2 refused, none wrong; over 123,208 ordinary sentences the only new
     matches were one real "remind me to" sentence and one "visit" sentence that names no site, so
     neither did anything. Also fixed: with the bar along the top edge, cards with several rows
     were upside down. A test copy rang a late reminder with its words, kept them over **+10 min**, rang an alarm 0.2 s after its minute and opened a list in Notes. In v0.34.0.
131. **Iteration 131** (the next two approved additions): "play …" with a song's name opens a search in the player, and
     "Hey Bhoji" starts a command without the keys, off by default (features.md). Over 123,208 ordinary
     sentences the song rule matches 2, both near-literal. Tried with synthetic voices through the
     laptop's speakers and microphone in a test copy; the lab's performance.md has the misses, false wakes and processor use.
     Also "what time is it?". In v0.34.0.
132. **Iteration 132** (approved item 5, the groundwork): the rules for questions about the screen (architecture.md), six local
     vision models and Windows' text recognition compared in the lab (performance.md), and three designs drawn for Akshat's pick.
     Qwen3.5-4B is the most dependable and Qwen3.5-2B the one for computers short of memory; both run on the
     engine Local Cleanup already downloads.
133. **Iteration 133** (approved item 5, the engine): `screen_question.rs` reads a picture ahead and answers questions about it on
     its own local server, with the pinned download that fits the computer's memory. No screen uses it until Akshat picks a
     design. In a test copy on the ARM64 laptop the
     app scored what the lab did, 33 and 31 of 34 (performance.md). In v0.34.0.
134. **Iteration 134** (the local engine's memory, found while checking what a picture leaves behind): llama.cpp kept every earlier
     request in memory, up to 8 GB; now none (Local Cleanup, voice edit, screen questions). The voice edit's model leaves
     the memory after ten idle minutes, and a model that cannot start fails at once instead of after a minute. Small text
     in a screen question's box is enlarged first (performance.md). In a test
     copy the 4B model answered 34 of 34 (32 at half size), the 2B 31 (32). In v0.34.0.
135. **Iteration 135** (sound lost while the computer is busy, seen once in the installed app's log): `handy-recorder` 0.1.0 to 0.1.2,
     which asks Windows for a 500 ms sound buffer and takes the usual one if the microphone refuses. Its code change was read in full first.
     Under heavy load the old version lost sound in 6 of 10 recordings, the new one in none, and starting is no slower
     (the lab's performance.md). CI and the Windows ARM64 build passed. In v0.34.0.
136. **Iteration 136** (the whole app tried in a test copy, with the first real model download through a page): a download row left and
     reopened during its download stayed at "Downloading… 99%" after the end; now it notices (`useRecheck.ts`; Voice Edit Model, Local
     Cleanup Files, the meeting speakers model), and the voice edit row notices by itself when Local Cleanup Files arrive. Fine in the copy:
     both microphone tests, every page, cancelling, and the 1.9 GB download, checksum included, in 89 s. In v0.34.0.
137. **Iteration 137** (approved item 5; design A, picked on the agent's judgment at Akshat's request): questions about the screen,
     from the box to the answer card beside it, with keys, a spoken command and the model's download row on the Commands page. In a
     test copy, asked through the speaker about a made-up invoice on battery, both answers were right: the first after 26 s with the model
     not loaded yet, the next after 2.8 s (performance.md).
138. **Iteration 138** (approved item 6; design B, picked the same way): the notch, with what is playing, timers, reminders and the
     to-do list; it takes over the time left and the ring from the bar. In the test copy it showed, opened, closed, paused and
     resumed a made-up song and rang 0.5 s after a timer's end.
139. **Iteration 139** (Akshat asked for quicker screen answers): Qwen3.5-2B on every computer instead of the 4B where memory allows. It
     loads in 3 to 5 s instead of 10 to 13 and reads in 5 s instead of 9 to 12, and the download is 1.6 GB instead of 3.4; it gets 31 of the lab's
     34 questions right instead of 33. In the voice test the first answer came 11 s after the spoken command instead of 30. The graphics chip was tried and starts too slowly (performance.md).
140. **Iteration 140** (approved item 7, the last one; design A in its smaller version, both Akshat's picks): the step-by-step helper, first
     with a model for every step. Akshat found it far too slow (about 30 s for a title and a tick), so requests that name what is in the
     window are now read without a model (`said.rs`): on the made-up window, spoken through the speaker, all were right and done 1.6 to 3.5 s
     after the last word. Akshat then asked for more than examples: 194 of 292 everyday requests in 19 made-up windows are now read without the
     model and none wrongly, and lists that hide their options are opened for a moment to read them. The model answers in short lines, about twice
     as fast, and what it reads at every start is kept in a file. Spoken on a web page and a settings window, all seven requests led to the right
     steps: 1.6 to 4.1 s from the last word to the end, or to the first question, without the model; 5.5 s with it, 19 s when it has to start.
     Not tried with a real voice or real apps (performance.md).
141. **Iteration 141** (Akshat: more than examples, as fast as it can be): the helper moves sliders and fills number boxes; puts back what it changed,
     by a button or "undo that"; takes a further request on the same card ("Say more"); says what it can use when nothing fits; and checks that a
     box took what it was given. It leaves out the date and time boxes of web pages, which take nothing, and reads "forty" as 40 however the
     speech model wrote it. Try-outs by voice on the made-up windows found the last three (performance.md). "Hey Bhoji", screen questions and the
     helper also cut out a voice clearly louder than other talk in the room; a request heard that way asks before every step.
142. **Iteration 142** (Akshat: clean up whatever is said again, anywhere in a sentence, not only the examples): one general rule for a
     thought broken off and said again, measured on 101,130 sentences from real phone calls instead of made-up ones; Local Cleanup is now also asked
     about small words said again (features.md, performance.md). Trying it on synthetic voices turned up a second fault, now fixed: a listed
     "REST API" swallowed every "the rest of the …". The notch now keeps its connection to Windows' list of players for 30 s: in v0.38.0 it made
     a new one every 1.5 s, and once, during a video, the app and that Windows service together kept about four processor cores busy
     until the app was restarted. That state could not be brought about again, so the cause is likely, not proven.
143. **Iteration 143** (Akshat: look for more edge cases like these): every text rule run over two million everyday sentences, also with the
     commas taken out and joined in pairs, to find normal sentences they spoil; changes fell from 4,840 to 1,937, most of the rest right.
     Fixed as kinds, not as sentences: question marks, spoken mark names, lists, technical words, addresses, commas after conditions, and
     repeats that are meant. New slips caught too: corrections in a row, phone numbers, "is is" (features.md, performance.md).

## Backlog

**Accuracy and everyday text quality (first; ranked, from market-research.md):**

1. Local cleanup model for messy speech (Akshat chose it as the main item after email layout).
   Lab-proven design (Iterations 53, 56 and 61): Spokenly Cleanup 1 (Apache-2.0, 639 MB GGUF)
   behind a messy-text gate and a format guard, 17/28 messy clips exact against 7/28 for the
   rules then (17/28 for the rules since Iteration 88), no clean text changed, and about 0.57 s
   on the Snapdragon CPU only when the gate fires.
   It replaced S1-mini (same 17/28, more clean-text rewrites, extra naming term); Quill 0.8B and
   2B scored lower (Iteration 59). Its `before:` key later gives cursor-aware continuation.
   Steps:
   - Done (`dbd67eb3`): the gate and guard in Rust (`audio_toolkit/cleanup_gate.rs`) with the
     lab's cases as unit tests.
   - Done (`ffc966bd`, `c95dfe75`): the Local Cleanup setting and `local_cleanup.rs`, the plain
     prompt on a loopback llama.cpp server's `/completion`, greedy, only when the gate fires; the
     guard's text or, on any error or after 1.5 s, the app's own text. The guard refuses a
     lowercased name. End to end: 17/28 messy, 0/78 clean changed, 466 ms median when sent.
   - Done (`b9e217dd`): the app starts and stops that server itself from `Data/local-cleanup/`
     (free loopback port, random API key, ended by a job object if the app dies).
   - Done (`0f355dbc`): the opt-in, checksum-verified download of llama.cpp and the model into
     `Data/local-cleanup/` (with its LICENSE and NOTICE, named "Spokenly Cleanup 1 by Spokenly"),
     never in the release zip. Off by default and in the test profile.
   - Left: a live test with Akshat's speech (after G1), which decides whether it leaves
     Experimental.
2. A false start split into its own sentence: done in Iteration 126 for starts that end in "the",
   "a", "my" or "something like". Other endings ("I am looking for. I'm looking for a plan.") are
   real sentences too often; add one only when a live dictation shows it.
3. A faster engine: Cohere Transcribe 2 Nano (450M, Apache-2.0, offline) runs in this app
   unchanged as a custom model and took about 45% less time than Parakeet on the laptop (median
   647 against 1147 ms on synthetic clips, 710 against 1280 ms on Akshat's saved dictations) with
   equal or slightly better words. It writes spoken punctuation itself ("em dash" as "M-",
   greetings before "new line" without a comma, emails and web addresses its own way), so at
   first 215 of 254 formatting clips passed, and Custom Words get no decoder boost (29/36 terms
   against 31/36). The rules since Iteration 68 raised it to 244/254 against Parakeet's 247
   (Iteration 83); its remaining own misses are mostly recognition errors and its own "?" on
   statements. Done (`454169f5`): it is in the model list,
   pinned to the measured revision. Left: a live test with Akshat's speech (after G1), which
   decides whether its speed outweighs Parakeet's Custom Words boost and the few formatting
   clips. Parakeet TDT v2 and Canary 1B v2 (ONNX) stay behind it.

**Catching up with Wispr Flow (proposed, ranked; Akshat picks; comparison in market-research.md):**

Before all of it: the G1 live test with Local Cleanup on. It costs no building and shows which
gaps matter in real use.

1. **Fit the text at the cursor.** In v0.14.0 (Iteration 102; features.md). Left: a live test
   with Akshat's speech in real apps.
2. **Learn from fixes made in other apps.** In v0.15.0 (Iteration 103; features.md), opt-in. Left:
   a live test in real apps.
3. **Voice Edit without a selection, and saved rewrites.** In v0.17.0 (Iteration 107;
   features.md), saved edits said by name. Left: a live test, and a shortcut for each one if saying
   the name proves too slow.
4. **Everyday reliability.** In v0.15.0 (Iteration 104; features.md). Left: a live test.
5. **Lab test of OpenWhispr's local models** (Text Edit 0.8B and 2B against Spokenly Cleanup 1,
   Ribbon 1 against Parakeet). AGPL-3.0: measure first, then decide whether a separate download is
   acceptable.
6. **Meetings.** Offer to start when a call begins (never automatic), and re-transcribe the
   whole call afterwards for a better transcript; meeting audio is not kept today, so that needs a
   retention choice. Only after a real call has been tested (G2/G3).
7. **Smaller:** website rules by URL rather than tab title; file tagging in Cursor and VS Code
   chats. (The cleanup model already stays loaded, so warming it while speaking would gain
   nothing.)

Left out on purpose: cloud sync, calendar and app connectors, leaderboards and pets, 100+
languages, and meeting summaries or questions (N2, unless Akshat reopens them).

**Other:**

- **Phone (Wispr Flow's iPhone keyboard).** Wispr's keyboard now records by itself once Full
  Access is on and its app has the microphone permission (it began by hopping to its app for each
  session), and it transcribes in the cloud. A local-speech iPhone version would be a native app
  plus a keyboard extension with an on-device English model, sideloaded like the other iPhone
  apps; whether a model fits a keyboard's memory limit has to be measured first. A separate
  project and plan, started only once Akshat decides it, after the laptop app passes G1.

## Rejected ideas

- Muting the microphone in Zoom or Meet only, while dictating (Willow has it): Windows ties an app's
  microphone volume to the whole microphone
  ([Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nn-endpointvolume-iaudioendpointvolume)),
  so the dictation would be silent too, and a crash could leave the microphone muted.
- A hint whenever an administrator window is in front (shortcuts do not arrive there): it would
  show in windows nobody means to dictate into, and a paste into one is explained already.
- Silent auto-learning from edits in other apps: learning without a click
  breaks the opt-in rule. (Offering a word on a click is built: Iteration 103.)
- A separate misheard-form list for Custom Words (Sarvam's `sounds_like`): a History edit already
  offers the exact Word Replacement ("Quinn" → "Qwen") beside "Add to Custom Words".
- Tone by kind through a local model (Wispr's Styles rewrite): Granite changed or padded about
  one dictation in ten in the lab's meaning check, and dictation pastes without a preview. A tone
  change stays available as a voice edit, which previews first.
