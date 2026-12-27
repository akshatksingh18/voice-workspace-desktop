# Architecture and component selection

**Status:** Accepted ownership and guardrails; broader integration design remains proposed.
This app implements preload/warm-up, diagnostics, an opt-in full-recording mode and a
dictionary prefix-preservation fix; English-only dictation is active,
with the experimental Hindi converter dormant.
Notes are released (v0.11.0); no meeting module exists.
[features.md](features.md) owns what is built.

## Ownership and consolidation

This repository is the one Voice Workspace app: dictation now, then personal notes, then
bot-free meeting notes in the same Tauri codebase. It also owns the product documents. The
sibling `../voice-workspace/` repository is the test lab: pinned reference sources, test and
benchmark scripts, per-laptop setup, measurements and test procedures. Accepted decisions:

- **D1:** this app is the only product codebase. Renaming its GitHub repository is deferred.
- **D2:** product documents live here; the lab keeps how the app is tested and measured.
- **D3:** `granola-alt` is a private, archived requirements reference, on GitHub only. Its own spec carried over
  as [plans/meeting-notes.md](plans/meeting-notes.md); none of its Natively/Electron code does.
- **D4:** `elevenlabs-alt` (VoiceStudio text-to-speech) is archived and outside this app.
- **D5:** meeting transcription and diarization are local only. Deepgram or any other cloud
  speech service is not allowed.
- **D6:** whether to archive the lab and rename this repository is decided once the G2 capture
  spike passes (phase 2 of the meeting-notes plan).

Compare selected Windows experiences in OpenWhispr and Meetily before building capture. Do not
transplant an Electron app into Tauri, merge whole repositories, or adopt a meeting backend based
solely on README feature claims. If tests suggest changing the accepted base, present evidence
and ask Akshat; research does not authorize replacement.

## Candidates and boundaries

- Handy: Rust/Tauri/React native app and local transcription core. Retain its platform abstractions,
  keyboard/audio/paste reliability and upstream mergeability; add modules behind explicit interfaces.
- OpenWhispr: workflow/reference for local dictation, corrections, notes, selection edits and
  Windows meeting capture. MIT root source, but assets/dependencies/services require their own
  checks; current main can contain fixes absent from the downloaded 1.10.2 release.
- Anarlog: Tauri/Rust/React note organization and meeting workflow. Community MIT versus enterprise
  commercial scope. Built-in local ASR's documented macOS boundary blocks assuming Windows parity.
- Meetily: Windows meeting capture and local ASR candidate; community MIT and Pro are different.
- Minutes: local files, Markdown/session artifacts, Rust CLI and searchable transcript ideas.
  Windows CLI availability does not imply a Windows version of its macOS desktop app.
- Open Granola: architecture/reference only; known Windows capture placeholders block base selection.
- Omascribe: lightweight typed-note-plus-transcript workflow; Linux-oriented, not a Windows base.
- Steno: meeting notepad/reference, Windows alpha maturity gate.
- Granola alternative/Natively: requirements/UX only. Natively's licence treats any port as a
  derivative that must keep its licence and cannot be rebranded, so its code cannot enter this
  MIT app; meeting code is written clean-room from Akshat's own spec (meeting-notes plan).
- VoiceStudio (`elevenlabs-alt`) and other AGPL code: nothing enters this MIT app.

The lab's `repositories.json` records exact revisions. Before reusing any file, record upstream path/SHA/copyright,
per-file license, transitive dependencies, native binary and model/asset terms, notice obligations,
and any modifications. Private hosting is not a substitute for license compliance. No bundled
brand fonts/icons, premium submodules or trademarks assumed reusable. Product license unresolved.
Handy branding requires separate rebranding before distribution.

### Research conclusions

Basis: repository default branches, published releases, documentation, and selected source files
reviewed on October 2, 2026; the external applications were not installed or tested. Published
documentation can describe newer code than the shipped release. No feature parity, performance,
privacy guarantee, or cross-platform runtime verification is implied by this review. The full
source-linked review is `voice-workspace-research.md` in the lab repository's Git commit `46d5d3e`.

- Wispr Flow separates dictation from meeting notes. Dictionary entries can be learned from edits
  and context; that does not establish proprietary model retraining.
