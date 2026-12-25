# Plan: spoken commands (command mode)

**Status:** Accepted plan, started: phase 1 (mockups) is under way at Akshat's request, before the
formal end of G1 dictation acceptance ([todo.md](../todo.md)). Built meanwhile, because every design
needs them: the `Purpose` change, `parse.rs`, `names.rs`, and the working parts of `volume.rs`,
`media.rs` and `timers.rs`. Nothing in the app starts a command yet, and no volume or media call has
been tried on a real player.

A separate shortcut that does something instead of typing: hold it, say "open Excel" or "set a
timer for ten minutes", let go. Windows only at first. As each phase lands, move what is built into
[features.md](../features.md) and the design into [architecture.md](../architecture.md); retire this
file when the last phase is done or dropped.

## Ground rules

- **Never guess.** Fixed rules decide, with no language model. Words that match no command do
  nothing, and the notice shows what was heard. A wrong action is worse than a refusal.
- **Commands and dictation stay apart.** Only this shortcut runs commands, so a dictated "open
  Excel" is always typed. A command never pastes, and never reaches History, Insights or learning.
- **Nothing hard to undo.** No deleting, sending, buying, shutting down or closing apps, no typing
  or clicking in other apps, and no running of scripts or programs found by a file search.
- **On this computer only.** No new host in `egress_check.rs`. App names, file names and spoken
  words are never logged; logs carry the command's kind, its result and its timing.
- **No new package.** The `windows` crate already covers the Windows calls (some features need
  switching on), `rodio` plays the alarm, and `walkdir` is already in `Cargo.lock`.
- **Clean-room.** The idea was prompted by Nixi (heynixi.app), whose licence forbids reverse
  engineering. Work from this plan: never unpack or decompile Nixi, or copy its text, art or sounds.

## What can be said

Polite lead-ins ("please", "can you"), fillers, capitals and closing punctuation are ignored.
One command per recording.

| Group  | Examples                                                                                             | Result                                                        |
| ------ | ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------------- |
| Volume | "volume 30", "set the volume to 30 percent", "volume up", "turn it down", "mute", "unmute"           | Changes the default speakers; up and down move 10 points      |
| Media  | "pause", "play", "next song", "previous track"                                                       | Controls the player Windows treats as current                 |
| Apps   | "open Excel", "launch Spotify", "switch to Chrome"                                                   | Starts the app, or brings its open window forward             |
| Timers | "set a timer for 10 minutes", "timer for an hour and a half", "how long is left", "cancel the timer" | Counts down, then rings until dismissed (limit: one minute)   |
| Files  | "find my resume", "open the budget spreadsheet"                                                      | Opens the one clear match, or lists up to five to choose from |

**Not in this plan:** playing a named song, websites, reminders at a clock time, closing apps, a
wake word, a notch, screen questions and any AI agent. Each needs its own decision. Suggested next,
once the five groups work: websites by name, then reminders at a clock time.

## Design

**Flow.** shortcut → existing recorder → existing speech model → `parse` → `resolve` → `run` →
notice. `parse` is a pure function from text to a `Command` value, so every phrase is a unit test.
`run` sits behind a trait, so tests use a stand-in that records what would have happened.

**New module `src-tauri/src/voice_command/`:** `parse.rs` (phrases, spoken numbers, durations),
`names.rs` (matching a spoken name to an app or file), and `volume.rs`, `media.rs`, `apps.rs`,
`timers.rs`, `files.rs` for the actions.

