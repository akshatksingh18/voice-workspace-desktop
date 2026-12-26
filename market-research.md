# Market research: Wispr Flow, competitors and speech models

What the dictation market offers and how it is built, for choosing each iteration's work. Refresh
the parts an iteration touches during its audit (ROADMAP.md says when) and update facts in place.
Vendor claims are marked as such; nothing here is a measurement of this app. Last full pass:
December 2026.

## Wispr Flow (main benchmark)

**Architecture (official engineering post, Sep 2025, plus third-party reporting).** Cloud only, no
offline mode at any tier. Speech goes to Wispr's own recognizer (Canto, default since Sep 2026;
Canto-2 rolling out since Nov 2026), then an LLM pass ("multi-AI-layer clean-up") removes fillers,
applies self-corrections and formats punctuation, lists and paragraphs. Latency target: text
within 700 ms of the end of speech (ASR under 200 ms, LLM under 200 ms, network under 200 ms),
judged at p90/p99 per user rather than p50. Hosting reportedly runs on Baseten with a fine-tuned
Llama for the cleanup; subprocessors include OpenAI, Anthropic and Cerebras. Stated goals, not all
shipped: context-conditioned recognition (app, history, speaker), personalisation kept on the
device, learning from the user's edits so it "never makes the same mistake twice".

**Accuracy claims (Wispr's own tests, not independent).** Canto-2: hard dictionary names and terms
recognised 69% (was 41%); 14-language average error 9.9% → 6.3%. A third-party May 2026 test
gave Wispr 3.9% WER (method not published). Voice Arena's Dictation Bench (Nov 2026, run with
Wispr; 10 unnamed Mac apps, Wispr on Canto-1) scores what a person would send unedited: 79.4%
of Wispr's drafts were ready to send, and it changed 0.40% of characters against 0.93% for the
next app. The lab's comparison now reports an approximate ready-to-send count (no word errors,
no missing or extra comma or sentence break, same final mark); its synthetic clips are not
comparable with Voice Arena's.

**Features most relevant to dictation (changelog, Mar–Dec 2026).**

- Smart Formatting's help page names punctuation, lists and Backtrack but not email or web
  addresses, numbers or dates; snippets are the documented route for typing one's own address.
  This app writes spoken addresses in its technical formatter (Iteration 31).
- Spoken punctuation (Smart Formatting help page): "comma", "period" / "full stop", "question
  mark", "exclamation point", "colon", "semicolon"; it overrides automatic punctuation, and talk
  about a mark ("remove the comma") stays words, with unclear cases favouring the mark.
- Numbered lists (same page): spoken numbers or sequence words ("one … two …", "first … second
  …") make a list; the spoken markers are dropped and the list starts on its own line (plain
  "1." lines on Android, rich lists elsewhere). Word dictation instead needs "start numbered list"
  and "exit list"; Voibe claims to infer lists without any cue.
- Backtrack: "scratch that" / "never mind" drop the abandoned thought; "coffee at 2 actually 3" →
  "coffee at 3"; restating replaces; ordinary "I actually enjoyed it" stays. Its site adds "5 pm,
  actually 6" → "6 pm" (the unit carries over) and a review shows "Book Tuesday, actually
  Wednesday" keeping the day meant; the help page asks users to report Backtrack removing wanted
  words or ignoring clear corrections, and the AI edit can be undone from Recent Activity.
  Wispr's site also claims "start a thought, scrap it, start over" works with no cue word; its
  LLM pass decides, so there is no published rule to compare.
- Auto Cleanup levels None / Light / Medium / High on the Style tab, with "Undo AI edit" restoring
  the raw words; Styles per app kind; dictionary with starred words, usage ranking and auto-add;
  rich-text snippets; Transforms (AI rewrite of selected text, beta).
- Email layout (help pages "How to setup Flow Styles" and "Smart Formatting"): in an email app the
  Email style adds the greeting, sign-off and line breaks by itself, so "Hi Sam … thanks, Akshat"
  comes out as a laid-out email with no spoken "new paragraph"; on Android it also breaks long
  dictations into paragraphs at topic shifts. It needs Context Awareness on. This app lays out a
  greeting and sign-off by rule since `5d4c4adc` (a greeting alone in an email app); topic-shift
  paragraphs wait for the local cleanup model.
- Auto-learn dictionary words (help page "Teach Flow your words with the dictionary"; on by
  default, can be turned off): words the user corrects in dictated text are added as vocabulary,
  not as replacement rules (only "Correct a misspelling" entries replace), not every correction
  counts, learned words are announced in batches, and a deleted word is never re-added. Its
  troubleshooting pages put wrong words down to dictionary entries themselves (a blank
  replacement deletes the word, auto-learned entries the user never noticed, two entries that
  differ only in case); none mentions a guard that keeps vocabulary off ordinary words, which
  this app adds for its fuzzy matching (Iteration 30). Desktop bulk import takes a CSV of words
  or `misspelling,correction` pairs: 1,000 entries, 3 MB, 60 characters per word; another help
  page warns that a very large dictionary can be skipped for a dictation.
- Mic handling: ranked microphones (switches to the external one when the lid closes), virtual
  devices (Krisp, NVIDIA Broadcast), an immediate "no sound" warning, closed-lid muffling warning.
