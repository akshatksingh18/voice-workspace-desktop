# Plan: personal notes and bot-free meeting notes

**Status:** Accepted plan. Phase 1 (notes) is released and passed its gate
([features.md](../features.md)). Built for phases 2 and 3 (CI pending, not live-tested): the
block engine, the meeting tables, Windows capture of system audio and the microphone with level
meters, utterance cutting, live transcription into saved blocks and the meeting commands
(`src-tauri/src/meeting/`, `managers/meetings.rs`, `commands/meetings.rs`; development.md) and
the Meetings page ([features.md](../features.md#meetings)), and live speakers in system audio
once the diarizer model is downloaded from the start card (one click, then an on/off switch).
Not done: the diarization checks below on real calls. Akshat asked for phases 2 and 3 to be
built alongside G1 dictation acceptance (December 2026; ROADMAP's current batch); their live
gates still need him ([todo.md](../todo.md)). As each phase lands, move what is built into
[features.md](../features.md) and the design into [architecture.md](../architecture.md); retire
this file when phase 4 is done or dropped.

Requirements come from [product-framework.md](../product-framework.md) (N1, M1, M2, N3) and from
Akshat's own Granola-alternative spec (`spec.md`, `tasks.md` in the private, archived `akshatksingh18/granola-alt` repository), carried over here
and rewritten for this Tauri app with local-only speech (decision D5 in architecture.md).

## Ground rules

- **Clean-room:** no Natively code, and no reading Natively source while writing this module.
  Natively's licence makes any port a derivative that must keep its licence, which conflicts
  with this MIT app. Work from this plan and MIT/Apache references (Meetily and Anarlog are
  Tauri/Rust; record path, revision and notice for any reused file, per architecture.md).
- **Local only:** audio, transcription and diarization run on this computer. No Deepgram or other
  cloud speech service, no silent fallback, no network listener.
- **Manual meetings:** the user starts, pauses and stops every recording. No calendar trigger, no
  "meeting detected" popup, no recording on app launch or reboot.
- **Live transcripts only:** what Akshat wants from Granola and Wispr Flow's Notetaker is their
  bot-free capture and a transcript that appears while people speak. No summaries, AI-enhanced
  notes or questions over meetings are planned, and no live AI answers or call coaching, ever.
- **Separate paths:** meeting text never goes through the dictation auto-paste path; dictation
  keeps priority over queued meeting work.
- Recordings, transcripts, notes and speaker data stay in the app's private data folder, never in
  Git, release zips or logs.

## What it must do

**Notes (N1).** A notes inbox with typed or dictated notes, autosave, timestamps, titles and
tags, keyword search, Markdown export and raw-text recovery. Dictating into a note is an
explicit action. User-written text, transcript text and any AI-derived text stay distinguishable.

**Meetings (M1, M2).**

1. Live transcript that updates while people speak, not after the meeting.
2. Text grouped into **blocks**, one per continuous speaker turn, each visibly separate and
   labelled with a speaker name.
3. Clicking a block selects it (highlighted); clicking it again or elsewhere deselects it. One
   block at a time in v1.
4. One always-visible **Copy** button. With a block selected it copies exactly that block's
   current text, including words still arriving. With nothing selected it copies the whole
   transcript in order, every speaker, as `Name [time]:` followed by the text.
5. Speaker labels stay consistent through the meeting. The microphone is "You"; system audio is
   "Others" until diarization (phase 4, a plus rather than a requirement) splits it into
   "Speaker N". Naming a label relabels all of that speaker's blocks in the meeting, past and
   future.
6. Every meeting is saved with an editable title (default: start time) and appears in a
   searchable history; reopening one shows the same blocks with the same select-and-copy
   behaviour, read-only.
7. Explicit Start, Pause, Resume and Stop; visible recording state, duration and per-source level
   meters; gaps and failed chunks are shown, not hidden.

Cross-meeting recognition (enrol a voice once, recognize it in later meetings) is **deferred**:
voice embeddings are biometric-like data and need Akshat's separate privacy decision, plus
deletion tests, before any work.

## Design

**Capture.** Two sources kept separate, both through cpal on Windows: the microphone as the
meeting's own stream on the microphone chosen in Settings, matched by name, or the default input
when it is not connected (beside dictation's recorder, so dictation keeps its microphone), and
system audio through WASAPI loopback on the default output. Both emit bounded PCM chunks tagged
with session, source, sequence and one session timebase. Echo of system audio picked up
by the microphone must not duplicate text (headphones first; test with speakers too).

**Transcription and diarization.** The app's English engine transcribes both sources. Without
diarization, the two sources alone give "You" and "Others". Diarization is an added local step
that splits system audio into speakers. The first candidate is the streaming Sortformer diarizer
in transcribe-cpp 0.6 (`DiarizeStream`), already a dependency, so it needs no new crate;
sherpa-onnx (a new dependency) is the fallback. Either is chosen only after measuring real
multi-person calls on each laptop, and ships only if it beats plain "Others" on those calls.
On synthetic two- to four-voice calls on the Snapdragon laptop's CPU it did (the lab's
performance.md); the low-latency preset is slower than real time there, so meetings use the
HighLatency stream: text shows as "Others" at once, and each final utterance moves to the
speaker who talks most in it once the turns cover it, about ten seconds later (the block splits
around it, or joins that speaker's previous block). With the model missing or failing, system
audio stays "Others". Within one meeting a speaker number
means "same voice in this call", never identity. Expect weaker results above three or four
remote voices and in cross-talk: that is a limit of capturing without a bot, so "Unknown
speaker, click to name" is a first-class path, not an error.

**Block engine (Rust).** A new block starts when the speaker or source changes, after about 2 s
of silence from the same speaker, or at about 500 words. Provisional text updates the active
block in place and final text replaces it; there is no separate "finalize then show" step, so
the UI and Copy both read the live block. The backend sends versioned events (started, partial,
final, retracted, failed, stopped) keyed by stable block IDs; the React view applies them
idempotently, by ID rather than arrival order.

**Storage.** Notes have their own `notes.db` with `rusqlite_migration` steps, apart from
`history.db`, whose retention limits delete rows; meetings join it. Blocks are written as they
finalize, so a crash keeps the transcript. FTS5 is in the bundled SQLite (unit-tested).

| Table              | Fields                                                                                                                               |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------ |
| `meetings`         | id, title, started_at, ended_at, capture sources, model revision, recorded gaps                                                      |
| `meeting_blocks`   | meeting_id, block_id, source (mic/system), speaker_key, text, start/end on the session timebase, is_final                            |
| `meeting_speakers` | meeting_id, speaker_key, name: one row per named speaker, so a rename relabels every block                                           |
| `notes`            | id, title, body, tags, optional meeting_id, created/updated, revision, deleted (built, with `note_dictations` for what was dictated) |
| `folders`          | id, name (built); `meeting_folders` holds the one folder a meeting is in                                                             |
| `meeting_trash`    | id and time of each deleted meeting still in the trash (built)                                                                       |
| search             | FTS5 over meeting titles, block text and notes                                                                                       |

Stored voice embeddings are added only if cross-meeting recognition is approved. Human-edited
names survive any reprocessing; editing block text is not planned for the MVP.

**UI (React).** A scrolling block list matching the app's existing history view, speaker label
above each block, provisional text visibly lighter, the Copy button fixed at the top of the pane,
and the editable title above. History lists meetings newest first with search, beside notes.

## Phases and gates

Phases are built in order; phases 2 and 3 may be built before phase 2's live gate passes (Akshat,
December 2026), but neither counts as done until its gate does. Builds and tests run on GitHub
Actions, and live microphone tests need Akshat.

1. **Notes (N1).** Inbox, autosave, migrations + FTS5, explicit dictate-to-note, Markdown export.
   _Gate:_ CI green; Akshat's live test; no dictation regression.
2. **Capture spike (G2).** Consented two-source capture with manual controls and level meters;
   compare against Meetily's and OpenWhispr's Windows capture. _Gate:_ the G2 echo, duplicate,
   device change, sleep/resume, crash and disk-full tests in [todo.md](../todo.md).
3. **Live transcript MVP.** Block engine, live view labelled "You" and "Others", copy-per-block,
   history + search, renaming a label. _Gate:_ the acceptance list below, on both laptops.
4. **Diarization (a plus).** "Speaker N" labels within a meeting from a local model, measured on
   real calls first. _Gate:_ the diarization checks below.
5. **Later, each its own decision:** cross-meeting voice recognition, and D6 (archive the lab,
   rename this repository), which is decided once the capture spike passes.

**Live transcript MVP acceptance list**

- [ ] Start a meeting; speech into the microphone and audio from another speaker on system audio
      appear as separate blocks labelled "You" and "Others", word by word, while they speak.
- [ ] Select a block while it is still receiving words, press Copy: the clipboard holds exactly
      that block's current text.
- [ ] Deselect, press Copy: the clipboard holds the full transcript, every speaker, in order.
- [ ] Rename "Others" mid-meeting: all of its earlier and later blocks show the name.
- [ ] Stop, find the meeting in history by title or text search, reopen it: the transcript and
      labels are intact and select-and-copy still works.
- [ ] Kill the app mid-meeting: finalized blocks are still in history after restart.
- [ ] No network traffic carries audio or text during the whole test.

**Diarization checks**

- [ ] On a recorded call with two or three remote voices, each voice keeps one "Speaker N" label
      through the meeting, and naming one relabels all of that speaker's blocks.
- [ ] Cross-talk or an unsure split shows "Unknown speaker, click to name", never a confident
      wrong label; turning diarization off falls back to "Others".
- [ ] Live text keeps up with speech with diarization on (measured on both laptops).