**Honest and quick to stop** (lessons from Nixi's public release notes). The notice says "opened"
only once the window is there. Escape stops a running command at once. A slow command shows that it
is still working and has a time limit. A quick tap of the key shows nothing, not "no speech".

**Where it joins the current code**

| Place                             | Change                                                                                                                                                                                                                                                                                                                                                                                         |
| --------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `actions.rs`, `TranscribeAction`  | First, as its own commit with no behaviour change, turn `to_note`, `voice_edit` and `word_for_word` into one `Purpose` enum (`post_process` stays a separate flag); then add `Command`. Every `!to_note && !voice_edit` test (text-box names, cursor text, start window, program in front, "Send it") must leave commands out too, so give `Purpose` one method for "goes to the app in front" |
| `actions.rs`, after transcription | Branch where the voice edit does: check for a cancel, run the command, emit the outcome. Do not write the recording's WAV at all, and leave commands out of the `Err` arm, which saves a failed dictation to History for a retry                                                                                                                                                               |
| `transcription_coordinator.rs`    | Add the binding to `is_transcribe_binding`, which gives it hold, toggle and lock-screen handling, and to `ACTION_MAP` in `actions.rs`                                                                                                                                                                                                                                                          |
| `shortcut/handy_keys.rs`          | Add it to `HELD_CANCEL_IDS`, so Escape works while the key is held                                                                                                                                                                                                                                                                                                                             |
| `settings.rs`                     | A `voice_command` binding, empty by default like the second dictation shortcut: choosing a key is what turns the feature on                                                                                                                                                                                                                                                                    |
| `transcribe_recording(…)`         | Pass `word_for_word = true` so cleanup does not reshape the words, and likely app names as `names`, which already count as Custom Words for one run. Only a batch run hears with them: a phrase recognized early, during a pause, gets them as a text fix afterwards                                                                                                                           |
| `lower_audio.rs`                  | Share its `Speakers` type with `volume.rs`                                                                                                                                                                                                                                                                                                                                                     |
| `overlay.rs`                      | Results with text (what was done or heard) and the choice list, following the voice edit card                                                                                                                                                                                                                                                                                                  |
| `unfinished_audio.rs`             | Keep no crash copy of a command: recovery would put it into History. The copy starts in `managers/audio.rs`, which knows the binding but not the purpose, so pass that in                                                                                                                                                                                                                      |

**Settings page.** The shortcut row also goes into `src/lib/settingsSearch.ts`.

**Overlay.** Results use `show_side_notice`'s rule (never over a dictation or a waiting card). With
the overlay turned off, notices and cards do not show at all, so a result then needs a Windows
notification, and an unclear name is refused instead of opening the choice list. Running timers do
not live in the overlay: the bar between dictations shows at most the next one, and the app's own
window lists them. The Windows notification says only "Command done" or "Command not understood",
because Windows may keep it in its notification centre. The app sends none today; check first in
phase 2 whether a portable app can without a registered app identity.

**Volume.** The recording may have lowered or muted other sound. `stop` restores it before
transcription, so a command always acts on the real volume; a test must hold that order.

**Media.** Windows' media session manager
([docs](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager),
Windows 10 1809 or later). No session gives "Nothing is playing"; a refused request gives "The
player did not respond". Titles are not read. A media key press is not used as a fallback, because
it can act on a different app.

**Apps.** The list comes from Windows' Applications folder (`FOLDERID_AppsFolder`), which holds both
desktop and Store apps. It is read in the background at start-up and again when a name is not found.
Entries such as "Uninstall …" and help pages are left out. Matching goes: exact name, then whole
words ("Chrome" → Google Chrome), then the sound match Custom Words uses. The best match must beat
the second clearly; otherwise the choice list opens. Switching reuses `target_window.rs`; Windows
can refuse to bring a window forward, and the notice then says so.

**Timers.** Several can run, from 1 second to 24 hours. Each is saved by its end time in the data
folder, so a restart keeps it. A timer does not wake a sleeping computer: after a wake it rings at
once and says how late it is. During a dictation the sound waits until the recording ends, and
during a meeting it plays once. A timer must ring and show its notice even when the overlay and
sound feedback are off.

**Files.** Names only, never contents, in folders the user picks (Desktop, Documents and Downloads
to start). A background walk with a file limit builds the list in memory; it skips hidden and system
folders, links and folders it may not read. Newer files win between equal names. Programs, scripts,
installers and shortcuts are shown in their folder, never opened. A file stored only in OneDrive
downloads when opened, which the notice cannot prevent.

Windows' own search index was considered: it answers quickly, but covers only what Windows indexes,
so a folder outside the user profile would be missed without a word.

**Checked on the ARM64 laptop** (read-only, from an ordinary unpackaged process): the Applications
folder listed 157 entries in 1.2 s, 11 of them uninstallers or help pages; the media session manager
answered in 65 ms without any special permission; walking the three starting folders took under
0.1 s, and Documents contains links that refuse access. Launching from the list, and sending
media commands, are not yet tried.

## Phases and gates

A dictation fault found in G1 acceptance ([todo.md](../todo.md)) still comes first. Each phase is usable alone
and can be the last. Tests run in CI.

1. **Mockups.** The settings row, the result notice, the choice list and a running timer, each in
   the current app's look. Three designs were sent to Akshat; one also has a Commands page and
   a "what can I say?" command. _Gate:_ Akshat picks.
2. **Shortcut, volume and media.** The `Purpose` change, the parser, and the two groups that need no
   name matching. _Gate:_ the shared checks below, and no change in dictation tests or delay.
3. **Apps.** Listing, matching, launching, switching and the choice list. _Gate:_ in the lab, no
   wrong app opened over the spoken-name clips.
4. **Timers.** _Gate:_ rings on time with the overlay off, after a restart, after sleep, and during a
   dictation and a meeting.
5. **Files.** _Gate:_ no program or script ever opens, and an unreadable folder does not stop the
   search.

**The parser on ordinary text** (phase 2): over 123,208 book and lab sentences, 9 read as a volume,
media or help command, all close to literal ones ("Volume five", a chapter heading; "Help!"). Another 140, such as "Where is
the child?", have the shape of a name request and rely on the name lookup to refuse them. Against the ARM64 laptop's 157 app names the lookup refused
every one, and 26 of 35 typed-out requests found an app, each the right one. Of the other nine,
eight named no installed app and one was a mishearing it missed ("clod" for Claude).

**Lab check (phases 2–5).** Synthetic clips, voiced like the lab's others: each command in several
wordings, app names that sound alike, and ordinary sentences that must do nothing ("I'll open with
the budget", "the volume was low"). Count right, refused and wrong separately. **Wrong must be
zero;** at least 90% right is the proposed bar, to be reset after the first run. Also compare
passing no app names, 25 and all of them to the recognizer, since a long list may pull ordinary
words toward app names.

**Shared acceptance checks**

- [ ] With no shortcut chosen, nothing new is registered and dictation behaves as before.
- [ ] A dictated "open Excel" is typed; the same words with the command key open Excel.
- [ ] Unknown words do nothing and show what was heard.
- [ ] Escape before the action runs stops it.
- [ ] No spoken words, app names or file names appear in the log, and no recording is left behind.
- [ ] From letting go of the key to the action is no slower than from letting go to a paste.
- [ ] Akshat's live test on both laptops: every example in the table, by voice.

## Risks

- **Misheard names** are the main one. Custom Words, the clear-winner rule and the choice list limit
  it; nicknames ("code" for Visual Studio Code) can be added if the lab shows a need.
- **Short clips** give the recognizer little to work with; single words such as "pause" and "mute"
  get extra clips in the lab.
- **A crowded overlay.** Timers, notices and dictation share one small window. A dictation, or a
  card waiting for an answer, always keeps it.

## Decisions

Akshat accepted this plan with these choices:

- **Start:** first set for after G1; Akshat then asked to start once Iteration 128 was saved.
- **Suggested shortcut:** Alt+Shift+C, which the app does not use yet. Nothing is set until the
  user picks a key.
- **Files:** a single clear match opens at once; the choice list appears only when it is unclear.
- **Folders searched:** Desktop, Documents and Downloads, with a button to add more.