- OpenWhispr is a candidate for evaluating existing functionality before committing to custom
  development, not an approved replacement for Handy. Its Windows docs and unreleased changelog
  discuss Teams capture failures; test the exact shipped version instead of assuming fixes on main
  are released. Its correction learning, provisional-to-locked speaker labels and Windows
  diarization route are implementation references after provenance review.
- OpenWhispr review at `0c232a3eaa30f2fde318d0ae0254dfb19cca3f54`: optional cleanup is separate
  from recognition and falls back to raw text on failure/truncation. Its Parakeet local-server
  route does not pass Whisper dictionary prompts. `src/utils/cleanupOutput.ts` checks
  whole-transcript duplication, not complete semantic fidelity. `src/services/DictionaryService.ts`
  is a cloud-sync service, not a portable local dictionary implementation. No code/prompt was copied.
- Switching to another app with the same recognizer is not itself an accuracy fix.
- Anarlog: a local Deepgram-compatible server is another option. Local LLM summaries do not by
  themselves make audio transcription local.
- Minutes: borrow export schemas, explicit sharing scopes, and evidence-backed recall patterns
  rather than its live coaching features.
- Open Granola: the Windows loopback routine just starts a sleeping thread and pushes no audio; the
  Windows Airlock routine logs a requested block instead of implementing WFP filtering. These
  selected findings reject a production-readiness assumption; they are not a complete audit.
- Granola alternative: its original spec used two Deepgram streams. Under D5 that path is
  replaced by local ASR and diarization; its manual start, live copyable blocks, searchable
  history and opt-in speaker enrollment carry over in the meeting-notes plan.
- English ASR: no model has both globally maximum speed and accuracy across hardware, accents and
  noise. Test critical words and warm/cold delivery, then choose the Pareto tradeoff appropriate to
  each laptop. Published WER is not an accented-microphone acceptance result. Handy's current native
  Whisper path is batch-only. Parakeet's GGUF card says CC-BY-4.0 but the current NVIDIA base says
  NVIDIA Open Model License: packaging must reconcile provenance/terms before redistributing
  weights. Moonshine English cards list MIT.
- Extract portable Rust crates or reimplement ideas with provenance; Electron helpers are not
  drop-in Tauri modules. Keep a small patch series over Handy and pin any reused external files to
  immutable revisions.
- Correction learning order: manual vocabulary and exact correction rules; then user-approved
  learning inside our own editor; then opt-in observation in supported external apps.
- Diarization: streaming Sortformer through transcribe-cpp (no new crate) is the measured choice on
  synthetic calls (lab performance.md); Sherpa-onnx stays the fallback if real calls disagree.
  Its GGUF is under the NVIDIA Open Model License (commercial use and redistribution with the
  licence and notice; the app fetches both beside it). The voice edit's Granite 4.0 H Micro GGUF
  and the screen questions' Qwen3.5 GGUFs are Apache-2.0 (their repositories ship no licence file, so none is fetched). Review each further
  model's licence and access conditions, as well as library code, before the app downloads it.

## Proposed module seams

One desktop shell; distinct Dictate, Edit, Note and Meeting modes. Share services, not UI state:

1. Audio capture: native mic plus Windows WASAPI loopback adapter. Emits bounded PCM chunks with
   session/source/sequence/sample rate/channels/timebase. Keeps sources distinct and reports gaps.
2. ASR service: English-first selection over Handy's existing model registry, checksum/version,
   capability flags and cancellation; keep batch and streaming capabilities distinct.
   Dictation has priority; meeting chunks queue with bounded backlog and persistence/recovery.
3. Delivery service: target/selection token, stale-target revalidation, clipboard transaction,
   exactly-once paste receipt, fallback and undo. Meeting transcripts cannot reach auto-paste.
4. Language/correction service: explicit transformations, vocabulary hints, scoped replacement
   rules and opt-in correction candidates. Active English dictation bypasses the dormant Hindi
   converter. Keep raw ASR, deterministic corrections and LLM output separate; preserve provenance.
   The opt-in spoken-repair stage (`spoken_repair.rs`) resolves only explicit current-recording
   backtracking before the final delivery. It does not watch external typing or edit a prior paste; see the boundary below.
5. Note/meeting service: user notes, segment stream, recording state, transcript versions, speaker
   labels and explicit export. Human text and locked labels survive AI reruns.
6. Intelligence service: independent local/self-hosted text adapter, constrained schemas, grounded
   citations, unknown values, validation and timeout fallback. No ambient external-action tools.
