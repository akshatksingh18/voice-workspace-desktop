# Voice Workspace features

What this app does now, on top of the code inherited from Handy, and how each feature was
checked. Test results and timings belong in the lab's `../voice-workspace/performance.md` and
`../voice-workspace/setup.md`. Dictation and, since v0.11.0, [notes](#notes)
are released; live [meeting transcripts](#meetings) are built for Windows but not yet released or
live-tested ([product-framework.md](product-framework.md), [plans/meeting-notes.md](plans/meeting-notes.md)). No
restricted Granola/Natively code is used here.

## Active profile

English only, Parakeet Unified EN 0.6B Q8. English is selected explicitly; Roman Hinglish,
translation and AI cleanup are off. The Hindi/Hinglish requirement is superseded; the converter
stays dormant for recovery, and its synthetic tests never proved acoustic or meaning accuracy.

## Implemented behavior

- **Settings (General → Voice Workspace):** _Use full-recording recognition_, _Hindi in Roman
  Hinglish_ and _Warm model on startup_, all off by default. The test profile turns on
  full-recording mode and warm-up, not Roman conversion.
- **Full-recording mode** (`prefer_batch_transcription`) recognizes the whole recording after
  release, with offline VAD and no live preview. It suppresses live streaming and upstream's
  long-form live chunking (`policy.rs`, unit-tested over every model/setting combination). Up to
  v0.12.0 a restart is needed after changing it; from v0.12.1, changing it re-runs the warm-up for
  the chosen path in the background (with warm-up on).
- **Startup warm-up** (`preload_model`) loads the selected model and runs one second of discarded
  silence through the batch or stream path before reporting loading complete. It never opens the
  microphone or stores the result. INFO logs `dictation_warmup_ms`.
- **Idle re-warm:** a dictation that starts after 15 s without use (warm-up on) repeats that
  warm-up in a background thread while the user speaks. It queues on the engine like any other
  run, so a release during it waits rather than fails; a failure only costs the speed it would
  have saved. INFO logs `dictation_rewarm_ms` and `idle_s`, no content.
- **Early phrase recognition** (opt-in `early_chunk_recognition`, no UI toggle; needs
  full-recording mode, VAD on and Model Unload not _Immediately_): a third live decoder beside
  upstream's stream and long-form chunk decoders (`transcription/phrases.rs`). The recorder passes
  only frames its VAD keeps, so frames stopping for 200 ms (after the 450 ms VAD hangover) mark a
  pause. Once at least 3 s is undecoded, that phrase is recognized while the key is still held;
  release decodes only the rest. Phrases join like long-form chunks, unless the pause fell inside a
  sentence: the first side ends at a comma or a word that needs another ("moved to … three
  thirty", "called … dark mode"), or the second starts with a verb or "percent" that belongs to
  the first, or a number was split ("HTTP four … twenty-nine"). Then both sides, up to 20 s, are
  recognized as one piece, because the recognizer ends a cut phrase with a full stop. These
  rules notice 14 of 16 made-up sentences cut at a pause; one of the others needs no joining
  (Iteration 128; not yet live-tested). If the frames seen differ
  from the recording, or a phrase fails, the whole recording is transcribed instead; Escape
  cancels like the other live decoders (a phrase decoding at that moment is stopped by restarting
  the engine worker, so the next dictation reloads the model). INFO logs `early_chunks` counts and
  audio/decode milliseconds, no content. A pause after a
  word that could end the sentence ("Post … gres") can still add a period.
- **Custom Words** reach Parakeet's decoder as vocabulary (`transcribe-cpp` 0.6.0 phrase
  boosting: once the model starts a term, its further pieces gain a fixed bonus; full-recording
  and early-phrase runs, not the live stream), then fuzzy matching after recognition fixes what
  the boost missed; it is skipped only for models that take the words as a prompt (Whisper). Lab,
  `111d0f7f`: boost alone 16/36 terms and no control word changed; with fuzzy matching 29/36, but
  6/12 sound-alike ordinary words became a term ("queen" → Qwen), as before. Since `acd979c3`
  fuzzy matching leaves a single common English word alone (ESDB size 35 list in
  `audio_toolkit/common_words.txt`) but still fixes its case and misheard non-words: 28/36 terms
  and 12/12 controls kept (lab performance.md). Since v0.39.0 it also leaves two or three common words alone when one of
  them is a small word the term does not have: "the rest of the files" had become "the REST API the files" whenever REST API
  was listed. In parts of 8 books, 15 usual terms now swallow everyday words 156 times instead of 912. A prefix fix keeps
  ordinary preceding words when a better suffix match exists ("a post-Gree SQL" → "a
  PostgreSQL"). The test profile seeds PostgreSQL, Kubernetes and REST API at threshold 0.18;
  this is manual, not learning.
  The sound match treats first letters that sound alike as one (C/K/Q, S/Z, G/J; since
  v0.13.0), so "Cuba Ernets" now becomes "Kubernetes" without a Word Replacement while
  "cabinets", "Cuban food" and "Cube nets" stay (Rust tests). A first vowel counts as any vowel
  (`b173518e`): "Alama" → Ollama and "Ukshut" → Akshat; lab Custom Words clips 31/36 terms with
  12/12 controls kept; rare look-alikes such as "Alma" can become a listed "Ollama".
- **Cohere Transcribe 2 Nano in the model list** (`454169f5`; CI- and bench-tested, not
  live-tested): the bundled catalog offers it (catalog entry and benchmark results from
  `@handy-computer/models` 0.5.0), downloaded from Hugging Face at the pinned revision `e964315c`
  like every catalog model, 503 MB at Q8_0; its `cohere_v2` architecture counts as compatible.
  English picks are unchanged (Parakeet Recommended and Faster), so it is a manual choice for a
  live test. Lab (performance.md): about 45% faster than Parakeet on the Snapdragon CPU with
  equal words, 239/254 formatting clips against 243, and Custom Words by fuzzy matching only (no
  decoder boost). A Nano file earlier dropped into `Data/models` now counts as this catalog entry,
  so its old custom id is no longer offered and a selection of it falls back to the first
  downloaded model.
- **Technical & shortcut formatting** (`audio_toolkit/technical_formatter.rs`;
  `technical_formatting_enabled`, on by default, toggle in Settings → Advanced → Transcription):
  - Shortcuts ("left alt space" → Left Alt + Space, "ctrl shift p", "alt f4", "win r", and the
    recognizer's own "Ctrl-Shift-P"), casing commands (`camel case`, `snake case`, `kebab case`,
    `constant case`, `pascal case`, `dot case`), CLI flags ("double dash flag" → `--flag`, "minus m"
    → `-m`, and the recognizer's glued "git commit-m" → `git commit -m` once a program such as git,
    npm or ls is named in the sentence; `55abc7b8`; after `ls`, "law", as both recognizers hear
    "la", is `-la`; `7807bba6`; with a program named, a spoken flag before
    "and", "or" or "of" converts too: "Run git commit dash m and push" → "-m and push", while
    "take ten minus x and y" stays; `52061cd1`), operators ("fat arrow" → `=>`, "double equals"
    → `==`, "logical and" → `&&`), domains and file names ("google dot com", "schema dot json"), and
    developer casing (GitHub, PostgreSQL, REST API, OAuth, JWT, ARM64, NumPy, PyTorch, CI/CD,
    FastAPI), including names written as two words ("type script", "java script", "git hub";
    "which type script" stays; `073074a0`). "The fast API service" is FastAPI only when the
    sentence also names a Python tool.
  - Email addresses and web paths (`aceafb57` and later): "priya dot sharma at gmail dot com" →
    priya.sharma@gmail.com, Indian English "at the rate" and "at sign" → @, "ananya underscore k"
    → ananya_k, "example dot com slash docs" → example.com/docs. A plain "at" becomes @ only when
    the name is joined, is not a common English word (the list Custom Words uses) or follows an
    email cue ("contact sales at …"); "look at google.com", "meet the team at acme.com",
    "contact us at …" and an address followed by a path stay as written.
  - Prose stays: everyday words need a cue before they become a shortcut ("press option 2"), so
    "option 2", "Windows 8", "a new line", "ten minus five", "a fast API" and "snake case for the
    column names" are left alone. Known leftovers: "greater than or equal to" becomes `>=`, and
    bracket words convert even in prose ("close bracket shelving").
  - Evidence: Rust unit tests cover each conversion, prose sentences and the lab's fixtures; the
    lab's synthetic address clips (F21–F28) come out 14/16 as expected (misses are mishearings).
    No live test.
- **Final period** (`ensure_final_period` in `audio_toolkit/text.rs`; v0.11.1 and later):
  English text of at least three words that ends in a letter or digit (or a closing quote after
  one, `read "no parking".`; `e3a6e672`) gets a period, unless its last word looks like code, a
  file, a link, a flag or a shortcut; an email address ends a sentence like a word ("Send it to
  priya.sharma@gmail.com.", `b0d2ed7d`, as Nano already writes it). Unit tests pass in CI at
  `06402781`; on the ARM64 CI build of `a792e976` the synthetic clips that lacked one (14 of 16)
  now end with a period, the two ending in `--release` stay as spoken and the other 43 clips are
  unchanged. Not live-tested.
- **Questions and clock times** (`audio_toolkit/punctuation.rs`, after the final period; English,
  always on; since v0.13.0, CI-tested only): a sentence the recognizer ends with "." gets "?"
  when it opens like a question: an auxiliary before its subject ("Did the build pass", "Can
  you", "Is John", "Is 5"; not "Will Smith"), a question word before an auxiliary ("What is",
  "What time is"), "Why not", "What about", a whole-sentence check-in ("Any questions", "Sound
  good", "Make sense") or a tag ending (", right", ", isn't it"); a short lead ("So", "Hey
  John,") is skipped. "Do it now.", "Have a good day.", "What I mean is …", "Sounds good." and
  "So do I." stay, and so do conditions ("Should you need help, call me"), orders ("Don't you worry") and wishes ("May we never …"; these, "What kind
  of …", "How many … do we" and the comma before "maybe" or "all you have to do is" are on `main`, not released). Styles keep the question mark (Casual drops only a period). An hour in words
  before a.m. or p.m. gets digits ("quarter to three p.m." → "quarter to 3 p.m."; since v0.24.0);
  "which one am I" and "one PM per team" stay. A decimal clock time
  gets a colon ("3.30 pm" → "3:30 pm"; "Thursday at 3.30" → "3:30" when at, around, until, till,
  before or after comes first and the sentence names a day, part of the day or a meeting).
  Versions, amounts with a unit or "$" and percentages stay; a bare price beside a day word
  ("closed at 2.30 on Monday") would still change. Since `62b0972e` (Iteration 32) a time joined
  to am or pm gets a space ("5:30pm" → "5:30 pm"), as the recognizer already writes "10 am"; on
  the lab's 24 synthetic number clips (F29–F40) every one now comes out as expected. The
  recognizer's word time with a colon ("at eleven: thirty") becomes "11:30" when a time cue
  comes first or the sentence is about a time, and no unit follows (`1713a16f`); without the
  colon, as Cohere Transcribe 2 Nano writes it ("The call is at eleven thirty"), only when a cue
  such as "at" or "around" comes right before and the sentence is about a time. Since `b0d2ed7d`
  (Iteration 71) a "but" joining two clauses gets a comma ("the budget is fine but we need" →
  "fine, but we need") when a subject pronoun follows it and at least four words come before it
  in the clause; "nothing but it", "Done but it works" and "fine but the deadline" stay. In eight
  public-domain books 598 of 606 such places have the comma. An opening "If", "When", "Once",
  "Unless" or "As soon as" clause gets a comma before its main clause ("If the build passes we
  can merge it" → "passes, we can") when a subject pronoun and a modal start it three to ten
  words in and no mark comes before; "If you think we can", "When can we meet?" and "If it works
  we ship" stay (in the same books 93 of 133 such clauses have the comma and the rest read as
  well with one). "otherwise" joining a new clause starts a sentence ("merge it otherwise we
  wait" → "merge it. Otherwise, we wait"); "but otherwise I" and "think otherwise" stay. A
  clause that runs on after a word that ends a thought ("late", "today", "done", "home", "good",
  a weekday, …) starts a sentence when it opens with "there's", "it's", "I'm", "we'll", a like
  contraction, "I think" and a pronoun, or a closing "what do you think", and the sentence began
  with a subject pronoun (or "The"/"My" … before "good", "fine", "ready"): "The results look good
  I think we should ship it on Monday what do you think?" → "good. I think … Monday. What do you
  think?" (`b4ac8701`, `359aca82`). "At that time there was", "I'm sure there's" and "So in the
  end what do you think?" stay, and no book sentence changes. A question and a statement that
  run on are split either way round (`d2808409`, `29f1610e`): "… because I'm sick can we move it
  to Friday?" → "sick. Can we" when the recognizer ended the sentence with "?" and it opened with
  a subject, and "Do you want to grab lunch tomorrow I'm free after 12" → "tomorrow? I'm free"
  after an ending word; "Thanks for your help I really appreciate it" and "when you get a chance
  also check" start a sentence too. "I'm sick, can we", "I wonder how can we", "will you not?",
  "Thanks for the help I got" and "a chance to talk" stay; with their commas removed, no sentence
  of the eight books changes.
- **Spoken emoji** (`audio_toolkit/spoken_emoji.rs`, with technical formatting on, English;
  Iteration 128): one of about 60 names straight before "emoji", at the end of a sentence or before
  a mark, types the picture ("Sounds good, thumbs up emoji." → "Sounds good 👍"). Talk about one
  stays as words ("add a thumbs up emoji", "the heart emoji is broken"). On synthetic voices the
  recognizer sometimes misheard the name itself ("party popper"), which then stays as words.
- **Spoken punctuation** (`audio_toolkit/spoken_punctuation.rs`, before Spoken Corrections;
  English, always on; since v0.13.0, CI-tested only):
  - _Marks:_ "comma", "period" or "full stop", "question mark", "exclamation point" or "exclamation
    mark", "colon" and "semicolon" become the mark, replacing the recognizer's own mark beside them,
    and a sentence mark capitalizes the next word, as Wispr Flow documents ("Thanks comma Priya
    exclamation mark" → "Thanks, Priya!"). "Open quote … close quote" ("open quotes", "begin quote",
    and Mac and iPhone's bare "quote" since `80ed1a40`; "end quote", "unquote") wraps the words
    between in straight quotes when both are said, each opening quote with the next closing one
    ("Quote we ship on Friday end quote said the manager" → ""We ship on Friday" said the
    manager."). Parentheses are the technical formatter's ("open parenthesis" … "close
    parenthesis"); a parenthesis holding prose keeps its space ("The fix (see the log)") while "foo
    (x)" and "getUserDetails ()" join. Beyond Wispr's list, from Windows voice typing (`e0e59e20`):
    "ellipsis" writes "..." ("I was thinking ellipsis maybe not" → "I was thinking... maybe not";
    "an ellipsis" stays). A bare "dash" between two words writes an em dash (`96f515eb`: "the
    build passed dash we can ship it" → "passed—we"), as does the recognizer's glued "tomorrow-I"
    for "tomorrow dash I" (Windows voice typing has no plain "dash").
  - _The recognizer's spellings:_ "Kama" and "Kamma" for "comma", "semicol and" for the
    semicolon (`1117e393`); "well-hyphen known" for "well hyphen known" ("well-known"); "issue
    m-we" for "issue em dash we" ("issue—we", only beside another spoken mark, since
    "m-commerce" is a word), and Cohere Transcribe 2 Nano's capitalized "issue M-We" on its own
    (`52061cd1`: when the word opens a clause, such as "We", "But", "So", "I" or "The", so
    "M-Pesa" and "M-Audio" stay). A common word it capitalized after its own break at "Kama." is
    lowercased ("Hi Omar Kama. The tests" → "Hi Omar, the tests"; "Sounds good comma. See you"
    → "Sounds good, see you" since `119dd364`; names stay).
  - _What stays a word:_ a word naming the mark ("remove the comma", "a question mark", "colon
    cancer", "double question mark", "comma separated"); "period", "Kama" and "Kamma" count only
    beside another spoken mark (so "extend the trial period" stays), and a "Kama" and a "period"
    count each other ("Hi Sam Kama can you send the report period" → "Hi Sam, can you send the
    report."), as do two "period"s beside a layout command ("done period new paragraph … tomorrow
    period"; a lone "First line period new line" stays). A dictation's last word "period" counts on
    its own (`119dd364`: "Thanks for the update period" → "Thanks for the update.", which then lets
    an earlier "period" count too), and so does a bare "period" before a word that opens a clause
    (`4609f613`: "Thanks for the update period I will review it tomorrow" → "… update. I will …";
    "I", "we", "you", "please", "let's" and about 20 more), unless the word before makes it a noun:
    "the", "a", "busy", "grace", "trial", "billing" and about 160 more, a capitalized word ("the
    Jurassic period", but not a product name with an inner capital such as "TypeScript";
    `55abc7b8`), a number or a hyphenated one ("a two-week period"). A quote cue without its
    pair ("a quote unquote expert", "send me a quote") or with nothing inside ("called it quote
    unquote a success"). "Dash" counts only beside another spoken mark too, and stays a word after
    "a", "to" or "mad" or before "of", "to", "cam", "by", "the" and the like ("a dash of salt", "had
    to dash to the store", "a mad dash home") or before a short flag ("commit dash m"); of the
    43,164 book sentences, the five uses before "by", "with", "at", "against" and "themselves" led
    to those guards, and it now matches none.
  - _Spoken marks win:_ a dictation that speaks a "period" skips the app's question rule for it,
    as Wispr says spoken marks override automatic ones (`1d6196a5`), and a comma spoken just
    before "new line" or another layout command is kept ("Hi Sam comma new line thanks" → "Hi
    Sam,", then "Thanks" on the next line; `81845b25`), where the recognizer's own comma there is
    dropped, except after a greeting line at the start ("Hi Sam,"; `87aa1e7c`), because Nano
    writes a spoken "comma" itself; none is added when none was written.
  - _Evidence:_ on the lab's 254 spoken-formatting clips (`check_formatting.py`, synthetic speech)
    the `7807bba6` ARM64 build writes 247 as expected (244 with Cohere Transcribe 2 Nano
    selected; per-iteration counts in lab performance.md), all ten em-dash, ellipsis and hyphen clips,
    all 14 layout clips, all ten bare-"quote" clips, both "dash" clips (F79) and all 12
    last-"period" clips (F111–F116, four of them nouns that stay) and all eight mid-dictation
    "period" clips (F117–F120, four nouns that stay) and the glued flags "commit-m", "install-g"
    and "push-f" (F109, F121, F123) included. Left are recognizer word errors ("the first" for
    "I" after a question twice, "ship at", "pass" for "passed" and two address mishearings).
    "Dot dot dot" is not a fixture: the recognizer writes it as one "dot", and it drops words around
    a spoken "em dash" used as a noun ("an em dash between the clauses" → "an M-clauses").
- **Everyday-use additions (v0.12.0 and later; not live-tested):**
  - _Word Replacements_ (the Dictionary page since v0.13.0, Advanced before;
    `apply_word_replacements` in
    `audio_toolkit/text.rs`): exact phrase fixes run before Custom Words, ignoring case and the
    spaces or hyphens between words ("Cuba Ernets" → "Kubernetes"); longer phrases first, an
    empty replacement drops the phrase.
  - _Paste failures are visible_: the text goes to the clipboard and the overlay shows "Not
    pasted — press Ctrl+V" for 3 s (skipped when the overlay is off); the main window still toasts.
  - _Paste Last Dictation_ shortcut (default Alt+Shift+Z, General): pastes the newest dictation
    again once the shortcut's modifier keys are up.
  - _History search_ (title, transcript and delivered text; `%` and `_` match literally); new
    installs keep 100 history entries instead of 5 (existing settings keep their limit).
  - _Status panel_ (beside the dictations since v0.21.0, on General before): ready state with the
    dictation shortcut and the microphone in use (Default shows the system device's name, also in
    the microphone list).
    Rust tests (with new replacement and search tests), Playwright and code quality pass in CI
    (`679d24f5`, `01c264a4`). The ARM64 CI build of `f0cb39cb` ran as a hidden copy with synthetic
    clips: the existing settings gained the new shortcut, a rule added on the Advanced page turned
    "planning call" into "sync", a clip that came out "Cuba Ernets" despite Custom Words came out
    "Kubernetes" with a rule, search found it (any case; `%` literal), and the Status panel named
    the Qualcomm microphone. The notice was checked by sending its event to the overlay page, and
    then widened so its text fits. The paste-last key and a real paste failure are not yet tested.
- **Smaller review fixes (v0.12.1 and later; not live-tested):**
  - _Overlay notices for other failures_ (`OverlayNotice` in `overlay.rs`): microphone access
    off, no microphone, a recording that cannot start, failed transcription and a dictation that
    cannot reach its note each show a 3 s overlay notice, as a failed paste does.
  - _Test microphone_ (Status panel): records 3 s with voice detection off and nothing saved,
    then says whether it heard you, too quietly, too loudly or not at all, with the peak level.
  - _History_ shows each recording's length (from its WAV header) before it is played.
  - _Hindi in Roman Hinglish_ shows on General only when Hindi is a preferred language or the
    option is on. The Models page already groups models by your languages.

    Rust tests (with level-measurement tests), code quality and Playwright pass in CI; the
    Playwright suite (`tests/everyday.spec.ts`, 16 tests at `9ce06084`) also covers the v0.12.0
    screens against a stand-in backend. The ARM64 CI build of `328361dd` ran as a hidden copy:
    General hides the Hindi option and shows Test microphone, a transcribed clip's length (4.9 s)
    shows in History before playing, a path outside the recordings folder is refused, switching
    full-recording mode re-warmed in 380 and 317 ms, and all five notices fit the overlay. The
    microphone test was not run there (it records room audio), and no real failure was forced.

- **Cleanup preset (since v0.13.0; CI pending, not live-tested):** Settings → Advanced →
  Transcription → _Cleanup_ sets the switches below it together. _Raw_ turns off filler removal,
  technical formatting (spoken layout included), spoken corrections and Local Cleanup, keeping the
  words as recognized; the English final period and punctuation fixes stay. _Light_ turns the
  first three on, and Local Cleanup too once its files are downloaded. Any other mix shows
  _Custom_. A new install's defaults read as Light without Local Cleanup; making Local Cleanup
  part of the default waits for Akshat's live test. _Structured_ (since v0.13.2) is Light plus _Paragraphs_
  (Advanced → Transcription, off by default; `audio_toolkit/paragraphs.rs`): a dictation of 60
  words or more with no line breaks gets a blank line before a sentence that opens a new topic
  ("Also", "Next", "Moving on", "Finally", "As for"…) once its paragraph has two sentences; only
  line breaks change, and email layout wins. `cleanupPreset.test.ts` covers the mapping.
- **Cleanup safeguards (since v0.13.2; CI-tested, not live-tested):** a Local Cleanup or AI cleanup answer that
  changes a number, drops a name or adds or removes a "not" is not used; the app's own text is
  pasted (`edit_check::keeps_meaning`). Since v0.13.3 it lets go what the speaker took back or
  repeated: a number or name with a correction word and its replacement right after it ("five,
  actually, seven"; "Mark, or rather, Lisa"), and a phrase said twice; v0.13.2 refuses those too. AI cleanup requests time out after 20 s (5 s to connect)
  and keep the app's text. _Use the original text instead_ in History also undoes a cleanup.
- **Spoken corrections** (`audio_toolkit/spoken_repair.rs`, Settings → Advanced → Transcription;
  English only; opt-in in v0.12.4, on for new installs since v0.13.0; not live-tested). v0.12.4
  has the restating cues, "Scratch that" and the in-place "7 pm, sorry, 6 pm"; the rest (Wispr-style
  Backtrack: "Wait,", follow-on cues, swaps without commas, number-only sentences, "Never mind",
  number words, units, weekdays, false starts) came in v0.13.0. Within one recording, before
  filler removal:
  - _Restating:_ a sentence that opens with "Sorry,", "I mean,", "No wait,", "Wait,",
    "Correction:" or "Actually," replaces the sentence before it when it restates it (two or more
    words shared at its start and end, at most four changed, ignoring "um" and "uh"; "Actually"
    only for a number or a negation). Further cues after the first are skipped ("Wait, no, send
    it to Omar.").
  - _Dropping:_ "Scratch that." drops the sentence before it, and "Scratch that, book the train."
    replaces it, as does the recognizer's comma-less "Scratch that book the train." when both
    sentences open with the same two words. In mid-sentence (`cdde7476`), "Send the report to
    Mark scratch that send it to Lisa." keeps only "Send it to Lisa." when the part after the cue
    opens with the sentence's first word ("We should scratch that off the list." and "Call Sam
    scratch that email him." stay). "Never mind." and "Forget that." on their own drop
    the sentence before when more follows and it was not a question ("Can you send it? Never
    mind. I found it." stays).
  - _Swapping a value in place:_ "7 pm, sorry, 6 pm", "coffee at 2 actually 3" and "four actually
    make it six" swap the number (numbers said as words count: "five thousand", the recognizer's
    "eleven: thirty"); a swapped number keeps the old unit ("5 p.m., actually 6" → "6 p.m.",
    Wispr's own example); a weekday swaps the same way ("Tuesday, actually Wednesday"; with "no"
    before the cue, "Tuesday no actually Wednesday" or "7 no wait 8", since `b0d2ed7d`, or after
    it, "Tuesday wait no Thursday", since `cdde7476`; a new value may bring its own "$": "$50
    sorry $60"), and so
    does a name or month in mid-sentence (`5379bff9`: "flying to Boston, sorry, Denver",
    "invite Priya, or rather Maya, to the call", "moves to March, I mean April"; only after a
    lowercase word, with "I mean", "or rather", "no wait", "correction" or "sorry" plus a comma,
    so "Thanks John, sorry I missed your call" stays; over the 43,164 book sentences it changed
    one, itself a correction: "Christianity, or rather Christians"). A
    sentence that is only cues and a number ("Actually, wait, 11:30.", "No, 6.", "No, six
    thousand.") replaces the last number of the sentence before, keeping its unit unless a new
    one is said. A cue inside a sentence ("7pm sorry, let's meet at 6 pm", as the recognizer
    often writes it) works only for a number or a negation.
  - _Clock times and what follows them_ (since v0.22.0): "at quarter to 2 p.m. today. Sorry, quarter
    to 3 p.m. today." (reported from real use), "half past 2", "ten past 3" and ranges ("2 to 3
    p.m., sorry, 3 to 4 p.m.") swap whole. Words after the new number are fine when they repeat the
    sentence's own ("today") or only say when ("3 p.m. tomorrow"); a small word may be said again
    ("at 2, sorry, at 3"); and the period of "p.m." no longer ends a sentence that goes on. A
    greeting stays: "Hi Sam, let's meet at 2. Sorry, let's meet at 3." keeps "Hi Sam,". A number
    after a question is swapped for "Sorry", "I mean", "or rather", "no wait" and "make it", not
    for "No" or "Actually", which may be answers. In 17,582 paragraphs of seven public-domain books
    these rules changed nothing the earlier ones did not.
  - _Anything that lines up with what it corrects_ (`audio_toolkit/aligned_repair.rs`; since
    v0.23.0): days and parts of the day ("Tuesday. Sorry, Wednesday.", "tomorrow at 2.
    Sorry, today at 3."), noon and midnight, dates ("March 3rd, sorry, March 5th"), amounts ("$50.
    No, $60."), "to John, no, to Jane", "he is, sorry, she is", and one ordinary word between or
    after words that agree ("the red one, sorry, the blue one"). "I meant", "Oops", "Whoops", "My
    bad", "Actually, let's make it 3" and "Not 2, 3." count as cues. As its own sentence the
    correction must be only the new words, so "Sorry, Wednesday works better for the team." stays;
    so do "I gave it to John. Sorry, Jane." (it may be said to Jane) and "Is it Monday? No,
    Tuesday." In the seven books it changed nothing, and one false change of the older rules
    ("a very quiet one, no one being present") is gone.
  - _Correcting the last dictation_ (`correct_last.rs`; Windows; since v0.23.0): with
    Spoken Corrections on, a new recording that says "Sorry, quarter to 3" changes the text just
    pasted by the same rules, and "Scratch that" on its own removes it. It works for two minutes, in
    the same window, while that exact text still stands right before the cursor; the app highlights
    it and pastes over it, so Ctrl+Z brings it back. Otherwise the words are pasted as said.
    _Correct the Last Dictation_ under Advanced turns it off. The box is read under the limits of
    fitting a paste, and the last text is kept in memory only. Checked against a standard Windows
    text box and a rich one (24 cases); not live-tested in everyday programs.
  - _Commands for the last dictation_ (`last_commands.rs`; since v0.24.0), each a recording
    of its own under the same limits: "Scratch the last sentence" (or word, or "the last two
    words"); "Correct Maria to Priya"; "Wednesday, not Tuesday"; "Change Tuesday to Wednesday" for
    days, months and times only; "Make that a question", "all caps", "lowercase", "a list" or "a
    numbered list" (one sentence a line); "Put that in quotes"; "Capitalize project falcon". Words
    to swap must stand in the last dictation exactly once. A notice then says what Ctrl+Z does. "Delete that",
    "Undo that", "Change red to blue" and "Replace axios with fetch" are typed as said: people say
    those to a coding assistant. Rust tests cover them; not live-tested.
  - _False starts without a cue_ (`9c1e8da5`): "Let's meet at the, let's meet in the lobby."
    and "I want to, I want to ship it today." keep only the restart: the sentence's first two
    words come again within eight words, right after a word that cannot end a thought ("the",
    "to", "of", "with", …), and no comma comes before that word. Repeats said on purpose ("Turn
    it on, turn it on now.", "Check the logs, check the metrics") and prose such as "The same
    Sydney, with the same luck." stay. Before building it, the rule was run over 43,164
    sentences from eight public-domain books and the lab's 2,365 saved outputs: with the comma
    condition it changed none of them (two book sentences without it). When the recognizer
    capitalizes the restart ("Let's meet at the Let's Meet in the lobby"), the repeated words keep
    the abandoned start's lowercase spelling (`97deb434`; messy clip M05, both voices).
  - _A correction without a full stop_ (Iteration 127): "Deploy to production I mean deploy to
    staging" → "Deploy to staging", with "I mean", "sorry", "no wait" or "or rather", when the
    words after it repeat the ones before it (three or more) and change only the last.
  - _Everyday corrections_ (Iteration 128): a name, a day or a count changed with no marks at all
    ("Send it to John I mean Sarah.", "Monday no Tuesday.", "three copies, actually four."), a
    second noun phrase with the same opening word ("the design doc, sorry, the test plan"), a
    direction ("turn left, sorry, right"), a dropped or added "not", and amounts with seconds,
    currencies, lengths and file sizes. A question begun twice ("Did the build, did the build
    pass?") and a small word said twice ("send me the the report", "two two thousand") keep one
    copy. "5 kilos. Sorry, 5 dollars." stays as spoken: the units do not match. "The blue one,
    scratch that, the red one" also stays, because "scratch that" is a command of its own.
  - _A thought started again in other words_ (Iteration 126): "So I am looking for something like
    So I'm looking for a pattern where …" keeps only the restart. "I am" and "I'm" count as the
    same words, and "So" may be said only once. When the restart says three or more of the
    start's words again, the start may also end in a word like "like", "about" or "should"; with
    four or more it may be twelve words long and, where the recognizer wrote a capital in
    mid-sentence, end in any word ("Can you send me the report Can you send me the slides?"). A start
    that got a period of its own goes too when it ends in "the", "a", "my" or "something like"
    ("Let's meet at the. Let's meet in the lobby."). An opening said twice keeps one copy ("I
    think I think we should go"), across a comma or period too when it says nothing yet ("I think.
    I think we should go", "can you, can you"). Joined clauses ("I want to eat and I want to sleep", "What you
    see is what you get") and "I know I know" stay. Over 119,156 sentences from 14 public-domain
    books and the lab's 4,052 saved output sentences it adds no change; with every comma taken
    out of the books it adds 20, nearly all of them repeated openings.
  - _A thought broken off anywhere_ (since v0.39.0; not tried with a real voice): the words come again and go on, at the start, in the middle or across a
    period, and only the last try stays: "It was busy during the, during the week before the launch", "we can, we can ship it",
    "I need a plan where I need a plan which is about money", "I need a new plan. I need a new plan which works", "The problem with this page is that, the problem with this page is the color". It is one rule
    over kinds of words, not a list of sentences (`find_restart` in `spoken_repair.rs`). A comma or an "uh" must show the break;
    without one only a longer repeat counts. Meant repeats stay: "the more I see, the more I like it", "very, very good", "where
    there's a will, there's a way", "We live in a world where we live in a bubble", "Take the big one, the big one is better". On
    27,053 broken-off sentences from real phone calls it makes 36% exactly right (2% before) and it wrongly cuts in about 1 of 200
    others at most (most of those are real stutters nobody had marked). In 56,829 book sentences it changes 14 paragraphs. A second try in other words ("a
    community center, it's a community hall") is not caught; Local Cleanup catches some of those (performance.md).
  - _Repeats that are meant, and more slips_ (on `main`, not released; not tried with a real voice): found by running every text rule over two million
    everyday sentences (performance.md). Kept: a clause after "when", "if" or "whatever" ("When it rains, it rains"), chains ("a friend of a
    friend of mine"), "the truth, the whole truth", "sometimes they want to, sometimes they don't", "what he said … what he said",
    and "After 8 pm, no one answers" (no correction). Now also fixed: two corrections in a row ("Monday, no, Tuesday, no, Wednesday"),
    phone numbers ("555 0123, sorry, 555 0124"), "or actually", "the problem is is", "he he", "it's it's", and a
    noun made more exact after an "uh" ("the store, uh, the grocery store").
  - _Repeated phrases_ (`3893c9e5`): a two-to-four-word phrase said twice in a row that ends on a
    word that cannot end a thought keeps one copy ("we need to we need to finish" → "we need to
    finish", "one of the one of the"); a two-word phrase must start with a small word, and "the
    the", "from time to time to see", "Turn it on turn it on now" and "round and round" stay. It
    changes none of the 43,164 book sentences; among the lab's outputs only messy clip M02.
  - _What stays:_ any other cue with no comma after it ("Sorry I missed your call"), a cue before
    something else, an answer to a question ("Is it 9? No, 10."), and look-alikes such as "I actually enjoyed the
    talk", "Wait for the build", "No, thanks" and "I'll scratch that idea".
  - _Recovery:_ History stores the corrected text, the recording and, when a correction changed
    something, the words as they were without it (same cleanup otherwise) in a nullable
    `uncorrected_text` column, added without raising the schema version so older builds still
    open the database; History's "Show the original text" button ("Show what you said before
    Spoken Corrections" in v0.12.4) shows them, a note keeps them as the dictation's raw text, and
    file transcriptions and retries keep them too. Each run logs "Spoken Corrections: corrected
    (or nothing to correct) in N ms", without the text.
  - _Evidence:_ Rust tests cover the lab's C01–C08 (both forms of C02), the recognizer's wording of
    them and of the F-series clips, other repairs and the look-alikes. Lab F41–F58 (13 repairs, 5
    look-alikes, synthetic speech): 36/36 on `bca76df4` (26/36 on `b173518e`, before number words,
    the comma-less "Scratch that", the carried unit and weekdays). F59–F68 (6 false starts, 4
    deliberate repeats): 20/20 on `9c1e8da5`, where `bca76df4` kept every false start. Hidden copies
    of the `6b5cefca` build returned all eight C01–C08 clips as expected with the switch on and
    unchanged with it off; the `1d89b613` build stored the words said for C01, C03 and an "Um, …"
    variant (none for C06) and History showed them. The dictation path that saves them is covered
    only by CI, not a live recording. Playwright checks the switch is saved (as is the Technical &
    Shortcut Formatting switch, which had no save command before) and History's button.
- **Dictionary, learning from edits, usage and the Saved filter (since v0.13.0;
  not live-tested):**
  - _Dictionary_ page holds Custom Words and Word Replacements (moved out of Advanced). A rule can be edited in place (Edit fills the boxes; Save writes over it, Esc
    cancels), and a filter box appears above eight rules.
  - _Edit in History_ (pencil): the delivered text can be corrected; History keeps what the app
    first wrote in `uncorrected_text` (a second edit keeps the first original), shown by "Show the
    original text". With AI cleanup the processed text is edited and the recognition kept.
  - _Learning from a fix_ (`history/learnFromEdit.ts`): after an edit, each replaced run of up to
    four words (not a pure addition, deletion, punctuation or sentence-start capital, and not a
    phrase that already has a rule) is offered as "Always write “X” for “Y”", at most three. Only a
    click adds the Word Replacement; nothing is learned silently. (Fixes made in other apps have
    their own opt-in, _Suggest words I correct in other apps_ below.) When the fix writes a name or term over a mishearing ("readies" → "Redis", "Akshit" →
    "Akshat", "cuba ernets" → "Kubernetes"; one or two words, each capitalized, starting with a
    letter that sounds like the misheard one (a first vowel counts as any vowel, as in Custom
    Words: "Ukshut" → "Akshat"), not only a sentence start's capital, not a Custom
    Word yet), the prompt also offers "Add “Redis” to Custom Words", which catches the
    recognizer's other spellings too, like Wispr Flow's auto-learned words but only on a click
    (since v0.13.0; bun and Playwright tests).
  - _Last 7 days_ on the Insights page (the Status panel before v0.21.0; today and the six local days before it): dictations (not
    file transcripts) and delivered words that History still keeps, a bar of words for each day
    (Wispr Flow's Insights), the speaking speed in words a minute from the recordings still kept
    (pauses count as time; shown once they add up to 30 seconds), and the minutes saved against
    typing at 40 wpm versus that speed (150 until it is known). _Most dictated into_ names the
    three programs that got the most words that week, from History's program names (matched
    regardless of case; entries without one are left out). _Meetings, last 7 days_ (since v0.30.0)
    adds how many meetings there were and their minutes, when there were any.
  - _Saved_ filter in History, combined with search (`saved = 1` in the query).
  - _Export_ in History writes the entries the page shows (its search and Saved filter) to a
    Markdown file the user picks: a heading per entry with its local date and time, the source
    file and "saved", then the delivered text; newest first, entries without text left out.
    Nothing matching shows a notice instead of a save dialog; the button's tooltip says so.
  - _Delete shown_ in History deletes every entry the page lists (its search and Saved filter;
    saved entries included) and their recordings, after a confirmation that gives the count;
    transcriptions of them are stopped first, and the rows go in one transaction. If the count
    changed while the dialog was open (a dictation arrived), nothing is deleted and a notice says
    to try again.
  - _Undo_ (since v0.31.0; `historyDelete.ts`, `removeFromList.ts`): the message after deleting one
    dictation has an Undo for 8 seconds. Until then the entry is only hidden; then its text and
    recording are deleted for good, and quitting the app within those seconds keeps it. _Delete
    shown_ and _Export_ first finish a deletion that is waiting. Removing a Custom Word, Word
    Replacement, Snippet, Saved Edit or a program's style has an Undo too, which puts it back in its
    place unless the same one was added again.
  - _App name_ in History (Windows and macOS): each dictation records the program in front when it stopped
    ("Slack", "WINWORD"; the executable name only, never the window title), shows it beside the
    time, and History search and Export include it ("· in Slack"). Files and Quick Notes have
    none; older entries stay blank. The same single read feeds Styles when they are on.
    Clicking the name opens _Style for …_: a list of the four kinds with the one it is sorted
    into now (own apps first); saving adds or changes it under Your own apps and sites. A
    browser gets no list (its site decides), a full list (50) cannot take a new name, and a note
    says when Styles are off.

  Rust tests (saved filter, editing, usage), a bun test of the suggestions and Playwright (the
  Dictionary page with rule editing, the Saved filter, an edit that offers and adds a rule, the
  usage row) are added; their CI result is recorded in [ROADMAP.md](ROADMAP.md).

- **Snippets, dictionary files, pasted rules, restoring the original and per-app Style (since
  v0.13.0; not live-tested):**
  - _Snippets_ (own page since v0.21.0, on Dictionary before): a dictation that is only a saved cue ("my address", ignoring
    case, punctuation and an "um") writes the saved text as typed, line breaks included; it is
    checked first in the text pipeline and skips every later step. A cue inside a longer sentence
    does nothing unless the snippet is marked "inside a sentence", which only a cue of two or
    more words allows: the cue is then swapped for the saved text as the last pipeline step,
    after formatting and the final period. Cues that read the same are refused, naming the
    snippet already saved (`update_snippets` drops repeats). `{date}`, `{day}`, `{time}` and
    `{isodate}` in the saved text are filled with the local date and time when it is written
    (`{date}` as "Month D, YYYY", `{day}` as the weekday name, `{time}` as "3:05 PM", `{isodate}`
    as YYYY-MM-DD); other braces stay as typed.
  - _Export_ and _Import_ (Dictionary page) save Custom Words, Word Replacements, Snippets and
    Style's own apps and sites as one JSON file (version 2; version 1 files still import) and add
    a file's new entries, keeping what is already there (words compare without case, rules by the
    phrase heard, snippets by cue, apps and sites by cleaned name, up to 50); the toast counts
    what was added and skipped. _Import_ also reads a word list saved as CSV or text, one word or
    `misspelling,correction` a line (the format Wispr Flow imports; since v0.15.0). Files over
    2 MB and JSON files not marked as a Voice Workspace dictionary are refused.
  - _Daily goal_ on Insights (since v0.23.0): a number of words to dictate each day and
    how far today has come; off unless chosen.
  - _All time_ on Insights: dictations and words History keeps, and the run of days with a
    dictation up to today (or yesterday), split at local midnight.
  - _Custom Words_ take several words at once, separated by commas, semicolons or line breaks;
    a word already there in any case is skipped and counted. A filter appears above 20 words.
  - _No-sound warning_ (overlay): if the microphone sends only silence for 3 seconds after
    capture starts, the overlay shows "No sound from the mic yet" instead of the waveform until
    sound arrives. The level meter's floor is below normal room noise, so only a muted or dead
    microphone should trigger it; with the overlay off there is no warning.
  - _Add to Custom Words_ in History: selecting one to three words in an entry offers a button
    that adds them, unless they are already there.
  - _Paste several_ Word Replacements, one `heard -> written` line each (also `→`, `=>` or a tab);
    lines without a separator and phrases that already have a rule are skipped and counted.
  - _Use the original text instead_ in History puts back what the app first wrote, undoing edits,
    Spoken Corrections and a style. _Ctrl+F_ focuses History search.
  - _Style_ page (Wispr Flow's Styles; off by default, Windows and macOS): when dictation stops,
    the app in front is sorted into personal messages, work messages, email or other (by its
    executable, and for a browser by the site name in the tab title; on macOS the app comes from
    NSWorkspace and the title from Accessibility, which pasting already needs, and macOS names
    such as Microsoft Outlook, Mail, MSTeams, zoom.us, Messages and Safari are known; the macOS
    path is CI-built only, not tested on a Mac), and that kind's style is applied before
    pasting and saving to History: Formal (as written), Casual (no final period), Very casual (also
    no sentence-start capitals, keeping "I", names in capitals or mixed case, Custom Words and
    replacement targets) or Excited (the final period becomes "!"). Ellipses and abbreviations such
    as "p.m." keep their dots. Notes and Snippets are never styled. The window title is never
    stored, and neither it nor the app name is logged (the log says only "Style: Casual for work
    messages"); History keeps the program name (see _App name_). _Your own apps and sites_, under
    the switch, puts an app (its program name, such as `notion`) or a site (a name in the browser
    tab title, such as `google docs`) into a kind; these come before the built-in lists, and each
    kind's description lists them. Names are lowercased, a folder and `.exe` dropped, duplicates
    refused; at most 50 of 60 characters. Only names typed there, or set from History, are saved.

  Rust tests (snippet matching, inline snippets, snippet fields and the pipeline, dictionary
  merge, all-time totals and the streak, app kinds, own app assignments, the four styles), a bun
  test of pasted rules and Playwright (Snippets, pasted rules, restoring, Ctrl+F, the Style page
  and own apps, import and export, adding a selected word, several Custom Words, the All time
  row) and bun tests of adding several words and the no-sound check are added; their CI result
  is recorded in [ROADMAP.md](ROADMAP.md). The foreground-app reading
  is Windows-only code, compiled by the Windows ARM64 build (`99c5c6b7`); it has not run against
  real apps yet.

- **Email layout** (`audio_toolkit/email_layout.rs`, since v0.13.0, `5d4c4adc`; not
  live-tested; on with technical formatting): as Wispr Flow's Email style does, a dictation that
  opens with a greeting naming someone ("Hi Sam,", "Dear Priya,", "Hello team,", or "Good morning"
  alone) and ends with a sign-off ("Thanks, Alex.", "Best regards, Alex.", "Thank you.") is laid
  out as greeting line, blank line, body, blank line and sign-off, with the name on the line below
  it. In an email app (when the Style page sorts it) the greeting alone is enough. Text already
  laid out by spoken commands, a greeting naming no one ("Hey, that's great"), a sign-off inside a
  sentence ("send it by Friday, thanks") and "Hi Sam, … Thanks, Sam." (which thanks the reader,
  kept on one line) are handled as written. Lab F125–F130 (12 synthetic clips, two that stay):
  12/12 on the `5d4c4adc` ARM64 build; the email-app path is covered by Rust tests only.
  - _Said without pauses_ (`694da749`): "Hey Sarah just wanted to follow up on the proposal can
    you send the numbers by end of week thanks John." is laid out too (a greeting with one name
    and no comma, a sign-off with a name and no mark before it), and the question run on inside
    the body gets its own sentence ("proposal. Can you send … week?"). "Hey Sarah is here",
    "at Best Buy" and "I wanted to say thank you Alex" stay. Lab messy clip M07 on both voices.
  - _Names after a greeting or sign-off_ (`3bd65ef3`, English, on with or without technical
    formatting): a name the recognizer wrote in lowercase right after "Hi", "Dear" or "Thanks,",
    or after a closing sign-off, gets its capital ("Thanks, priya!" → "Thanks, Priya!"); a
    common English word ("Hi everyone", "Thanks, guys") or a word such as "bro" or "lol" stays.
- **Spoken layout (v0.12.2 and later; not live-tested; part of the technical formatter):**
  "new line", "new paragraph" and "bullet point" (or "new bullet") become a line break, a blank
  line and a "- " list item. The recognizer's commas and periods around the command are dropped,
  the next word gets a capital, list items lose their final period, and a command at the start or
  end adds nothing. "The first bullet point", "a new line of" and similar prose stay as spoken.
  With the Direct typing paste method a line break is typed as Enter. Formatter tests pass in CI
  (`07b014ca`). Lab F88–F94 (14 synthetic clips: a greeting, paragraphs, bullets, three lines,
  and "a new line of products" and "the first bullet point" kept as prose) all come out as
  expected on `38223d5a`; before it, a spoken comma before "new line" was lost and two
  "period"s beside "new paragraph" stayed words.
- **Spoken numbered lists** (`audio_toolkit/numbered_list.rs`, first step of the technical
  formatter; since v0.13.0, CI-tested only): markers counting up from one become "1. …"
  lines after the lead-in, which gets a colon, as Wispr Flow documents. "number one … number two"
  needs two items; the digits the recognizer writes for "one … two … three" and "first … second
  … third" need three. The recognizer's joining commas, a trailing "and" and item periods are
  dropped and each item gets a capital ("Shopping list number 1 Milk number 2 Eggs" → "Shopping
  list:", "1. Milk", "2. Eggs"). Number words alone ("one apple, two pears"), a lone "number one",
  "the first day", "came in first" and "first of all" stay as spoken; the final period is not
  added after a numbered last item. The text after the last item stays in that item.

- **Quick note shortcut (v0.12.2 and later; not live-tested):** a separate key
  (default Alt+Shift+N, General; same hold or toggle behavior as dictation, with Escape to cancel)
  dictates into the note titled "Quick notes" instead of pasting. It uses the newest such note
  outside the trash and makes one if there is none (`NotesStore::find_or_create`); each dictation
  goes on its own line and is kept as transcribed, like any note dictation. The overlay then shows
  "Added to Quick notes" for 3 s. A Rust store test and the Playwright settings check pass in CI;
  in the hidden ARM64 copy of `07b014ca` existing settings gained the shortcut, General lists it
  and the message fits the overlay. The shortcut itself was not pressed (that needs the keyboard).

- **Fit the text at the cursor (Windows; on by default; since v0.14.0, not live-tested):**
  just before a dictation is pasted, the app reads up to about 12 words before the cursor and 3
  after it (`cursor_text.rs`, Windows UI Automation) and fits the paste to them: a space where one
  is missing, a lowercase start when it continues a sentence, and no final period in the middle
  of one. A capital is dropped only from a common English word that is not a taught word, a title
  or the start of a name ("New York"); laid-out text with line breaks only gets its space, and a
  snippet is written exactly as saved. History and a copy keep the dictation as its own sentence.
  An empty box, a new line, an app that does not expose its text or a read over 250 ms changes
  nothing. With Local Cleanup on, a text its gate sends also carries the cursor's line, so the
  model can use it; an answer the guard refuses is asked again without it.
  - The switch and _Never read these apps_ are on the Style page. Password boxes, terminals,
    password managers and Remote Desktop are never read; what is read is never logged or saved
    ([security.md](security.md)). Paste method None reads nothing.
  - Checked: rules in CI and on the laptop, and the reader on native Windows text boxes and a
    browser page (2–11 ms). The open Edge, Claude and ChatGPT windows expose their text; Wispr
    Flow's does not. In a bench copy of the ARM64
    build the switch and the list saved. Not checked: a spoken dictation into a real app.
- **Suggest words I correct in other apps (Windows; off by default; since v0.15.0, not
  live-tested):** a switch on the Dictionary page. After a dictation is pasted, the app looks at that
  same box again once a second for up to two minutes (`learn_fixes.rs`, with the reader above).
  When a name was written over a mishearing in the pasted words ("readies" → "Redis"), the
  Dictionary page shows "You changed “readies” to “Redis”" with _Add “Redis” to Custom Words_ and
  _Don't suggest_, and its tab counts the words waiting. Nothing is added without a click, and
  a word turned down is not offered again.
  - What counts: one or two words, each with a capital that is not only the sentence's, spelled
    much like the up to four words they replaced and starting with the same sound; not a common
    word, a day or a month, an address or a path, and not a Custom Word yet. Two looks in a row
    must show it, so a half-typed word does not count. A fix still counts when the message is sent
    right after, if it stood for two looks (about two seconds).
  - Not followed: the boxes and apps the cursor reading leaves out, boxes with over 10,000
    characters, and more than four pastes at a time. A box that is slow to answer is read less
    often. At most 20 words wait; the oldest makes room.
  - Checked: rules in CI and on the laptop; the reader on an Edge test page with four kinds of
    box, where both fixes were found after the message was sent, the box was removed or its text
    redrawn, and the password box was refused (about 2 ms a look; 67 ms at 18,000 characters,
    hence the limit). Not checked: a spoken dictation corrected in a real app.
- **Everyday reliability (since v0.15.0, not live-tested):**
  - _Backup Microphones_ (General → Sound, shown when a specific microphone is chosen): up to five,
    used in order while the chosen one is not connected, before the system default; meetings use
    the same order. The choice is kept while it is unplugged (it used to be reset to Default) and
    is used again the next time the microphone opens. The Status panel and the microphone list say
    when the chosen one is not connected and what stands in. A microphone unplugged in the middle
    of a recording: see _Going on after a lost microphone_ below.
  - _Say "Send it" to Send_ (Advanced, off by default; `spoken_send.rs`): a dictation that ends
    with "Send it" as a sentence of its own is pasted without it and the Auto Submit key is
    pressed. Said alone, it only presses the key. Inside a sentence, or with no pause before it,
    it is typed. History's _original text_ keeps the words.
  - _Paste Where I Started_ (Advanced, Windows, off by default; `target_window.rs`): the window the
    dictation started in comes back to the front for the paste. If it was closed or does not come
    forward, the text goes to the clipboard with the "not pasted" notice.
  - _Administrator windows_ (Windows): Windows drops keys sent to a program run as administrator
    without an error, so the app no longer reports such a paste as done; the text goes to the
    clipboard and the overlay says "Admin window — press Ctrl+V". Shortcuts do not reach the app
    either while such a window is in front, so this shows for a dictation started elsewhere and for
    the tray's paste-last.
  - _Add Highlighted Word_ shortcut (default Alt+Shift+W, Dictionary page; `add_word.rs`): copies
    the selection, puts the clipboard back and adds it to Custom Words when it is one to four words
    on one line. The overlay says whether it was added, was there already or is not a word.
  - _Mouse buttons as shortcuts_: the middle and side buttons can be recorded like a key and are
    shown by name. The app in front does not get a button used this way. Needs the default Handy
    Keys keyboard mode. Caps Lock can be recorded too; while it is a shortcut, Windows does not get
    the key (from the library's code; not tried by hand).
  - Checked: rules in unit tests; "send it" on 20 synthetic clips (all 8 spoken after a pause came
    out as a sentence of their own, none of the others triggered); bringing a window back from
    behind another (98 ms) and from minimized (121 ms). Not checked: speech, a real microphone
    unplugged, or a real mouse button.
- **Nothing lost, less noise (since v0.16.0, not live-tested):**
  - _No sound lost while the computer is busy_ (since v0.34.0): Windows holds up to half a second of
    microphone sound for the app, more than its default, so a short stall no longer cuts words. Measured with the
    recorder library; the app's own microphone test also works with it. Not yet tried with a dictation.
  - _Going on after a lost microphone:_ when the microphone fails or is unplugged during a
    dictation, the app keeps what it heard and goes on with the next microphone in the order above
    (up to five times in one recording). If none opens within about two seconds, the dictation can
    still be stopped and transcribed as far as it got, with the missing-microphone notice.
  - _Dictations survive a crash:_ while recording, the audio is also written to
    `recordings/unfinished-*.pcm` (`unfinished_audio.rs`), saved every second and deleted when the
    dictation is done or cancelled. One left behind by a crash or power cut becomes a History entry
    at the next start and is transcribed there; it is not pasted anywhere.
  - _Other Sound While Recording_ (General → Sound; was Mute While Recording): leave it, turn it
    down to a fifth (Windows; `lower_audio.rs`) or mute it. The volume comes back at the stop, unless
    it was changed by hand meanwhile.
  - _Word for Word_ shortcut (default Alt+Shift+X, General): one dictation without text cleanup, so
    fillers, restarts and spoken corrections stay in. Custom Words, Word Replacements and Snippets
    still apply; Styles and AI cleanup do not.
  - _Accidental taps:_ a recording under three seconds with no words in it is no longer kept in
    History.
  - Checked: rules in unit tests; on the ARM64 laptop, turning the sound down (12 ms) and back
    (3 ms). Not checked: a real microphone unplugged, a real crash, speech.
- **Less retyping (since v0.16.0, not live-tested):**
  - _Spell names as in the box I'm typing in_ (Dictionary page, Windows, off by default;
    `box_names.rs`): when a dictation starts, up to 40 names in the text box in front ("Hi
    Siobhan") count as Custom Words for that dictation only. It reads the box as the cursor
    reading above does and skips the same boxes and apps; common words, links, addresses and
    anything with a digit are left out; nothing is saved. Not used for notes or voice edits.
  - _Fix Highlighted Text_ shortcut (default Alt+Shift+G, Advanced → Experimental): the Voice Edit
    Model corrects the selection's spelling, grammar and punctuation without a spoken instruction,
    always through the voice edit's card. An answer that is a different text (the model obeyed the
    selection or answered it) is refused. It misses some mistakes: 13 of 14 and 8 of 12 synthetic
    texts came out right (the lab's performance.md).
  - _Save Highlighted Text_ shortcut (default Alt+Shift+S, Snippets page; `add_snippet.rs`):
    opens the selection as a new snippet there; it is saved once it has a cue.
  - _Copy a Recent Dictation_ in the tray menu: the last dictations by their first words; a click
    copies one.
  - _Long files_: a file over two hours is transcribed only after a yes, when its length can be
    read from its header.
- **Fewer dead ends (since v0.17.0, not live-tested):**
  - _Meetings go on after a lost device:_ when the microphone or the output in use goes away, the
    app tries to open it again every second for up to ten minutes, on a backup or the default
    device if it does not come back. The missing time shows as one gap that grows until then.
  - _Dictating during a meeting:_ words said into a dictation, a note or a voice edit do not
    appear as "You" in the meeting; "Others" goes on.
  - _Saved Edits_ (Advanced → Experimental): an instruction kept under a short name. Saying only
    the name after the Voice Edit shortcut ("polish", "polish this please") uses it
    (`voice_write.rs`).
  - _New text by voice:_ with nothing selected, a voice edit that asks for text ("write a short
    reply saying Monday works") writes it, and the card offers Insert or Discard. A request that
    points at a selection ("make this shorter") still says nothing is selected. The model may only
    use what was said; placeholders such as "[Your Name]" and an unasked subject line are taken
    out, and a number or name from the request that changed or went missing is listed under
    _Check:_. With the overlay off it goes to the clipboard, never straight into the app. 9 of 12
    synthetic requests came out right (the lab's performance.md). Some editors, such as VS Code,
    copy the whole line when nothing is selected, so there it edits that line.
  - _Search by any word:_ when no note or meeting has every word searched for, those with the
    most of them come first. Small words such as "the" are ignored then.
  - _Locking the screen_ (Windows) ends a recording within about two seconds, since the key-up
    never arrives; its text goes to the clipboard and History, not into a window.
  - Checked: rules in unit tests, the page tests. Not checked: a real device unplugged in a
    meeting, a real screen lock, speech.
- **Notes in meetings, games left alone (since v0.18.0, not live-tested):**
  - _Your own notes in a meeting:_ a text box under the transcript, during the meeting and after.
    It saves itself as one ordinary note named after the meeting, so it is on the Notes page too
    and stays there when the meeting is deleted. The Markdown export puts it above the transcript.
  - _Correct a transcript:_ the pencil on a block of a finished meeting. Enter saves, Escape
    leaves it; copy, export and search use the corrected words.
  - _Pinned notes:_ the pin in the list keeps a note at the top, and _Keep Notes_ never moves it
    to the trash. Moving it there by hand unpins it. Pins are a table of their own (`note_pins`),
    not a new database version, so an older app still opens `notes.db`.
  - _No shortcuts in these apps_ (General, Windows and macOS): program names such as a game's.
    While one is in front every shortcut does nothing, except stopping or cancelling a recording
    already running (`shortcut/handler.rs`). The key press itself may still not reach that
    program. Commands from other programs (`--toggle-transcription`) are not held back.
  - _Mic lost some sound:_ shown after a recording of 3 seconds or more that holds less than 70%
    of the sound its length should have. Some Bluetooth headsets on Windows do this without an
    error. The text is pasted as usual (`audio/sink.rs`).
  - _Closing the window_ stops a recording playing in History.
  - Checked: rules in unit tests, the page tests, and all but the shortcut block and the
    lost-sound rule by hand in a bench copy. Not checked: a real game, a real Bluetooth headset, a
    real call.
- **Local Cleanup (experimental, off by default; since v0.13.0, CI-tested and bench-tested
  only):** Advanced → Experimental → Local Cleanup sends dictation that the messy-text gate flags
  (fillers, spoken corrections, false starts, small words said again, run-ons; `audio_toolkit/cleanup_gate.rs`) to
  Spokenly Cleanup 1 by Spokenly on a llama.cpp server (`local_cleanup.rs`). When llama.cpp
  (`llama/llama-server`) and `cleanup-1-q8_0.gguf` are in the data folder's `local-cleanup/`, the
  app runs the server itself (`local_cleanup_server.rs`): a free loopback port, a random API key
  passed in the environment, no web page, slot monitor, logs or network access, started when the
  setting is on and stopped when it goes off or the app quits; on Windows a job object also ends
  it if the app crashes. The model loads in about 2 s; a dictation before that keeps its text. Since v0.34.0 the server keeps
  no earlier dictation: before, it collected them in memory, about 17 MB each.
  Without those files it uses a server started by hand on `127.0.0.1:8189`. The **Local Cleanup
  Files** row below it downloads them only on a click (`local_cleanup_install.rs`, Windows ARM64
  and x64): llama.cpp b13341's CPU build from its GitHub release and the model with its LICENSE
  and NOTICE from Hugging Face, about 655 MB, each pinned to a URL, size and SHA-256 and renamed
  into place only when both match; the zip is unpacked with Windows' own `tar.exe`. It shows
  progress, can be cancelled (quietly, with no error message), and Remove deletes the folder. Nothing is in the release zip. A
  hand check of the pinned files and a bench copy holding exactly that layout passed (17/28
  messy exact, 0/78 clean changed); the click-through download is Playwright-tested only.
  The format guard puts numbers and times back in the app's style and
  keeps the app's text when the answer adds a word the speaker never said or lowercases a name;
  any error, a cut-off answer or 1.5 s also keeps it, and History keeps the recognized text. It
  is skipped with AI cleanup or Roman Hinglish on and for laid-out text, and logs carry no text.
  Through a lab bench copy running its own server, 17 of 28 messy clips came out exact and
  0 of 78 clean texts changed; a sent text took a median 465 ms. Killing the app ended
  its server. After the rules above, on 70 real phone-call sentences with longer restarts, it brings the
  exactly right ones from 9 to 21 (Iteration 142).
- **Finding your way (since v0.22.0, not live-tested):**
  - _Find a setting_ (above the Settings list; Ctrl+F there): finds a setting by its name, its
    description or a few other words for it (`src/lib/settingsSearch.ts`), and says which page it is
    on. Enter or a click opens that page, scrolls to the setting and lights it up. Settings that are
    hidden now are left out. A page test checks that every listed setting is where the search says.
  - _Search everything_ (since v0.30.0; _Search_ above the tabs, or Ctrl+K; `SearchEverything.tsx`):
    one box over dictations, meetings, notes and settings. Empty, it lists the three newest of each;
    then up to five matches of each kind, chosen with the arrow keys and Enter or a click. A
    dictation opens in History, searched for the same words and lit up; a meeting opens at the words
    looked for, and the running one where it is recorded; a note in its editor; a setting where it
    is.
  - _Keys in the window:_ Ctrl+1 to Ctrl+8 open the pages in order and Ctrl+, opens Settings
    (Cmd on a Mac).
  - _Text Size_ (About; Ctrl+plus, Ctrl+minus and Ctrl+0): 90 to 140 percent for the main window,
    remembered on this computer only, so not in the settings file.
  - _Compared with the week before:_ Insights says how many words more or fewer than in the 7 days
    before, up to the same time of day. It stays away when History no longer reaches back that far.
  - _Stop After Silence_ (General, off by default; 3 to 60 seconds): a dictation left running by a
    tap ends by itself once nobody has spoken for that long. It waits for the first word, and
    holding the key is never cut off. Needs voice detection.
  - _Meeting file names_ start with the date ("2026-12-23 Title.md"), for one export and Export all.
- **Voice edit (experimental; since v0.13.0, not live-tested):** select text in any app, press **Voice Edit**
  (`alt+shift+e`) and say what to change. When the shortcut stops the app copies the selection
  (Ctrl+C, then the clipboard is put back; `clipboard::copy_selection`) and notes the window, and
  Granite 4.0 H Micro (Apache-2.0, 1.9 GB, pinned, downloaded only from Advanced → Experimental's
  **Voice Edit Model** row and run on Local Cleanup Files' llama.cpp as a second server) rewrites
  it (`voice_edit.rs`). The overlay's card shows what was said and the change marked inline
  (`wordDiff.ts`); Enter or Replace pastes it over the selection without a trailing space or
  auto-submit, Esc or Keep original (or 30 s) leaves it, and Ctrl+Z in the app undoes it. Since v0.34.0 the
  model leaves the memory ten minutes after the last edit and keeps no earlier edits (about 150 MB each before). If
  another window is in front by then, the edit goes to the clipboard with the "not pasted"
  notice. With the overlay off, or on Linux, the edit is pasted at once. No selection (but see
  _New text by voice_ above), a missing model, an over-long selection or a failed or unchanged answer each shows a notice; the spoken
  instruction is not kept in History. Since v0.13.2, before replacing, the answer is checked against the
  selection (`edit_check.rs`): a number, name or "not" that changed without the instruction
  asking is listed on the card under _Check:_, and with no card such an edit goes to the clipboard
  instead of being pasted. Unit-, compile- and Playwright-tested (the Settings row);
  not yet live-tested.
- **Roman Hinglish (dormant):** local Hindi-script conversion before and after optional cleanup,
  fail-closed on unsupported symbols, never combined with translation. History shows delivery
  text; _Show raw recognition (recovery only)_ reveals the preserved ASR.
- **Diagnostics:** release INFO logs `dictation_latency` (capture, recognition, output, paste and
  stop-to-paste ms), never transcript text. Headless `--stats-only --json` omits text;
  `--list-devices --json` gives stable device selectors. `src-tauri/examples/asr_latency.rs` is a
  content-free native benchmark (batch or paced streaming, optional local gold/vocabulary scoring);
  it does not cover the GUI, microphone, VAD, history or paste.

## Spoken commands

Windows only, and not tried with a real voice yet. Websites, reminders, alarms, to-do lists, named songs and "Hey Bhoji" came with v0.34.0. A separate shortcut does what you say
instead of typing it. It has no keys until some are picked on the **Commands** page (design C,
Akshat's pick), which suggests Alt+Shift+C; without them nothing is registered.

- **What it understands** (`voice_command/parse.rs`; fixed rules, no language model): apps ("open
  Excel", "switch to Chrome"), the volume ("volume 30", "turn it down", "mute"), the current player
  ("pause", "play", "next song"), files ("find my resume"), websites ("go to YouTube"), timers ("set a timer for 10 minutes", "how long is left?", "cancel
  the timer"), reminders and alarms ("remind me to call Dad at 5"), to-do lists ("add milk to my shopping list"), the time and date ("what time is it?") and "what can I say?", which opens the page. The page lists only what works now.
- **Apps** come from the Start menu, read again while each command is spoken; web links, documents,
  scripts and uninstallers in it are left out. "Open" brings an open window forward or starts the
  app; "switch to" never starts one. The bar says "Opening Excel…", and "Excel opened" only once the
  window is there (it stops waiting after 15 seconds). Someone who moves to another window meanwhile
  stays there. An app that only sits in the tray has no window, so it is started again.
- **When several apps or files fit** ("outlook"), a card lists up to five: a number key or a click picks,
  Escape or 15 seconds closes it. The keys are taken only while the card shows. With the overlay
  off there is no card, so nothing opens.
- **Files** are looked for by name, never by contents, in the Desktop, Documents and Downloads folders
  and the folders in them; the Commands page adds and removes folders (kept on this computer, not in
  the settings file). The list is read while the command is spoken and dropped after it: up to
  50,000 files or 3 seconds, without hidden and system ones, links and folders it may not read. "Find"
  looks only for files; "open" tries apps first. A kind can be said too ("budget spreadsheet",
  "resume PDF", "schema dot json"). One match opens; several give the card, the last changed first,
  each with its folder and date. "Open" with a single word that is only part of a file's name shows
  the card even for one match. Only documents, pictures, sound and video open. Programs, scripts,
  installers, shortcuts, web pages and documents with macros are shown in their folder instead.
- **Timers** run from 1 second to 24 hours, and a restart keeps them (`timers.json` in the data folder). The notch (or, with it off, the bar)
  shows what is left of the next one, and the Commands page lists them all, each with its Cancel. At
  the end a chime sounds for up to a minute and a card stays until **Stop** or **+1 min** is clicked,
  or "stop" is said with the command keys. It rings with the overlay and the feedback sounds off, at
  no less than 30% of the app's sound volume. A dictation is never interrupted: the ring waits for
  its end. In a meeting it chimes once, because the meeting would record it. It does not wake a sleeping computer; a late ring says how late it is.
- **Reminders and alarms** (`voice_command/reminders.rs`) ring like timers and are kept in the same file,
  the words included, until they have rung. A time can be a clock time ("at half past three", "at 5 pm", "at
  noon"), a day with one ("tomorrow at 9", "on Monday at 11", "tonight at 8") or a wait ("in 20
  minutes"). Without am or pm the next such time counts, and "wake me up at 7" is the morning. The bar
  answers with the day and time it understood. Without a time it asks for one, a time that has passed is
  refused, and repeats ("every Monday") and dates ("on January 5") are not understood. A reminder's card shows
  its words, up to three lines, with **Stop** and **+10 min**. "Show my reminders" opens the page and
  "cancel my reminder about the dentist" removes one. Together with timers there are at most 50.
- **To-do lists** (`voice_command/lists.rs`) are ordinary notes titled "To-do" or ending in "list", with a
  ☐ or ☑ before each line, so they can be edited, searched and exported like any note. "Add milk to my
  shopping list" starts the list when there is none, "mark milk as done" ticks the item, and "what's on
  my shopping list?" opens the note. When several items fit, none is ticked and the bar says so. Nothing is
  removed from a list by voice.
- **Websites** (`voice_command/sites.rs`): about 50 well-known names and any plain address ("open
  wikipedia dot org") open in the default browser over https. "Go to" and "open" prefer an app with exactly that
  name. An unknown name opens nothing; there is no web search.
- **Songs** (`voice_command/songs.rs`): "play Blinding Lights", "play Believer on YouTube" or "play some jazz on Spotify" opens a
  search for those words; the song is started by hand. Without a player's name it is the Spotify app when that is
  installed, otherwise YouTube Music in the browser. The words go to that player, as if typed there; the app sends
  nothing itself. "Play" alone still resumes what was playing.
- **"Hey Bhoji"** (`wake_listener.rs`; off until switched on at the top of the Commands page): starts a
  command without the keys. "Hey Bhoji, open Excel" works in one breath; after "Hey Bhoji" alone the bar says it is
  listening and waits 8 seconds for the command. It counts only at the start of what is said, and only as the
  whole phrase. While it listens the microphone is open, Windows shows its microphone sign and the bar's pill has a dot;
  right-click the bar or open the tray menu to stop it. It pauses during a dictation, a draft, a
  meeting and on the lock screen. Anyone in the room, or a video, can say it. "Hey Joji" wakes it too.
  With talk or a video in the room it also listens for a voice clearly louder than that (`near_voice.rs`; since v0.38.0), and so do questions
  about the screen and the step-by-step helper, which then stop listening about 2 s after that voice. It helps only when the user is
  much louder at the microphone than the others; one person talking about as loud still hides the phrase, and the softer end of a request can be left out.

- **Questions about the screen** (`screen_ask/`, `screen_question.rs`; since v0.35.0, with a faster model since v0.36.0): pick keys on the Commands page
  (it suggests Alt+Shift+A) or say "ask about my screen". The screen dims, you draw a box, say the question and stop talking; the answer
  shows on a card beside the box, with **Ask again**, **Copy** and **Close** (or Escape). It needs an optional download on
  that page (1.6 GB), removable there. Everything stays on this computer; the
  picture, question and answer are forgotten when the card closes. In a test on battery the
  first answer came 11 s after the spoken command (3 to 7 s after the question, as the model loads and reads while you draw and
  speak) and the next 1.9 s after its question. An answer can be wrong, and it only answers: it never clicks or types.
- **Help in a window** (`step_helper/`; Windows, since v0.37.0): pick keys on the Commands page (it suggests Alt+Shift+D)
  and say what you want, or say "in this window, set the title to lunch with Sam". It works in the window in front, one step at a time:
  it types words you said, ticks boxes, picks from lists, moves sliders ("set the brightness to 40", "volume up"; since v0.38.0), presses buttons and scrolls, at most 15 steps. A card at the bottom of
  the window shows each step before it happens, and a frame marks the control. It asks before it saves, sends, deletes,
  writes over text or changes a setting, and before every step when others were talking behind the request (since v0.38.0); **Stop**, Escape, any key, a click or a mouse move ends it. It never says it is done: the last card
  says "This is as far as I got" and lists what it did. Since v0.38.0 it also has **Put it back** (or say "undo that"), which undoes what it filled in or
  switched, and **Say more** for the next request in the same window; where nothing fits, it names what it can use there.
  It cannot fill in the date and time boxes of web pages; it says so and stops before it presses anything. It refuses windows with a password or card field, sign-ins, payments,
  terminals and administrator windows. Everyday wordings that say what is in the window ("sort by price", "my email is …", "mute the
  notifications and make the text large", "look for blue mugs") need no model and start at once, in any kind of window; of 43 requests in five
  made-up windows it had not been written for, 33 were read this way and none wrongly. Freer ones ("make everything bigger"), and those that lead
  through several pages, need an optional download (3.0 GB) and about 4 GB of memory. The rules are in [architecture.md](architecture.md#the-step-by-step-helper).
- **The notch** (`notch.rs`; Commands page → _Music and timers on top_, on by default; since v0.35.0): a small tab at the top of the screen
  while something plays or a timer runs, with the title and the time left. The mouse over it opens the player's buttons,
  all timers and reminders, the first five open lines of the "To-do" note with boxes to tick, and _Hide for 1 hour_.
  A timer that ends rings there, also over a full-screen app; otherwise it stays away from those. It goes
  a minute after a pause. With it off, the bar shows the time left and the ring, as before.
- **Anything else does nothing**, and the bar shows what was heard for three seconds. A player that
  cannot skip, a player that does not answer and nothing playing each have their own line. With the
  overlay off there is no line, and the page says so.
- **Kept apart from dictation:** a command is never pasted and never reaches History, Insights or
  learning; no recording or crash copy of it is written; logs name its kind only. Escape while
  holding the keys stops it.
- **Evidence:** 46 phrases in two Windows voices, heard by Parakeet on the ARM64 laptop: 68 of 68
  command clips right, 24 of 24 ordinary sentences left alone, none wrong. (The first run missed
  "go back a song" in both voices; the rule was added after.) On the same laptop the volume moved
  and came back, and a silent test player paused, played, and was reported as unable to skip,
  each within 10 ms. Apps: in 62 clips of 31 phrases, 57 found the right app, 2 offered it on the
  card, 3 were misheard and refused, none wrong, and all 18 ordinary sentences were left alone.
  Timers: 44 of 44 clips right, 16 of 16 ordinary sentences left alone. Files: 54 of 54 clips right
  against 30 made-up files, 16 of 16 ordinary sentences left alone. A real list of 33,920 files took
  0.4 to 1.3 s to read and at most 0.6 s to search; of 297 asked for by their own names, none gave
  a single wrong file. Of 123,208 book and lab sentences, 9 read as a volume, media or help command,
  all close to literal ones, and 2 ("Where is the …?") found a file there. Six
  Windows apps really opened there, each window within 1.1 seconds, and switching away and back
  worked for all six. A made-up picture opened the same way,
  its window there after 1.9 seconds. In a test copy of the
  app on the ARM64 laptop two timers survived a restart, the one that had ended meanwhile rang with its
  card, and with the overlay off the other showed its card 0.15 s after its end and chimed within
  0.4 s; +1 min, Stop, Cancel and the folder list worked. The page, the bar's lines and clock and both
  cards are Playwright-tested. "Hey Bhoji" was tried in a test copy with synthetic voices played through the laptop's own speakers
  into its microphone: "Hey Bhoji, set a timer for ten minutes" set the timer, the phrase alone waited,
  two look-alikes did nothing, no words reached the log, a meeting closed the microphone within half a second and reopened it after,
  and the bar's menu switched it off. Not yet tried: a real voice saying it, a song search in the real players, the number keys, a ring after a sleep, and one during a dictation or a
  meeting are not yet tried.

## Notes

In v0.11.0 and later, live-tested: personal notes (N1) and their page.

- **Keeping and deleting (since v0.13.2; CI-tested, not live-tested):** Advanced → Notes and meetings sets
  _Keep meetings_, _Keep notes_ (older notes go to Trash) and _Empty Trash_ (notes, and since v0.30.0 meetings) to Keep
  forever (the default), 1 year, 90, 30 or 7 days. Choosing a shorter period asks first; it is
  applied then and at each start. `notes.db` and `history.db` use SQLite `secure_delete`,
  and the notes and meetings search index drops deleted words too (since v0.13.3; the first open also
  clears what earlier versions left there).
  [security.md](security.md) owns the other privacy controls (logs, egress test, CSP).

- **Page** (`src/components/notes/`), the tab after Meetings: a list with search, tags and
  Trash, pinned notes first, and one note at a time with Dictate, its dictations as transcribed, export, title, tags and
  Trash. A new note is stored once it has text. Restore and Delete forever (asks first) are in
  Trash. Since v0.31.0 moving a note there has an Undo, which brings its pin back too; the trash
  list has Restore on each note and _Empty trash_, which asks with the count and deletes nothing if
  that changed meanwhile.
- **Store** (`src-tauri/src/managers/notes.rs`): its own `notes.db` in the app data folder, opened
  on first use. Titles, bodies, tags, word-prefix search (FTS5), trash, delete from trash only, and
  Markdown export. A database from a newer version is refused, not changed.
- **Autosave without overwriting:** each save names the revision it was based on; if the note
  changed since (a dictation arrived), nothing is written and the stored note comes back. The page
  then offers to keep both texts, and keeps both by itself when the note is left. A note that cannot
  be saved keeps its text, offers another try and reopens with the page.
- **Dictate to note** (`commands/notes.rs`, `actions.rs`): explicit start and stop on one note,
  through the same recorder and transcription path as dictation. The text goes to that note and is
  never pasted, and the note keeps each dictation as transcribed beside what was inserted. The
  recording also appears in History, which is the recovery if the note cannot be written.
- **Export** opens the system's save dialog; the interface never passes a path.
- **Export all** (list header; v0.12.3 and later, not live-tested): asks for a folder and
  writes every note outside the trash as Markdown into its `Voice Workspace notes` subfolder, one
  file per note named after its title or first line (`Plan.md`, `Plan (2).md`). Exporting again
  replaces those files; nothing else is touched, and a renamed or deleted note's old file stays.
  A folder inside OneDrive makes this a readable backup. A Rust store test and a Playwright check
  pass in CI (`2b03ce4f`); the folder dialog was not driven in a hidden copy (it opens on screen).

Evidence: at `d10908f6` CI passes the Windows ARM64 build, code quality (with `noteDraft.test.ts`,
15 autosave and merge checks) and Playwright (`tests/notes.spec.ts`: 8 tests of the page in Chromium
against a stand-in backend, with screenshots reviewed in both themes), and the Rust tests pass at
`c5da122f`, whose Rust code is the same. That ARM64 build also ran as a hidden portable copy with
made-up notes, driven through WebView2's local debugging port: create, title and tags, autosave,
leaving mid-edit, search, tag filters, a stale save refused and both texts kept, trash, restore,
delete forever (Cancel keeps the note), paging past 30 notes, and notes surviving a restart; the log
held no note text. With the microphone (v0.11.0 test copy, paste off): Dictate opens it and Stop
transcribes; audio with no recognizable speech adds nothing and says so; the shortcut path records,
transcribes and skips the paste; cancel returns to idle. Synthetic speech from the laptop's speakers
never reached its microphone. Akshat's live test then passed on the installed v0.11.0 (date in
the lab's performance.md): a sentence dictated into a note, Markdown export, and ordinary dictation still pasting; the dictated
sentence lacked its final period, which the final-period rule above addresses.

- **Working with a finished meeting (since v0.20.0, not live-tested):**
  - _Give a block to someone else:_ the pencil also has **Spoken by**, with everyone in the
    meeting and one new speaker. Only that block moves; the words and the time stay.
  - _Delete a block_ from the same place. It asks first and cannot be undone.
  - _Find in this transcript:_ the matches are marked and counted; Enter goes to the next one and
    Shift+Enter back. A meeting opened from a search starts with the same words when its
    transcript has them.
  - _The meeting's time in your notes:_ during a meeting the clock beside your notes starts a new
    line with it, `[12:34]`, the same time the transcript shows.
  - _Names you gave before_ are offered while renaming a speaker. They come from the meetings
    still kept; no voice is recognized or stored.
  - _Export all_ saves every finished meeting as Markdown, with your notes, into a "Voice
    Workspace meetings" folder where you choose. Exporting again replaces those files.
  - Checked: rules in unit tests, the page tests, and all but Export all by hand in a bench copy
    (its folder picker cannot be driven). Not checked: Export all from the real picker, a real call.
- **Tidier meetings, calmer shortcuts (since v0.20.0, not live-tested):**
  - _Hold or double-tap_ (General, the shortcut's behavior): hold to record, or tap twice within
    0.4 s to keep recording until the next tap. A single tap records nothing
    (`transcription_coordinator.rs`). While the app is still busy with the last dictation, a second
    tap that lands just as it finishes can be missed.
  - _Split and join blocks:_ beside the trash in a finished meeting's pencil. Split cuts at the
    cursor, shares the time by length, and opens the second half so its speaker can be set. Join
    adds the block to the one above, which keeps its speaker.
  - _Tags for meetings:_ under the title of a finished meeting, as on a note. The list filters by
    one tag, search finds the start of a tag, and the Markdown export has a "Tags:" line. They are a
    table of their own (`meeting_tags`), so an older app still opens `notes.db`.
  - _A transcript with no letter or digit_, such as a lone period the engine makes up from noise, is
    not pasted. A spoken "period" still pastes one.
  - _Time on the small overlay:_ how long it has recorded (after 30 seconds at first; always since
    v0.21.0).
  - _Days in History:_ entries are under Today, Yesterday or the date, and each shows its time (the
    full date on hover).
- **Recordings as meetings, marks, and settings that move (since v0.21.0, not live-tested):**
  - _Open a recording_ (Meetings, start card): an audio or video file becomes a meeting with times
    and speakers. It is read as fast as it is transcribed, can be paused or stopped (after the
    sentence in progress), and is dated to when it was opened. The file is not changed or copied. The same file types as History, so no
    Opus; the voices are all "Others", or Speaker 1–4 with the speaker model.
  - _Marks:_ the star on a block, during a meeting or after. **Marked only** shows and copies just
    those, and the Markdown export has a ★ after the time. _Mark This Moment_ (default Alt+Shift+M,
    General) stars what was last said, from any app. They are a table of their own
    (`meeting_marks`).
  - _Talk time_ under a finished meeting with two or more speakers: each one's share and minutes,
    added up from the blocks.
  - _Quiet meeting:_ after ten minutes without a word the overlay says the meeting is still on,
    and again every ten minutes. It never stops the meeting.
  - _Settings File_ (Advanced → App; `commands/settings_file.rs`): saves settings, shortcuts,
    Styles, saved edits and the Dictionary as JSON and loads them on another computer. Lists only
    gain entries. Not in the file: microphones, models, online keys and scripts, and how long things
    are kept, since a shorter time would delete what is there.
- **The bar between dictations (since v0.25.0, Windows, not live-tested):**
  - _Keep the bar on screen_ (Advanced, on by default; `bar.rs`, `overlay/RestingBar.tsx`): a small
    pill stays at the edge of the screen with the mouse. Under the mouse it widens to say what a
    click does and names the shortcut. A click dictates until the finish button or the shortcut. It
    never takes the keyboard from the app you are in, and it is gone while a full-screen app is in
    front.
  - _Its menu_ (right-click, or the dots): paste the last dictation, dictate a quick note, open the
    app, hide the bar for an hour.
  - _Finish button_ on the bar while recording: ends the dictation and types it, like the shortcut.
    It lights up violet once the microphone is heard.
  - _Undo a cancel_ (`undo_cancel.rs`): the "Cancelled" notice has an Undo button for 6 seconds. The
    recording waits in memory only and is dropped after that. Not offered for a recording under a second, one without speech, a voice edit or with the bar set to None.
  - _Second Transcribe Shortcut_ (General): other keys or a mouse button for the same dictation,
    empty until set.
  - _Moving it_ (since v0.26.0; `overlay::drag_bar`): drag the pill along the top or bottom edge; it
    stays where it is let go, on every screen, and the middle holds it a little. _Place Along the
    Edge_ (Advanced) does the same without a mouse. The recording bar and cards open there too.
  - _Microphone_ in its menu (since v0.26.0): names the one in use and lists the others.
  - _Check Before Pasting_ (Advanced, off by default, since v0.26.0; `review.rs`,
    `overlay/ReviewCard.tsx`): a finished dictation waits on a card where it can be changed. Enter
    pastes it into the window that was in front, Shift+Enter starts a new line, Escape (or ten
    minutes, or a new dictation) leaves it in History only. A changed text replaces the one in
    History, also when nobody answered the card (since v0.27.0); Escape drops the change. Only
    this card takes the keyboard.
  - _Notices keep out of the way_ (since v0.27.0; `overlay::show_side_notice`): a notice about
    something else (a quiet meeting microphone, a marked moment, an added word or snippet) is not
    shown over a dictation in progress or over a card that waits for an answer.
  - _Speed on a busy computer_ (since v0.27.0; `EngineSupervisor::set_urgent`): on Windows the
    speech helper runs at above-normal priority while a dictation records and transcribes. Any other
    work it starts (meetings, imported files) puts it back to normal, so other programs aren't
    slowed. The
    cleanup model's server always runs above normal: it works only while someone waits. Timings:
    the lab's performance.md.
  - Checked in v0.26.0 in the same way: the pill's places, a drag that follows the mouse, the
    microphone list, and the card with a spoken clip (it takes the keyboard, Enter keeps the changed
    text). Not checked: a real drag, and pasting from the card into another program.
  - Checked in v0.27.0 in the same way: the helper is raised while a dictation records, and a change
    typed on the card is in History after a new dictation took the bar. A file runs at normal
    priority, a dictation in the middle of it is raised, and the file goes on at normal. A meeting
    uses the same path but was not run.
  - Checked in the real app on the ARM64 laptop with page clicks (not a mouse): where the pill sits, its
    menu, dictating and finishing, one undone cancel and the empty shortcut.

## Look and layout

Since v0.24.0 the window follows Wispr Flow's layout and feel, as Akshat asked, with this project's
own logo, icons, wording and system fonts (page titles in Sitka, the rest in Segoe UI). It replaced
the green and amber design of v0.21.0, which had replaced Handy's.

- **Main window** (1040 by 720, larger with Windows' own text size (since v0.29.0, checked by a unit test only), never more than
  the screen holds; at least 760 by 600): a warm grey sidebar with the pages
  (Dictation, Meetings, Notes, Dictionary, Snippets, Style, Insights), and Settings and the model
  in use at its foot; the page is one white rounded sheet beside it. Settings has its own list
  (General, Models, Advanced, About) inside the sheet. Below 760 px, which larger text sizes reach,
  the sidebar keeps only its icons, with the names read out and as tooltips.
- **Dictation** opens with a greeting and three figures (days in a row, words, words a minute), then
  a cream panel: ready or listening, the keys to hold, the microphone and _Test microphone_, the
  other shortcuts and _What you can say_ (the spoken phrases that are on). Below it the
  dictations are cards by day; a row's player and buttons show when the pointer or the keyboard is
  on it.
- **Dictation bar:** a small black pill in both themes: cancel on the left, white sound bars, the
  running time, and a violet finish button on the right. Notices, live text and the voice edit's card use it too.
- **Colours:** near-black buttons; violet for what is picked, charts and live sound; one cream panel
  a page. App and tray icons (violet; cream while recording, black while transcribing) are drawn by
  `scripts/make-icons.py`.
- Checked by Playwright at 900 by 750 and by eye in light, dark and a narrow window.

## Meetings

Released in v0.13.0 (echo handling below since v0.13.1), not tested on a real call:
live meeting transcripts (M1), Windows only for now (elsewhere Start says they need Windows). No
summaries, by design.

- **Page** (`src/components/meetings/`), the tab after Dictation: a
  start card (optional title, **You** = the microphone and **Others** = what the
  computer plays, each optional) beside the past meetings, or above them in a narrow window. While recording: an editable
  title, a Recording/Paused pill with the running time, a level meter per source, Pause/Resume and
  Stop. Blocks appear as people speak, `Name [m:ss]` then the text, provisional text grey with a
  caret until it is final; a missing stretch of audio shows as a warning row. Click a block to
  select it, then **Copy block**, otherwise **Copy all** (`Name [m:ss]: text`, blank line between
  blocks). Click a speaker's name to rename that speaker in this meeting only. Stop opens the
  finished meeting, which can be renamed, copied, exported or moved to the trash. Export (since
  v0.16.0; `meeting/export.rs`) saves it as Markdown or as subtitles (`.srt`) where the user
  picks. Leaving the page does
  not stop a meeting; coming back shows it running.
- **Daily timeline** (since v0.28.0; `MeetingTimeline.tsx`): past meetings are grouped by day
  (Today, Yesterday, then the date), the latest first, each on a line beside its start time with
  its length, folder and tags. A day with several meetings shows how many and their total time; the
  last day shown leaves that out while older meetings are still to load. A search whose words are
  not all in one meeting puts the closest first, so a day can then appear twice.
- **Folders** (since v0.28.0; `meeting_folders.rs`, `MeetingFolders.tsx`, `FolderMenu.tsx`): tiles
  above the timeline with each folder's count, and one for the meetings in none. A meeting is in one folder or none; the folder button
  in its row or under its title moves it, takes it out, or makes a new folder for it. An open folder
  lists only its meetings (search and tags work inside it), can be renamed, deleted (its meetings
  stay) or exported, and a meeting or recording started there goes into it. _Export all_ puts each
  folder's meetings in a folder of its name; copies an earlier export left outside it stay. The
  folders are tables of their own (`folders`, `meeting_folders`), so an older app still opens
  `notes.db`. Checked: unit and page tests, and in a bench copy with two opened recordings (a folder
  made on the page, a meeting moved from its row, the open folder, search in it, names already in
  use, and deleting a folder keeps its meeting). Not checked: exporting from the real folder picker,
  and a live meeting started in an open folder.
- **Folders that fill themselves** (since v0.29.0): the title box offers the last 50 titles, and a
  title used before (capitals and spacing aside) puts the new meeting into the folder the latest
  filed meeting of that name is in. The start card says so first, with an X to refuse. An open
  folder wins, and a recording opened as a meeting is named after its file, so it only follows an
  open folder. An open folder's heading shows its meetings' total time.
- **Several at once** (since v0.29.0; `MeetingPicks.tsx`): _Select_ above the list turns the rows
  into check boxes; the picked meetings are moved together (all or none), copied as one text, exported or moved to the trash (copying
  and exporting since v0.30.0).
  _Select all_ picks the meetings listed so far. One that a search or tag has since hidden is left
  alone. Checked, with the item above: unit and page tests, and in a bench copy with two opened
  recordings (moved together, their title then offering the folder and refused, the total, and
  deleted together). Not checked: a live meeting started with a known title.
- **Trash and Undo** (since v0.30.0; `meeting_trash.rs`, `MeetingTrash.tsx`, `meetingUndo.ts`): a
  deleted meeting goes to the trash at once, with an Undo in the message. It is then left out of the
  list, search, folders, tags, titles, exports and Insights. The Trash tile beside the folders,
  shown while something is in it, opens it: Restore puts a meeting back in its folder, and deleting for
  good asks first. The one being recorded cannot be deleted. Moving meetings to a folder has an Undo
  too, which puts each back where it was. An app older than v0.30.0 lists trashed meetings again.
- **Going to a day** (since v0.30.0): the calendar beside the meetings search lists the meetings up
  to the chosen day, inside an open folder too.
- **Capture and transcription** (`src-tauri/src/meeting/`): system audio by WASAPI loopback on
  the default output and the microphone chosen in Settings (matched by name; its backups, then
  the default microphone, when it is not connected) as the meeting's own stream, each cut into utterances by Silero VAD, with a provisional version
  every 1.5 s while someone speaks and a final one after 0.7 s of silence. One transcriber with
  the selected model, behind dictation: dictation always goes first, and the model stays loaded
  while a meeting runs. A failed utterance becomes a gap row instead of vanishing. A lost device
  is opened again and a dictation is left out: _Fewer dead ends_ above.
- **Echo** (`meeting/echo.rs`, in `blocks.rs`; since v0.13.1): on laptop speakers the
  microphone also hears the call. A microphone utterance is dropped when system audio within
  1.5 s of it said at least 70% of its words in the same order (in a stretch at most two words
  longer); one shown first is taken out of its "You" block when the call's words arrive, and the
  "Others" block it had cut off continues. The user's own words during someone's turn stay unless
  they repeat that turn.
- **Speakers** (`meeting/diarize.rs`, `speakers.rs`): when the Sortformer diarizer
  (`diar_streaming_sortformer_4spk-v2.1-Q8_0.gguf`) is in the models folder's `diarizer/`
  subfolder and the switch is on, system audio also runs through it live, and each final
  "Others" utterance moves to "Speaker N" (the voice that talks most in it) about ten seconds
  later, splitting or joining blocks. Up to four voices; a speaker number means "same voice in
  this call". No model, the switch off, or a failure, leaves "Others". The start card's
  **Tell speakers apart in "Others"** row (shown while "Others" is ticked; `speaker_model.rs`,
  `SpeakerModel.tsx`) downloads the model only on a click: 139 MB from handy-computer's GGUF
  conversion on Hugging Face with its LICENSE (NVIDIA Open Model License) and NOTICE, pinned to a
  revision, size and SHA-256 (`pinned_download.rs`, shared with Local Cleanup Files), with
  progress and Cancel; once downloaded the row is an on/off switch (setting
  `meeting_speakers_enabled`, on by default) with Remove, refused while a meeting runs.
- **Store** (`managers/meetings.rs`): meetings, blocks and speaker names in `notes.db`, saved as
  each block changes; search over titles and text; a meeting left open by a crash is closed at the
  next start.

Evidence: 67 Rust unit tests (blocks with relabelling and echo, speaker choice, utterance cutting, the job
queue, the store, level meter) in a standalone copy of the modules; the diarizer on synthetic
calls in the lab's performance.md; and 1.5 s captured from each source on the Snapdragon laptop
with no failures; `meetingTranscript.test.ts` (block changes applied in any order, Copy text) and
`tests/meetings.spec.ts` (tests of the page against a stand-in backend, one the speaker model
download and switch) run in CI. The released v0.13.0 ran a whole meeting on the Snapdragon
laptop, driven through its page in code while a synthetic three-voice call played on the laptop
speakers (lab performance.md): the speaker model downloaded on a click, both meters moved, the
call became Speaker 1–3 blocks and Stop saved it. Without headphones the microphone heard the
call, so every line also appeared under "You"; a CI build with the echo handling above, run the
same way, kept no "You" block and all the call's text, in 12 blocks instead of 18. Not yet checked: a real call, device changes and sleep (todo.md G2/G3).

## Verification

At the feature port (`a61d1b18`) the full Rust suite and the Windows ARM64 release build with its
CPU-only device check passed in CI.
The standalone makeover then passed Rust tests, code quality (lint, format, model-language
coverage, keyboard and history-delivery tests, production build) and Playwright; the deployed exe
is recorded in `../voice-workspace/setup.md`. Re-warm and early phrases are covered by the
policy unit tests and compile checks, and by the live runs in `../voice-workspace/performance.md`;
Escape during an early phrase is not yet live-tested.

While recording, the cancel shortcut is also registered with each transcribe shortcut's modifiers
(`held_cancel_hotkey` in `src-tauri/src/shortcut/handy_keys.rs`), because handy-keys ignores plain
Escape while Left Alt or another modifier is held. Unit-tested against the library's matching rule,
not live-tested. In v0.10.2 and later; earlier releases cannot cancel during such a hold.

Earlier evidence still applies to unchanged behavior: eight converter tests, six history-delivery
checks and 48 diagnostic/text-filter regressions pass. Akshat accepted the Parakeet profile's live
English speed and reported the full-recording/three-term retest's technical words and punctuation
correct (one fixture, cleanup off). On the Snapdragon laptop, list/clause commas and sentence
breaks inside one hold remain weak. Nothing here claims guaranteed instant dictation, complete
accuracy, Hindi readiness, automatic learning, meeting integration, macOS/Linux verification or
signed packaging.

## Spoken correction boundary

Spoken Corrections (above) turns "Let's meet at 7 pm. Sorry, let's meet at 6 pm." into
one corrected sentence before the single paste; the words said are kept for recovery; latency
is still unmeasured. Editing a previous insertion is a separate target-validated mode. Optional
LLM cleanup exists but is not configured. Local Cleanup (above; Spokenly Cleanup 1 behind a
messy-text gate and a format guard) is built but off by default; the app runs its server when
llama.cpp and the model are in its data folder, which it downloads only when asked.
Fixtures and measurements live in the lab.

## Maintenance

Converter source: `src-tauri/src/audio_toolkit/hinglish.rs`. Keep fixtures synthetic and add
spellings only as exact entries. Do not re-enable it for English-only work, translate Hindi, or
enable a cloud processor. Model downloads and redistribution are separate license decisions.