- Hands-free by double-tapping push-to-talk; Mouse Flow (mouse buttons); rebindable cancel and
  Enter; dark mode; Notetaker (bot-free meetings, Mac Aug, Windows Sep, iOS Nov). December
  changelog: iOS Continuous Dictation (off by default, ends when the app closes) and Notetaker
  summaries that separate what was decided from what was discussed; Dec 8, meetings filed into
  folders by asking in Ask Anything; Nov 27, a summary regenerated in another language (Mac,
  Windows); Dec 3, a Cloud Sync control
  for whether transcripts and audio are stored on Wispr's servers (this app stores nothing off
  the device); Dec 1 (PricingSaaS), MCP and app connectors added to Pro and the Growth seat split
  into $18 Limited and $26 Full; no dictation-accuracy, punctuation or Backtrack entries since
  Canto-2 (Nov 24). Dec 15: Logitech keypad actions (start and stop, add the highlighted word to
  the dictionary, highlighted text to a snippet, paste last) and a redesigned Insights page;
  Dec 16: Linux.

**What went wrong (useful lessons).** Jun–Jul 2026: months of complaints about choppy punctuation,
missed course corrections and words swapped for ones never said. Wispr's stated causes: an Auto
Cleanup change "meant to tighten formatting", some dictations running on older models (one too
conservative on corrections, one too aggressive about changing words), and infrastructure strain.
Fixes: rollback, one current model for everyone, broader regression benchmarks and A/B tests.
User complaints otherwise: cloud-only privacy (screen context is sent), weak in noisy rooms and on
laptop microphones, word caps on the free plan, a heavy Windows app (Linux since December 16, 2026).

**Lessons for this app.** Over-eager cleanup costs more trust than missing punctuation; keep each
fix narrow, deterministic and tested against prose that must stay, keep the raw words in History,
and run the fixture benchmark before each release.

- Eleventh look (December 23, how the bar works): Claude's desktop app now dictates into other apps
  (Quick Write, beta), and Raycast's dictation is free. Willow's Windows app allows 20-minute
  dictations and imports a dictionary and shortcuts from Wispr Flow and Aqua. Wispr's help pages
  describe a bar that can stay on screen: a click starts it hands-free, with stop and cancel
  buttons, an undo on the cancel notice, a right-click menu (hide for an hour, paste the last
  dictation), and up to four shortcuts per action. Taken in Iteration 119: all of these with this
  app's own design, and a second shortcut rather than four.
- Twelfth look (December 23, moving the bar): Wispr made its bar movable after feedback from over
  700 people; other complaints are a dark shape always on screen, memory use and reliability on
  Windows. Users of OpenWhispr ask to change the text before it is pasted, VoiceInk's to see which
  microphone is in use, and Handy's report a first window cut off at 150% scaling. All taken in
  Iteration 120. Left for later: a headset's Play/Pause key and a volume slider for other sound (a
  daily timeline of meetings was built in Iteration 122).