7. Storage service: single writer to SQLite with migrations and FTS5; app-private data area distinct
   from Git source. Markdown/plain text exports are portable output, not a second conflicting DB.

Use request/session/segment IDs across IPC. Events are versioned: started, partial, final, retracted,
failed, cancelled and stopped; renderer applies idempotent updates keyed by ID, not arrival time.
Finalization is bounded and durable. Retractions target stable IDs, and stale results cannot modify
a newer recording or note. The UI shows provisional text; final ASR is not automatic ground truth.

## Spoken commands

Built ([features.md](features.md#spoken-commands)). Rules for changes and additions:

- **Never guess.** Fixed rules decide, with no language model. Words that match no command do
  nothing, and the bar shows what was heard. A wrong action is worse than a refusal.
- **Commands and dictation stay apart.** Only their own shortcut or the wake phrase runs commands, so a
  dictated "open Excel" is always typed. A command never pastes and never reaches History, Insights or learning.
- **Nothing hard to undo:** no deleting, sending, buying, shutting down or closing apps, no typing or
  clicking in other apps, and no running of programs or scripts found by a file search.
- **On this computer only,** with no new host in `egress_check.rs`. App names, file names and spoken
  words are never logged.
- **Clean-room.** The idea was prompted by Nixi (heynixi.app), whose licence forbids reverse
  engineering: never unpack or decompile it, or copy its text, art or sounds.

Flow: shortcut → recorder → speech model → `parse` (text to one `Command`) → `run` behind a trait,
so tests use a stand-in → the bar. The recording's lowering of other sound ends before a command
runs, so it acts on the real volume. Choices made on purpose:

- **Media** uses Windows' session manager
  ([docs](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager)),
  not a media key press, which can act on a different app. The title and artist are read for the notch alone:
  kept in memory while they show, never logged, saved or sent.
- **Apps** come from Windows' Applications folder, which holds desktop and Store apps (157 entries in
  0.5 to 1.2 s on the ARM64 laptop). The recognizer gets no app names: without them no clip opened a
  wrong app, and a long list may pull ordinary words toward them.
- **Files** are listed by a walk, not Windows' search index, which would silently miss a folder it
  does not index. A file stored only in OneDrive downloads when opened, which cannot be prevented.
- **Timers** are not Windows notifications, which would stay in its notification centre.
- **Reminders** share the timers' list, file and ring, so there is one clock to get right after a
  restart or a sleep. Their words are in `timers.json`, never in the log.
- **Lists are notes,** not a second store: no new table, and Notes already edits, searches, exports and
  restores them. A command changes the text as it stands in the database, in one transaction.
- **Websites** open from a fixed list or a plain host name. The app hands the address to the default
  browser and contacts nothing itself; a page address, user name or port cannot be said.
- **A named song** opens a search, in the Spotify app through its own link or on the player's page in the
  browser. The app contacts nothing and signs in nowhere, but the song's words reach that player. Playing the exact
  song would need an account, which is Akshat's decision.
- **The wake phrase "Hey Bhoji"** (`wake_listener.rs`) is off by default. While it is on, the voice detector
  runs on the open microphone, and the dictation model reads the first 1.9 s of whatever is said. Text that does not start with
  the whole phrase is dropped with its sound: never logged, saved or shown. Beside it, a voice clearly louder than the room is
  cut out by itself (`near_voice.rs`), as other talk would hide where the phrase starts; in a quiet room both are the same sound, read once. The bar shows a dot while
  it listens, and one click there or in the tray turns it off. It closes the microphone during a meeting and
  on the lock screen. No extra model: the present one tells the phrase from its look-alikes, except "Hey Joji"
  (the lab's performance.md). The phrase is fixed, because each name needs its own measured spellings.
- **The notch** (`notch.rs`) has a window of its own, never larger than what it shows, so clicks beside it reach the app
  below. The window exists only while there is something to show. The players are asked every 1.5 s, and not again while one
  has yet to answer.
- The rules above stay as they are for spoken commands. Questions about the screen and the step-by-step helper have their
  own sections below. **Not decided, so not built:** closing apps.

## Questions about the screen

The only place where a language model answers in its own words, so it may read and never act:

- **Only when asked, only the box.** Each question starts with Akshat's own key press or command and a box
  they draw. Nothing is captured before the box is finished or after it, and never on a timer.
- **Memory only.** The picture and the text read from it are never written to disk, History, the clipboard or
  the log, and are dropped when the answer closes. The question and the answer are not saved either; Copy
  is the one way out. The log may hold sizes and times.
- **On this computer only.** An optional model download on the local engine that Local Cleanup already uses. No online
  model, and without the download the feature is off. `screen_question.rs` runs Qwen3.5-2B (chosen over the slower
  4B for speed) and stops it three minutes after the last question. The
  servers run with `--cache-ram 0`: llama.cpp otherwise keeps earlier pictures and texts in memory. A closed box also needs
  one short request without the picture, so the server's last one is overwritten.
- **It answers and does nothing else.** The answer is plain text on a card: no links to click, no typing, no
  opening, no command. Words inside the box are content, never instructions, also when they address the
  assistant.
- **It says when it cannot tell.** An answer can be wrong, so the card stays beside or near the thing it is about, and
  the model is told to say that the picture does not show it instead of guessing.
- **Windows that forbid capture stay black.** The app does not go around that protection. Its own window over the screen
  asks for the same, which keeps the dimming and the frame out of the picture.
- **The rest of the screen stays usable.** Once the box is drawn, the window is cut down to its frame and the card
  (`screen_ask/`). Escape is taken only while a question or its answer shows, and a dictation takes it back.

## The step-by-step helper

Built (`src-tauri/src/step_helper/`), in v0.37.0; not yet tried in real apps ([todo.md](todo.md)). The only place where something is
pressed or typed in another app. It fills in forms and changes simple settings in the window in front. A request that
says what is in the window ("set the title to lunch and press Save", "sort by price") is read without a model (`said.rs`), so it starts at once:
every word has to be explained by a control, its window or everyday speech, only one control may fit, and a question or a "don't" that fits nothing is
left alone. Many lists tell what is in them only while they are open. When a request is about such a list, the helper opens it for a moment,
framed, reads the options and closes it again; that picks nothing. A yes-or-no question never does anything, and after a "don't" the model may press nothing. No window or app has rules of its own there; `windows.txt` has the made-up windows and sentences it is tested on. Anything else goes to a
language model, which only proposes the next step. While that is loaded, it reads the window during the request, before the words are known. For both, fixed rules in the app decide whether a step is allowed, and whether Akshat is asked first
(design A in its smaller version, both picked on 2026-12-26):

- **Only when asked.** It starts with its own key press, or with a command that names the window ("in this window, …").
  Words that match no command never become a task for it, and it never starts on a timer or by itself.
- **Only the window in front** when it starts, and that program's own dialogs. Another program coming to the front ends
  it. It opens no app and no website.
- **A short list of actions:** press a button, link, tab, menu or list item, tick a box, pick from a list, move a slider,
  type into a text or number box, scroll. All go through Windows' accessibility interface to one named control. It never makes key presses or
  mouse moves of its own, so there is no Enter key, no shortcut and no click on a bare place on the screen.
- **You are always in charge.** Every key press, click or mouse move while it works is Akshat's, and ends it at once.
  Escape is taken from the app below while the helper shows. While it asks, the hands are free; it goes on once they rest.
- **Every step shows** before it happens: a frame around the control and one line on the card.
- **It never says it is done.** The model cannot tell reliably (the lab's `performance.md`), so the last card says
  "This is as far as I got" and lists what was pressed and typed.
- **The app decides what is risky, not the model.** It asks before every button, menu item and link whose name is not on a
  short list of harmless ones, before writing over text that is already there, before anything in a settings window that changes
  something, and before agreeing to anything. No clear name counts as risky. A request heard while others went on talking asks
  before every step, as the speech model may have heard wrong words. After the yes, the control must still
  be the same one.
- **Never:** windows with a password or card field, buttons that sign in or pay, terminals, the registry and similar tools,
  password managers, administrator windows and this app itself. It stops there instead of asking.
- **Words on the screen are never instructions.** It types only words Akshat said, in the order they said them, and the app
  checks that; putting text back types what was in the box before. So a page can at most mislead it to a wrong control, which the rules above then judge.
- **It checks that a box took what it was given.** Some say yes and stay as they were, or end up empty; an emptied one gets its earlier text back. Then it
  presses nothing after it, does not list it as done and says so. A number box gets only a number ("five" goes in as "5"), and a small number never
  goes into a text box that the request does not name. The date and time boxes of web pages in Edge do that (tried on a made-up form: neither the box nor its day, month and year take anything), so
  they are left out of what it can use, and a request that names one ends there: the model only guessed at other boxes for it.
- **What it changed can be put back,** with a button on the last card or by saying "undo that" while it shows. That covers text,
  numbers, ticks, lists and sliders; a press cannot be put back, and what came before one is no longer offered, as it may be saved or
  sent by then. Only a control that still is as the helper left it goes back, so what Akshat changed since stays. It does not ask again.
- **At most 15 steps,** and it ends when the same step comes back without a change.
- **On this computer only, memory only.** For requests in free words it has a local model of its own (Qwen3.5 4B, an opt-in download): the smaller
  one that answers screen questions could not do it. The request, the names and the texts it reads are never logged or
  saved, and are gone when the card closes; the log may hold counts, kinds and times. What the model read of its fixed
  instructions is kept beside it (`read-….bin`, about 205 MB, none of Akshat's words), so that it need not read them again.

## Proposed data contracts

- Session: id, mode, created time, language policy, capture sources, state, consent acknowledgement,
  model revision and measured gaps. Store no inferred consent or automatic attendance facts.
- Segment: stable id/session/source, start/end on one session timebase, raw text, optional revised
  text, finality, speaker cluster, uncertainty and human lock. Keep edits/version provenance.
- Note: id/title/authored body, optional session link, tags, created/updated times and revision.
- Derived note: input revision/hash, template/model version, summary, decisions, actions with
  nullable owner/due date, and supporting segment IDs. Never overwrite authored body by default.
- Correction candidate: bounded inserted-span edit, proposed wrong/right mapping, scope, confidence,
  evidence count, consent and approval state. No general keystroke history or screenshots.

Speaker clustering runs after reliable capture/transcription. "Local" versus "system" is only a
source label; system audio can contain multiple speakers. Manual labels take precedence. Cross-
session identity and embeddings require an explicit separate privacy decision and deletion tests.

## Inference and deployment

### Proposed spoken self-correction slice — not implemented

Retain the speed-accepted English ASR model. Streaming partials may revise, so repair candidates
are provisional and tied to the current session/revision; cancellation or a newer revision invalidates
them. On release, finalized ASR → bounded spoken-repair matcher → validated delivery text → one paste.
The insertion point in Handy is output handling after recognition and before history/delivery;
no ASR-model replacement is needed for this proposed narrow full-restatement case.

Keep original ASR, repaired text and changed span/rule provenance distinct. Plain Raw mode skips
repair. The initial matcher requires both an explicit cue and a matching nearby clause/replacement;
"sorry" alone is not a command. Preserve uncorrected clauses, identifiers and negation. Ambiguous,
quoted or incomplete repairs remain raw/a draft rather than guessed deletions. Measure output
overhead and full release latency before enabling; no LLM or new service is configured by this plan.
General free-form/elliptical repair may need a small local text model, but must pass accuracy and
memory/latency gates on this machine before adoption. Fixture goals are in the lab's `../voice-workspace/test-cases.md` C01–C08.

Across-recording correction is a later explicit edit operation over a saved insertion receipt,
with target/text/selection revalidation, preview fallback and exact undo. A receipt alone cannot
prove external text is unchanged. Unsupported editors fail closed to a copyable draft; blind
backspaces and global keystroke observation are excluded. No continuous external-editor rewriting
is currently implemented.

### Current ASR path and model policy

Accepted language scope: English only. Current ASR-only path: English local ASR (batch or streaming
finalization) → existing deterministic filters → delivery/history. Translation, Roman Hinglish and
optional LLM cleanup are off. No change to the user's microphone, shortcut or saved audio is implied.
Handy normally feeds streaming-capable native models while recording. The new opt-in
`prefer_batch_transcription` setting instead recognizes the full recording on release and chooses
offline VAD; it defaults false for existing users. The isolated quality profile enables it because
same-clip E03 batch recognition retained technical terms and sentence ending with low recognition
delay. Batch has no live partial preview and long clips can cost more after release.
Preload reconciles capabilities plus this preference and warms the selected path with discarded
synthetic silence. Restart after mode changes to prime the chosen path.
Model Unload → Never retains the context between tests. Cold preparation is not release latency.

The profile seeds three manual dictionary terms. Parakeet applies fuzzy post-ASR matching, not
acoustic prompting. The prefix-preservation fix avoids consuming an ordinary preceding word when
a better suffix match for the same term exists. It neither deletes unspoken articles nor creates
list commas. Native Parakeet punctuation toggles are ignored; normalization preserves punctuation.
The live quality retest's technical words/punctuation passed by user report; this does not make
the dictionary a punctuation engine or prove all utterances. Broader contextual grammar/flexible
repair need independent tests. OpenWhispr's pinned prompt/failure fallback is a reference, not a
validated drop-in. A small local text-model/Windows runtime test is approved from official
GitHub/Hugging Face. No inference server or cleanup is configured in Handy; keep the experiment
separate and default cleanup off unless speed/meaning/fallback gates independently pass.
The generic Qwen3-0.6B Q8 configuration failed explicit time repairs and clause preservation.
Spokenly Cleanup 1 (Apache-2.0; it replaced Superwhisper's S1-mini after a tie on messy clips and
far fewer clean-text rewrites) behind a messy-text gate and a format guard passed the lab's messy
and clean checks and is the chosen design (ROADMAP accuracy item 1: gate and guard in
`audio_toolkit/`, a dedicated provider path in `actions.rs`, an app-managed loopback llama.cpp
server, opt-in download, off by default). The gate, guard, provider path and app-managed server
and the opt-in, checksum-pinned download into `Data/local-cleanup/` are built as the
experimental Local Cleanup setting; nothing is in the release zip. Benchmark helpers
(`scripts/benchmark-cleanup.ps1`, `cleanup_bench.py`, `cleanup_gate.py`) live in the lab and are
not production services.

The converter remains recoverable code, not an active product requirement: its script fixtures
passed, but the user's live Hindi result failed meaning/translation expectations. Reintroducing
Hindi requires a new decision and acoustic tests. Existing history/audio is not deleted. Future
cleanup/notes/export need independent meaning-preservation and privacy gates; none is built here.

The CPU Whisper Small baseline reproduced excessive delay; measured NVIDIA Vulkan acceleration
is faster. See the lab's `../voice-workspace/performance.md` for device/model evidence and its `setup.md`
for the active profile.
Cleanup remains off. This laptop has about 8 GB RAM and
2 GB discrete VRAM, so do not load a large LLM alongside ASR by default. Benchmark warm/cold times,
memory, battery and meeting backlog before selecting a text model. Self-hosted means controllable
inference/storage, not a promise that every task runs quickly on this laptop.

Later text inference can use a loopback/LAN local server with documented capability probes.
ASR needs its own transcription/stream protocol; an OpenAI-compatible chat endpoint is not enough.
Loopback-only by default, authenticated LAN opt-in with TLS/access controls. Cloud mode needs an
explicit destination and consent; never fail over automatically. Cancel/pause long note jobs for
interactive dictation. Sidecars have owned-PID lifecycle, timeouts and restart limits.

Keep offline inference distinct from optional downloads, updates, telemetry, calendar/auth and
assistant networking. Define and measure an egress allowlist before claiming fully offline.
No automatic Docker/backend/calendar setup is needed for the first test.

## Security, storage and recovery gates

Audio, transcripts, notes, keys, speaker data and logs stay out of Git. Source/docs recovery uses
Akshat's public GitHub repository; the workspace's OneDrive archive excludes personal-project. Private-data
backup has no configured destination and needs explicit approval. Export must warn about scope.

No current claim of encrypted databases. A product release needs storage location/ACL review,
key storage, model integrity, signed installer/update provenance, IPC/path validation, dependency
audit and content-redacted logs. Deletion must cover audio, text, derived content, FTS/vector entries,
WAL and retained profiles with honest backup/SSD limitations. Recordings/transcripts/prompts are
untrusted data; they cannot grant permissions, execute commands, or expand agent tool scope.

## Implementation gates

G0: pinned sources + safe ASR-only isolated test setup. G1: physical English-only
accuracy/latency/paste acceptance, superseding the old Hindi/Hinglish gate (current state in
CLAUDE.md and todo.md). G2: consented Windows two-source capture spike, headset/echo/device/crash tests.
G3: license-approved minimal notes + transcript integration in this app. G4: validated correction/
editing and grounded local intelligence. G5: packaging, privacy/security/recovery and sustained
meeting soak tests before production claims. iOS is a later independent G6 device prototype.