- Thirteenth look (December 23, https://wisprflow.ai/whats-new and
  https://releasebot.io/updates/wispr-flow): nothing worth a batch. Meeting folders were
  built in Iteration 122, moved by a click. Kept as candidates: moving them by asking, dictating on while switching apps, and Logitech keypad control.
- Fourteenth look (December 24, what people ask of meeting folders): Granola's
  [request list](https://docs.granola.ai/help-center/feature-requests.md) has filing by itself and a
  filter for notes in no folder, and its
  [folders](https://docs.granola.ai/help-center/sharing/folders/spaces-and-folders.md) take several
  notes at once and offer to add a meeting that repeats. All taken in Iteration 123; not taken: a
  note in several folders, and folders in folders. [OpenWhispr](https://github.com/OpenWhispr/openwhispr/releases)
  1.12.8 added drawing on the screen for a coding agent, tone rules for each app and an import from
  Wispr Flow. No newer speech model than those already listed;
  [VibeASR.cpp](https://www.datacamp.com/tutorial/how-to-run-local-speech-to-text-on-cpu-with-vibeasr-cpp)
  (Microsoft's VibeVoice-ASR on a processor) is new here and not measured.
  [Handy's reports](https://github.com/cjpais/Handy/issues) were checked against this app: sound
  going on after the window closes and the freeze at sign-in are already fixed here, and the first
  window cut off by Windows' larger text is fixed in Iteration 123.
- Fifteenth look (December 24): [Wispr Flow](https://wisprflow.ai/whats-new) put dictation and
  meeting figures on one Insights page (taken in Iteration 124), and added a Linux app and Google
  Meet notes from Chrome and Dia; [Releasebot](https://releasebot.io/updates/wispr-flow) lists
  meeting summaries in another language. [Granola](https://granola.ai/version-history) added a daily
  brief drawn from meetings, which needs a language model over every transcript: not taken.
  [Willow Voice](https://willowvoice.com/changelog) raised Windows dictation to 20 minutes, and
  [Superwhisper](https://superwhisper.com/changelog) 3.5.0 imports words and history from rivals.
  With nothing else worth taking, the round closed gaps in this app: one search over everything, and
  meetings that could not be brought back once deleted.
- Sixteenth look (December 24): [Wispr Flow](https://wisprflow.ai/whats-new)'s dictating on while
  switching apps is for the iPhone only, and its meeting search now matches any of the words (here
  since Iteration 107). [Superwhisper](https://releasebot.io/updates/superwhisper) 3.9.1 repaired
  transcripts of long files and 3.7.0 tells more than 8 speakers apart (the speaker model here stops
  at four). [Willow Voice](https://willowvoice.com/changelog) brings meetings over from Granola,
  Otter, Fireflies, Fathom and Wispr Flow, and mutes its user in Zoom or Meet while dictating, which
  Windows does not allow for one app alone (ROADMAP.md, _Rejected ideas_). Nothing worth a batch.

## Wispr Flow against this app

From Wispr's help pages and this app's code, December 2026. "Has it" means built and checked in CI
or on a bench copy; almost none of it is accepted with live speech (todo.md G1), so this compares
features, not quality.

| Area               | Wispr Flow                                                                                                                       | This app                                                                                                                                                   |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Text at the cursor | Reads it to match capitals, spacing and punctuation (on the device even with Context Awareness off) and to spell on-screen names | In v0.14.0, not live-tested: capitals, spacing and the final period fit the text there; names in that box, opt-in (Iteration 106)                          |
| Learning           | Learns words from corrections made in other apps                                                                                 | From History edits, and (opt-in, since v0.15.0, not live-tested) from fixes in other apps; always on a click                                               |
| Cleanup            | On for every dictation, by level, with undo                                                                                      | Rules always; the local model is off by default until tested live; undo in History                                                                         |
| Voice commands     | Edits a selection, or writes new text at the cursor when nothing is selected                                                     | The same, always shown on a card first (new text since v0.17.0)                                                                                            |
| Saved rewrites     | Transforms: Polish, Prompt Engineer and own prompts, each with a shortcut                                                        | Fix Highlighted Text has a shortcut; own prompts are said by name (v0.17.0)                                                                                |
| Microphones        | Ranked list, lid-closed switch, no-sound warning                                                                                 | One choice with ranked backups (since v0.15.0), then the system default; no-sound warning                                                                  |
| Shortcuts          | Four per action, mouse buttons, double-tap hands-free                                                                            | Two for dictation (since v0.25.0), one for the rest; hold, tap or double-tap; middle and side mouse buttons (not tried)                                    |
| Coding             | File tagging and variable names from the editor                                                                                  | Spoken cases, flags, operators and file names; nothing read from the editor                                                                                |
| Chat apps          | Drops the final period by itself                                                                                                 | Built as a Style, but every kind starts as Formal                                                                                                          |
| Meetings           | Detects calls, calendar, full second pass after the call, summaries, questions, folders                                          | Started by hand; live transcript only (no summaries by Akshat's choice); no second pass; folders and a daily timeline (v0.28.0), filled by title (v0.29.0) |
| Platforms          | Mac, Windows, Linux, iPhone, iPad, Android, with sync                                                                            | Windows tested; Mac and Linux only built                                                                                                                   |
| Languages          | 100+                                                                                                                             | English                                                                                                                                                    |
| Privacy and cost   | Cloud only; free tier with a weekly cap, Pro $15 a month                                                                         | Everything on the device, works offline, free, no cap                                                                                                      |

Limits Wispr documents: 20 minutes per dictation, no text context in Google Docs on Windows, no
context in banking apps, password fields skipped, and no direct paste into WSL or remote windows.

## Competitors

What others do that neither Wispr nor this app does as well (vendor pages, December 2026):

- **OpenWhispr** (the closest rival: open source, local, Windows) learns words from corrections by
  watching the pasted field through Windows UI Automation, so reading text after a paste is
  possible locally. It pastes into the app where the recording started, detects calls, and trained
  its own local models: Ribbon 1 (speech, 509 MB, 25 languages) and Text Edit (cleanup, 0.8B, 2B
  and 4B GGUF). Their license is AGPL-3.0; not measured here.
- **Aqua Voice**: "send it" ends a dictation and submits it; Screenshot pen (circle something, the
  picture is pasted after the words); a microphone blacklist; 122 ms microphone start on Windows.
- **Superwhisper**: the text from Cohere is formatted while speaking, so it is ready at the stop;
  double-tap shortcuts; imports from four rivals. On Windows ARM it runs only Parakeet locally.
- **Spokenly**: modes switched by a spoken trigger word; when no text box is focused the text stays
  on screen to copy or drag; dictated text kept out of clipboard history.
- **VoiceTypr**: "undo that" removes the last sentence and "send" submits.
- **Handy** (upstream, 0.10.3): warns when the window in front runs as administrator, where a paste
  is blocked. This app does not.
- **Windows Fluid Dictation** (Voice Access): free, on-device cleanup on Copilot+ PCs. The baseline
  a local app has to beat.

| App                          | Platforms              | Speech                                                                 | Cleanup                                | Notable                                                                          |
| ---------------------------- | ---------------------- | ---------------------------------------------------------------------- | -------------------------------------- | -------------------------------------------------------------------------------- |
| Superwhisper                 | Mac, Win, iOS, Android | Local (Whisper, Parakeet) or cloud                                     | Custom "modes"; cloud LLMs             | File transcription; $250 lifetime                                                |
| VoiceInk (GPL)               | Mac                    | Local: whisper.cpp, Parakeet, GGUF, SenseVoice                         | "Smart Modes"                          | App/URL modes, screen context, dictionary + replacements; $25+ once              |
| Aqua Voice                   | Mac, Win, mobile       | Own cloud model                                                        | Cloud, reads screen                    | Strong on jargon; voice commands on the top plan                                 |
| Willow Voice                 | Mac, Win, iOS          | Cloud (lighter free model); offline on Mac/iOS                         | Cloud                                  | Auto-learning dictionary; spoken "comma", "period", "new paragraph"; SOC 2/HIPAA |
| Typeless                     | All desktop and mobile | Cloud                                                                  | Cloud                                  | Per-app tones, team SSO                                                          |
| OpenWhispr (MIT)             | Mac, Win, Linux        | Local: whisper.cpp, Parakeet (sherpa-onnx) and others; or own API keys | Local llama.cpp (Qwen, Gemma) or cloud | Edits highlighted text in place, meetings with diarization, notes, MCP           |
| Handy (MIT, our origin)      | Mac, Win, Linux        | Local Whisper, Parakeet; Silero VAD                                    | Optional LLM                           | Transcription hook; reliable paste                                               |
| Windows Voice Access / Win+H | Windows 11             | On-device (Voice Access)                                               | AI cleanup on Copilot+ PCs             | Free, full voice control                                                         |

Spoken punctuation elsewhere: Windows 11 voice typing (Win+H) lists "period" / "full stop",
"comma", "colon", "semicolon", "question mark", "exclamation mark" / "point", "open quotes" /
"close quotes", single quotes, "open" / "left parentheses" and "close" / "right parentheses",
"hyphen", "minus sign", "n-dash", "m-dash", "ellipsis" / "dot dot dot", "new line" and "new
paragraph"; there is no plain "dash", and the page does not say whether a spoken mark overrides
its automatic punctuation. This app now has the quotes, parentheses, "hyphen", "em dash" and
"ellipsis" (`e0e59e20`), and a bare "dash" between words as an em dash (`96f515eb`); "dot dot
dot" is not reliable, as the recognizer writes one "dot".
Across six built-in dictation tools (Mac, iPhone, Windows voice typing, Word Dictate, Google
Docs, Gboard; Laxis cheat sheet, Sep 2026), only "period", "comma", "question mark" and "new
line" are on every list and "new paragraph" on five; capital-letter and delete commands differ
everywhere ("caps on", "cap", "capitalize …"; "scratch that", "delete that", "delete …").
Mac and iPhone open a quote with a bare "quote"; this app does too since `e3a6e672`, pairing it
with the next "end quote" and leaving "a quote unquote expert" as words. Lab F88–F94 cover this
app's layout commands (`38223d5a`).

Self-correction elsewhere: VoiceInk turns "The call is at nine. Actually, wait, eleven thirty."
into "The call is at 11:30."; FluidVoice reaches back across a sentence ("Sorry, I meant 9:30
am"); PopTalk ships a rule for "scratch that" / "delete that" as its own phrase and found that
local LLMs fumble "<A> no <B> instead" (meaning inverted) and "twelve actually five". Look-alikes
that must stay: "I'll scratch that idea", "No, thanks", "wait for the build", "actually twenty
people came". None of these documents a rule for a name swapped mid-sentence ("flying to Boston,
sorry, Denver"); Wispr says only that the correction stays when the speaker changes their mind,
and its LLM decides. This app's narrow rule for it (`5379bff9`) leaves a bare "no" out, because
"Oh no, Joe" is ordinary speech.

Switching apps: Superwhisper 3.5.2 (changelog entry dated Dec 3, 2026) imports vocabulary and
dictation history from Wispr Flow, Aqua Voice, Typeless and Willow Voice. This app's Dictionary
import reads only its own JSON file, so a switching user types their words again; a CSV of words
or `misspelling,correction` pairs, the format Wispr's own bulk import takes, would cover the common
case (backlog candidate).

Misheard forms elsewhere: Sarvam's Dictate API takes a vocabulary of up to 1,000 words, each with
an optional `sounds_like` list of the spellings its recognizer writes, and says it cannot bring
back a word recognition dropped; this app's Spoken Corrections play that role, while Custom Words
guess the misheard form with Soundex plus edit distance (a first vowel counts as any vowel since
Iteration 34). Name matchers elsewhere prefer Double Metaphone to Soundex for C/K and PH/F
spellings and weigh first letters more, at the cost of false matches between similar names.

## Local speech models

Open ASR Leaderboard snapshots differ by date; English average WER roughly: Qwen3-ASR-1.7B ≈5.4%,
Canary-Qwen-2.5B ≈5.6%, Parakeet TDT 0.6B v3 ≈5.7–6.3%, v2 ≈6.0%, Whisper large-v3 6.5–8%,
large-v3-turbo ≈7–7.6%. Parakeet is about 13× faster than Whisper large-v3. This app runs
Parakeet Unified EN 0.6B (GGUF, streaming-capable); the lab measured Whisper Turbo adding list
commas but taking 3.2 s, too slow for dictation. Parakeet already writes spoken numbers in
written form (inverse text normalization): on 12 synthetic number fixtures (times, money,
percentages, decimals, dates, a phone number, rupees) it wrote 22 of 24 clips acceptably; the
only fix needed was a space in "5:30pm" (Iteration 32).

Decoder biasing: transducer models (Parakeet TDT included) can boost hotwords during beam search
(NeMo phrase boosting since 2.5; sherpa-onnx hotwords with modified beam search). transcribe.cpp
0.6.0 (December 2026) added it to Parakeet's greedy TDT/RNN-T decoders: the terms form an
Aho-Corasick automaton over tokens, and once the model begins a term each further piece earns a
+3.0 logit bonus (the lowest that kept the recall gains without changing unrelated speech); it
never decides whether a word is written, so it cannot invent speech, no terms means bit-exact
output, and streaming and CTC heads ignore it. This app sends Custom Words there since Iteration
29 and keeps fuzzy matching after it (lab results in features.md).

Measured on this laptop (lab performance.md, December 2026): Parakeet TDT v2 and v3 and Canary
1B v2 (int8 ONNX) against the app's Parakeet Unified Q8 on 70 synthetic clips and three of
Akshat's: all within 2.2–2.8% WER with near-equal punctuation; TDT v2 35–40% faster, Canary
1.6–1.8× slower and best on Akshat's three. Qwen3-ASR-1.7B was not run in this comparison.

New open models (December 2026, vendor claims, not measured here): Cohere Transcribe 2 (2B) and
Transcribe 2 Nano (450M), Apache-2.0, 14 languages, offline only (no native streaming), cased and
punctuated output with verbatim and clean modes; Open ASR Leaderboard English averages 4.97% and
5.77% (9 sets), 4.39% and 5.22% (7 public sets), against Parakeet v3's ≈5.7–6.3%. The model card
lists GGUF runtimes including transcribe.cpp, the library this app already uses, but gives GPU
speeds only. Measured in the lab (performance.md, Iteration 67): Nano runs in this app unchanged
as a custom model, about 45% faster than Parakeet on the Snapdragon CPU with equal or slightly
better words, but it writes spoken punctuation itself, so only 215 of 254 formatting clips passed
(Parakeet 244); after Iteration 68's rules for its written forms 239 pass, the rest being its own
recognition errors. It gets no Custom Words decoder boost. Handy's model catalog 0.5.0 (Dec 7)
added both Cohere models; on its own benchmark Nano's English error is 4.05% against Parakeet
Unified's 3.99% at about 1.35× its CPU speed, and its English picks stay Parakeet Unified (best,
fast) and Qwen3-ASR 1.7B (accurate). This app lists Nano from that catalog since Iteration 70. Tether's TranscribePsy2
(627M, 25 European languages; 254M, 8) gives only projected leaderboard places so far.

## Punctuation models (the lab's main measured gap)

The lab's failures are list commas and sentence breaks inside one hold (performance.md). Small
local punctuation restorers exist: `punctuation_fullstop_truecase_english` (Apache-2.0, ONNX,
6-layer encoder; period, comma, question mark, acronyms, sentence boundaries and true-casing in
one pass) and `punctuation-restoration-small` (Apache-2.0, ONNX, 140M, 88 languages, no casing).
Measured (lab performance.md): `punctuation_fullstop_truecase_english` made every recognizer
worse (comma F1 from about 0.98 to 0.66, sentence breaks from 1.0 to 0.75–0.8, two questions
lost) and its casing was unreliable, so it is not adopted. On the lab's clips the recognizers
plus the app's rules already punctuate well; the remaining misses are technical terms.

## Local cleanup models (for messy speech and email layout)

Superwhisper's S1 family (blog post, Aug 19, 2026): S1-Voice (recognition) and S1-Language run
in its cloud; S1-mini is a 0.6B text model (484 MB) that runs on the device with no network
requests and has open weights on Hugging Face. It cleans a recognizer's raw text only: a
five-step casual-to-formal tone, automatic list and email formatting, fillers and
self-corrections, and numbers, dates and email addresses. Superwhisper reports 94.8% token
accuracy and an 11.6% edit error on 7,519 held-out cases (its own test); reviewers say it is
English-only and limited to its Message and Mail modes. Commentators on local dictation note that
one or two sentences give a small model little context, so cleanup prompts should stay narrow.
Measured in the lab (Iteration 53, Snapdragon CPU): S1-mini made 18 of 28 messy synthetic clips
exact against 5 for the app's rules and 5 for Qwen3-1.7B with a generic prompt, at about 0.55 s
per text; on clean text it rewrites number and time style ("6pm", "10", "2,000"), so it needs a
gate or a format guard (ROADMAP accuracy item 1). Its license is Apache-2.0 plus keeping its name,
LICENSE and NOTICE, so a separate download with those files is allowed. Reviews of Superwhisper's
local mode describe the same pairing this app would have: Parakeet recognition, then a local
cleanup model, with nothing leaving the machine.

Other open cleanup models (Hugging Face model cards, self-reported, December 2026):

- Spokenly Cleanup 1 (October 2026): a Qwen3-0.6B-Base fine-tune, Apache-2.0 with a NOTICE, that
  Spokenly runs on Windows and Linux as a 639 MB Q8_0 GGUF on llama.cpp (Core ML on the Mac); off
  by default, one-time download. It removes fillers and repeats, applies spoken corrections and
  writes punctuation, capitals and digits without rewording. Its plain prompt (`tone:`, `before:`,
  `text:` lines, then `out:`) takes the text before the cursor, so it can continue a sentence
  mid-field; Spokenly quotes about 0.3 s for one or two sentences on a 6-core desktop CPU. Trained
  mostly on generated sentences with simulated speech errors; no accuracy numbers published. In
  the lab it ties S1-mini behind the gate (17/28 messy clips exact) at the same speed (median
  0.57 s) and rewrites almost no clean text even ungated (1/78 against 14/78), so it is now the
  chosen cleanup model.
- Quill (Quobi): Qwen3.5 fine-tunes at 0.8B, 2B and 4B, Apache-2.0, GGUF Q4_K_M (0.8B is about
  505 MB). Claims fillers, punctuation and capitals, self-corrections, false starts and stutters;
  no numbers published. Measured in the lab behind the same gate and guard (performance.md):
  0.8B 11/28 and 2B 14/28 messy clips exact against S1-mini's 17/28, and slower on the
  Snapdragon CPU (median 0.86 s and 1.06 s); the 0.8B is verbatim by design and keeps "um" and
  spoken corrections.
- mumble-cleanup: a Qwen2.5-0.5B LoRA, Apache-2.0, with an int8 ONNX build; trained on 688
  synthetic pairs, no results published.
- Herald cleanup 1.7B (Herald, a private offline dictation app; November 2026): a Qwen3-1.7B
  fine-tune, Apache-2.0 with a NOTICE, one 1.83 GB Q8_0 GGUF for llama.cpp, meant for 8–16 GB
  computers; trained on public recordings' transcripts and generated dictations. No accuracy
  numbers published. Not tried: three times Spokenly's size, so it would likely miss the 1.5 s
  limit on the Snapdragon CPU.
- Halo dictation cleanup (December 2026, a competition entry): a Qwen2.5-0.5B-Instruct full
  fine-tune, Apache-2.0, Transformers weights only; it reports 212 of 292 test cases fully right
  on its own set. No GGUF build, so not usable here as is.
- LC-lfm2.5-350m: a LiquidAI LFM2.5-350M fine-tune (course corrections 13/16 on its own judged
  set) under the lfm-open license and only as an MLX (Apple) build, so not usable here as is.

AssemblyAI's Voice Standard Bench has a dictation-cleanup task (synthetic set; exact match, WER,
punctuation, capitals, commands; Oct 2026), but it does not score filler removal or
self-corrections, so it cannot rank models for messy speech.

Runtime: llama.cpp kept its build-number releases after v1.0.0 (Nov 13, 2026), whose `llama-server`
gained SSRF, CORS and DNS-rebinding hardening; the lab's b13341 (Dec 15) is later and includes
it. That matters for the app-managed server, which any local web page could otherwise reach on
its loopback port; the app also gives it a random API key.

## What users of the open-source apps ask for (December 2026)

- **OpenWhispr 1.12.7 (Dec 14)** pastes into the app where recording started and recognizes a
  microphone under another name; Dec 11 added `/` variables in snippets and Ribbon 1 as its
  default local model; Dec 17 a Windows text monitor that learns corrections; Nov 24 picks up a
  microphone that drops during a recording. Open requests: a paste-last key, hold and tap together,
  a second shortcut that skips cleanup, a profile for each shortcut.
- **Handy's most-wanted issues:** the clipboard's old content pasted instead of the text, mute
  problems, one key for both hold and double-tap, and spoken punctuation.
- Already here: paste-last, hold or tap on one key, spoken punctuation, dictations kept out of
  Windows clipboard history. Taken in Iteration 104: paste where it started, backup microphones,
  the highlighted-word shortcut. Next candidates: ROADMAP.md.

## What rivals shipped, October to December 2026

From their changelogs; vendor claims, not tried here.

- **Willow:** 20-minute dictations with a countdown for the last 30 seconds, a microphone priority
  list, dictionary import from other apps, and muting your microphone in Zoom or Meet while you
  dictate.
- **Spokenly:** turns system sound down instead of muting it, skips recordings with no microphone
  signal, asks before transcribing files over an hour, shows cleanup time in History.
- **Superwhisper (Mac):** turns other apps' sound down, hides recordings without speech from
  History, imports vocabulary, double-tap shortcuts, drawing on the screen while talking.
- **Aqua Voice:** Avalon 2.0 resolves fillers, repeats and self-corrections in the speech model;
  dictionary words matched by sound; a command-line tool.
- **OpenWhispr:** dictation audio survives a crash, a dropped microphone is picked up during the
  recording, the cleanup model warms while you speak.
- Taken in Iteration 105: the lost microphone, the crash copy, turning sound down, and leaving out
  recordings without words. Not taken: muting calls (it changes another app's state), drawing on the
  screen, and a dictation length limit (this app has none to count down to).
- Taken in Iteration 106: a question before a very long file (Spokenly), names from the text box and
  a one-key fix (Wispr Flow), recent dictations in the tray, snippets from highlighted text, and
  meeting export with subtitles.

- Seventeenth look (December 25, [Wispr Flow](https://wisprflow.ai/whats-new),
  [Willow](https://willowvoice.com/changelog) and Handy's commits since 0.10.3): no new feature to take. Wispr's switching apps while
  dictating is for iPhone only. New there but not wanted here: slides taken from a shared screen, a year in words, joining connected
  AI apps. Willow fixed a dictation cancelled after unlocking the PC; locking is handled here already (`screen_lock.rs`). Handy's fix for a
  freeze when Windows Explorer restarts was already in; its recorder update was taken in Iteration 135.
- Second look (December 23): Aqua's Avalon 2.0 also turns spoken numbers into digits; Superwhisper
  made Cohere Transcribe 2 its Mac default; Willow keeps a dictation out of the running meeting's
  recording and allows 20-minute dictations on Windows; Spokenly transcribes files in the
  background with a cancel for each; Wispr searches meetings by any of the words, best match first;
  OpenWhispr records call audio from every output device. Its users' top open requests: tap and hold
  together, a cancel while holding, and transcribing a meeting's audio after the call. Taken in
  Iteration 107: keeping dictations out of a meeting and search by any word.
- Third look (December 23, open requests at Handy and OpenWhispr): audio in History that plays on
  after the window closes, a Bluetooth microphone on Windows that loses most of a recording
  without an error, no dictation in chosen apps, correcting the text before it is pasted, and tags
  and a timeline for meetings. The first three were taken in
  Iteration 108; correcting before the paste waits. Wispr Flow had no new Windows
  dictation feature.
- Fourth look (December 23, meeting apps): MacWhisper remembers speakers' voices across recordings,
  Char moves a transcript part to another speaker by hand, AirgapAI Transcribe renames a speaker
  everywhere, Summit and Hedy mark highlights in a meeting, and Steno folds notes typed during the
  recording into its summary. Taken in Iteration 109: moving a part to another speaker and the
  meeting's time in your notes. Tags for meetings wait.
- Fifth look (December 23, dictation): Wispr Flow had no new Windows dictation feature; it added a
  Linux app, Logitech keys that start it, and one page for dictation and meeting statistics with
  words per app (Status here already lists the top programs). OpenWhispr 1.12.6 shows its pill on the screen in use (here already). Handy
  0.10.1 to 0.10.3 stopped pasting a transcript that is only a period, reads Opus files (`.ogg`,
  `.webm`), falls back to another sound buffer when Windows refuses one, and says when the
  microphone sends only silence. Its most wanted ideas that are missing here: double-tap to
  start, and a language or model for each shortcut. Taken in Iteration 110: the lone period,
  double-tap, and tags for meetings from the third look.
- Sixth look (December 23, changelogs and open requests): Superwhisper 3.2.2 imports vocabulary
  and history from other dictation apps, and 3.5.0 put History on its home page; VoiceInk's users
  ask for timestamps on transcribed files, and OpenWhispr's for editing before the paste. Requests
  that are here already: no pastes in the clipboard history, waiting for held shortcut keys, pasting
  where the dictation started, turning other sound down, and copying the last dictation from the
  tray. Missing here: marks and talk time in a meeting, a reminder that one is still recording,
  timestamps for a file, and one file that carries the settings to another computer.
- Seventh look (December 23, bug reports and changelogs): Handy fixed a Windows freeze at sign-in
  (tray and shortcut both dead) that comes from the window library pinned here too; taken in
  Iteration 111. Also open there: a headset's Play/Pause key can't be saved as a shortcut, because
  Windows never sends its release. OpenWhispr's users ask that an empty recording should not block
  the next one, for Caps Lock as the shortcut, and for a stop after some silence. VoiceInk's ask
  for a week-over-week comparison and a daily goal in the statistics. Willow added a way back to
  the last conversation from its idle bar, and MacWhisper 16.2 date-first file names for exports.
- Eighth look (December 23, releases and open requests on GitHub): VoiceInk 2.30 redesigned its app,
  added a search inside it and a volume for its sounds, and leaves the text on the clipboard when a
  paste fails. OpenWhispr 1.12.7 resizes its window with Ctrl+plus. Asked for at both: correcting the
  text before it is pasted. Handy's first-start window is cut off at 150% display scaling, and its
  newest release is still 0.10.3. Taken in Iteration 113: a settings search, page keys, text size, the
  week-over-week comparison, dated meeting files and the stop after silence. Waiting: correcting
  before the paste, a headset's Play/Pause key and Caps Lock as the shortcut.
- Ninth look (December 23, changelogs): Superwhisper 3.9 adds screenshots inside a dictation and a
  search through its modes, 3.8 starts faster with Bluetooth headphones, and 3.6 brought Cohere
  Transcribe 2 offline. Wispr Flow has a Linux app where Caps Lock is held to talk. OpenWhispr 1.12
  pastes into the app where recording started (here since v0.15.0) and dropped its wake words.
  Windows' own dictation undoes the last one with "scratch that". Taken in Iteration 116: correcting
  or taking back the last dictation, the daily goal and a place to try the text rules. Caps Lock
  already works here as a shortcut. Waiting: correcting before the paste, and Play/Pause.
- Tenth look (December 23, spoken editing): Windows Voice Access and Dragon both change the text
  just dictated by voice (delete it, undo, change its capitals, select the last sentence).
  Users report such commands hitting the wrong sentence, so here the text must match exactly.
  Spokenly's Windows app has offline cleanup; Willow imports a dictionary from rivals. Taken in
  Iteration 117: commands for the last dictation, and a list of what can be said.

- Eleventh look (December 24, issues, releases and READMEs of the popular GitHub dictation apps;
  FluidVoice, Amical, OpenTypeless, SpeakoFlow, SayIt and HoldSpeak for the first time, besides
  Handy, OpenWhispr and VoiceInk; read for ideas, no code taken). The same faults come up
  everywhere: the clipboard's old text pasted, words lost at the start or end, shortcut keys still
  held during the paste, the microphone on a second channel, a cancelled recording lost. This app
  already handles those. Also right here, on synthetic clips: money, data speeds and sizes, percent
  and phone numbers, and no text from silence or noise. New ideas: spoken emoji (FluidVoice), a hint
  to use a wired microphone after Bluetooth (Amical), British spelling and a marked-up screenshot
  sent with the words (OpenWhispr), a preview card before typing (HoldSpeak), reminders by voice
  (SpeakoFlow; belongs to the spoken-commands plan). Handy's recorder library fixed sound lost over
  Remote Desktop in 0.1.1 and 0.1.2; Iteration 135 moved this app to 0.1.2. Taken in Iteration 128: emoji.

**Nixi (heynixi.app)**, a free, closed-source Windows voice assistant, from a separate look at its
public pages only (its licence forbids reverse engineering): it runs spoken commands on a key, which
prompted this app's own spoken commands ([architecture.md](architecture.md#spoken-commands)). Its licences page lists Parakeet TDT 0.6B v3, optional Whisper, Silero VAD and small Qwen models
on llama.cpp, so its dictation is close to this app's. Not accepted: a notch-style status area, a
wake word, questions about something circled on screen, and a step-by-step agent. Akshat has since approved all four ([todo.md](todo.md)).

**Asking about the screen on the computer itself** (project pages, December 25, not tried): Ambient (LukeSutor/ambient) draws
a snipping-style box and gives its text to a local Qwen3-VL 2B, so charts and colours are lost; Focus (AidenAI-IO/focus) and
OpenBlob send screenshots to a model server the user sets up. Aqua Voice's Screenshot pen does it in the cloud. In the lab
([performance.md](https://github.com/akshatksingh18/voice-workspace/blob/main/performance.md)) a model that sees the picture beat text alone, and Qwen3.5-4B was the most dependable; the app runs the 2B, which answers in half the time.

**Working a window step by step, quickly** (project pages and papers, December 26, not tried unless said):

- OpenAI's Skydive (December 2026) feels instant because one large model watches a live video of the whole desktop and listens at the same
  time, so it starts acting before the request ends. That runs on OpenAI's side as far as its pages tell, so the
  screen leaves the computer. Not an option here (architecture.md, _On this computer only_).
- Taken: no model where the words already name the control; and, from papers about agents on phones (DroidPrefill, Tandem), the fixed
  part of the question first so that it is read once, the window read before the request is known, and an answer that chooses instead of
  explaining.
- Not taken: the Snapdragon's AI chip through llama.cpp reads about three times faster than the processor but writes at half its speed,
  and Windows only lets it run in test-signing mode, which nobody should have to switch on. Guessing words ahead (speculative decoding)
  made short answers slower in Tandem. A tiny model such as FunctionGemma 270M would need its own training on made-up windows first.

**Helpers that work in windows, second look** (web search only, December 26, not tried): Windows-Use (open source) reads windows through the
same accessibility interface, but with a language model for every step. ZEHEN is a voice agent that works offline. Reviews of Skydive like the
speed and fear for privacy, cost and a click on the wrong thing. None of the pages found offers to put back what the helper changed.
Windows Voice Access now lets people set how long it waits before acting; Wispr Flow added folders for meetings. Taken in Iteration 141: putting changes back,
sliders and number boxes, another request from the last card, and naming what can be used when nothing fits.

## Sources

Second look at helpers: pypi.org/project/windows-use, sourceforge.net/projects/zehen, support.microsoft.com (what is new in voice access),
wisprflow.ai/whats-new, computerworld.com and pcworld.com (Voice Access), stork.ai and theoutpost.ai (Skydive).
Speed look: learn.chatgpt.com/docs/features/skydive, macstories.net (Skydive), arxiv.org/html/2611.20772 (DroidPrefill),
arxiv.org/html/2610.26660 (Tandem), github.com/ggml-org/llama.cpp docs/backend/snapdragon, pkowalski.com/local-llms-snapdragon-x-elite,
ai.google.dev/gemma/docs/functiongemma.
Twelfth look: wisprflow.ai/whats-new, releasebot.io/updates/wispr-flow, digitaltrends.com (Wispr Flow
asked its haters), ca.trustpilot.com/review/wisprflow.ai, willowvoice.com/changelog,
superwhisper.com/changelog, github.com issues of cjpais/Handy, OpenWhispr/openwhispr and
Beingpax/VoiceInk.
Eleventh look: claude.com/changelog/dictate-with-quick-write, willowvoice.com/changelog,
superwhisper.com/changelog, raycast.com/changelog/windows, wisprflow.ai/whats-new, docs.wisprflow.ai
(moving the bar, hands-free, shortcuts, bar not appearing).
December follow-up: support.microsoft.com (Voice Access "Edit text with voice", Dragon Medical One
voice commands), willowvoice.com/changelog, spokenly.app/windows, wisprflow.ai/whats-new, releasebot.io/updates/wispr-flow,
producthunt.com/products/wisprflow, openwhispr.com/changelog, github.com/OpenWhispr/openwhispr/issues,
github.com/cjpais/Handy/issues, getvoibe.com (best Windows dictation apps).
Comparison pass: docs.wisprflow.ai (Context Awareness, Transforms, Command Mode, hands-free,
shortcuts, dictionary, external audio devices, terminals, IDEs, Notetaker pages), openwhispr.com/changelog,
aquavoice.com/changelog, superwhisper.com/changelog and its Windows page, spokenly.app/changelog,
voicetypr.com, github.com/cjpais/Handy/releases, support.microsoft.com (Fluid dictation), digitaltrends.com
(Wispr feedback, July 2026), Hugging Face OpenWhispr. Wispr: wisprflow.ai/post/technical-challenges, wisprflow.ai/whats-new (the changelog),
wisprflow.ai/research/voice-arena (Dictation Bench, Nov 2026), docs.wisprflow.ai (Smart Formatting &
Backtrack; Teach Flow your words with the dictionary; Transcription suddenly got worse; How do I
bulk import dictionary items and snippets), 9to5mac.com (Canto-2, Nov 2026), wisprflow.ai/features
and diyai.io's Wispr Flow review (Backtrack examples), support.microsoft.com (Dictate your documents
in Word; Use voice typing to talk instead of type on your PC), getvoibe.com (Smart Formatting help),
forasoft.com's Wispr Flow walkthrough, voice-list.com's June 2026 accuracy article, Wikipedia "Wispr
Flow". Competitors: usevoicy.com and flit.fyi alternatives guides (each by a competitor), laxis.com
("Dictation Commands: The Cross-Platform Cheat Sheet", Sep 2026), roadmap.wisprflow.ai/changelog
and pricingsaas.com (Wispr's December changes), superwhisper.com/changelog and
superwhisper.com/blog/s1, spokenly.app/docs/local-model-cleanup, Hugging Face model cards of
spokenly/cleanup-1 (and -gguf), Quobi/Quill, adikuma/mumble-cleanup,
herald-dictation/herald-cleanup-1.7B-GGUF, hemlo231/halo-dictation-cleanup-qwen2.5-0.5b-sft and
vasanth009/LC-lfm2.5-350m, github.com/ggml-org/llama.cpp releases (v1.0.0, b13341), techcrunch.com (Cohere Transcribe 2,
Dec 7, 2026) and the Hugging Face cards CohereLabs/cohere-transcribe-2.0 and -nano,
letsdatascience.com (TranscribePsy2), assemblyai.com/blog/best-llms-dictation-cleanup, GitHub
READMEs of VoiceInk, OpenWhispr and Handy, GitHub issues adamclark64/figg#94 and
thirteen37/PopTalk#98. Models: Open ASR Leaderboard summaries (northflank.com, speechdata.ai,
pinggy.io), docs.sarvam.ai (Dictate custom vocabulary), ml6.eu (voice AI name matching), NVIDIA NeMo
word-boosting docs, sherpa-onnx hotwords docs, transcribe.cpp `docs/prompting.md`
(handy-computer/transcribe.cpp on GitHub, 0.6.0), Hugging Face model cards of the two punctuation
models.
