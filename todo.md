# Open work and transition gates

Open items only, highest priority first; finished items are in Git history. Project status:
[CLAUDE.md](CLAUDE.md). Measured results: the lab's
[performance.md](../voice-workspace/performance.md).

## G1 — English dictation acceptance (current)

Both laptops:

- [ ] Accept one build: v0.25.0 (v0.12.4's dictation and Notes plus the Meetings page with live
      transcripts and speakers, the Dictionary page, Snippets, per-app Styles, pastes that fit the text at the cursor, the Light cleanup
      preset, and Local Cleanup and voice edit in Experimental; features.md). It is installed on
      the ARM64 laptop; install it on the x64 one too (lab setup.md records what each runs) and
      accept on that build.
- [ ] Live-check _Fit the text at the cursor_ (features.md) in Edge, a chat
      app and Notepad: mid-sentence, after a full sentence, on a new line and in an empty box.
- [ ] Live-check _Suggest words I correct in other apps_ (features.md): switch it on
      (Dictionary page), dictate into Edge and a chat app, correct a misheard name, and look at
      the Dictionary page a couple of minutes later.
- [ ] Live-check _Spell names as in the box I'm typing in_ (reply to a
      message with an unusual name in the box and say it) and _Fix Highlighted Text_ (features.md).
- [ ] Live-check the bar between dictations (features.md): click it and speak, press Finish, cancel
      with Escape and press Undo, open its menu, drag it, change the microphone there, and watch a
      full-screen video. Then switch on _Check Before Pasting_, change a word and press Enter.
- [ ] Run the hands-on sitting in the lab's testing-guide.md; it covers the next four items and the
      plugged-in timing.
- [ ] Broaden technical/punctuation fixtures (T01–T07 written, not yet spoken) and measure live
      delay; one qualitative retest is not the complete critical-word/reliability suite or a
      numeric p95.
- [ ] Live-check the final-period rule (v0.11.1, features.md); Akshat's Notes test showed the
      period missing live on v0.11.0.
- [ ] Complete English E01–E12 with the chosen microphone.
- [ ] Run 20 inserts, silence, Escape, clipboard and focus-change checks; capture aggregate results.
- [ ] Pass English critical-word accuracy and quantitatively measure warm release-to-paste;
      keep subjective speed acceptance distinct from the proposed numeric/p95 gate and cold/first run.
- [ ] Test other missed vocabulary one variable at a time; nothing is learned without a click.
- [ ] Prove a safe spoken-repair implementation: the deterministic Spoken Corrections rule is
      built (on for new installs since v0.13.0, features.md) and keeps the uncorrected words;
      live-test C01–C08 with it
      on and off, with added latency.
- [ ] Prepare OpenWhispr offline comparison profile only after reviewing released onboarding/egress.
- [ ] Compare same model/settings; retain the desktop app unless Akshat explicitly accepts a change.
- [ ] Exercise fresh-machine source/runtime restoration before calling recovery fully verified.

Snapdragon X laptop (ARM64, CPU only):

- [ ] Plugged-in timing.
- [ ] Optional: repeat the sitting's two long holds with early phrases off.

First laptop (x64, NVIDIA):

- [ ] Only if dictating on this laptop again: on it, pull the `voice-workspace` lab, quit the old
      app, run `scripts/install-desktop.ps1` (it installs the latest x64 release, renames
      `runtime/handy` to `runtime/desktop` and keeps a rollback folder), then
      `scripts/start-test.ps1` and confirm the NVIDIA device is listed and bound.

## G2/G3 — Minimal useful integrated slice

Order and gates for notes and meetings: [plans/meeting-notes.md](plans/meeting-notes.md).

- [ ] Consented Windows two-source capture spike; compare OpenWhispr/Meetily and native adapters.
- [ ] Review exact component/dependency/model/asset licenses; no Natively code copied.
- [ ] Select capture module and define versioned audio/session/segment contracts.
- [ ] Manual meeting start/pause/stop, gap reporting, durable transcript and human speaker locks.
- [ ] Test echo/duplicates/overlap/devices/sleep/crash/disk-full before confidential meetings.
      Echo on laptop speakers passes for a synthetic call with echo handling (since v0.13.1;
      v0.13.0 repeated every "Others" line as "You"; lab performance.md); a real call is open.
- [ ] Live transcript MVP: live blocks labelled "You" and "Others", copy-per-block, history +
      search, renaming a label, all local (D5); acceptance list in the meeting-notes plan. Built
      (features.md, Meetings); needs Akshat's live test on a real call.
- [ ] Diarization (a plus): "Speaker N" within a meeting. Built with streaming Sortformer, which
      beat "Others" on synthetic calls (lab performance.md), downloaded in the app on a click (NVIDIA
      Open Model License, which allows commercial use); still open: the plan's checks on real
      calls on both laptops.

## G4/G5 — Intelligence and release quality

- [ ] Same-recording English backtracking before paste is built as Spoken Corrections
      (features.md); next is its live C01–C08 test, then chained/elliptical cases it leaves alone.
- [ ] Later explicit previous-insertion correction: verify target and unchanged text, preview/fallback
      and exact undo; never blind backspaces or global typing surveillance.
- [ ] Raw and Light cleanup presets are built (features.md); next is Akshat's live test of Light
      with Local Cleanup, then deciding whether Local Cleanup joins the default. The Structured
      preset, the meaning check, the cleanup time limits and History undo are built; next is a
      live check of each.
- [ ] Selected-text voice edit (Experimental; v0.13.0; features.md): preview card,
      Enter/Esc, a changed-window check and a number/name/negation check of the answer are built;
      next is Akshat's live test (v0.24.0, with the check, is installed on the ARM64 laptop).
- [ ] Bounded opt-in correction learning: a History edit offers its fixes as Word Replacements, added
      only by a click (v0.13.0; features.md); next is a live check. Names corrected in other apps
      are offered too, opt-in (v0.15.0).
- [ ] Everyday reliability (v0.15.0; features.md): live-check a chosen headset unplugged
      and plugged back in with a backup set, "Send it" in a chat, Paste Where I Started after
      switching windows, Add Highlighted Word, a mouse side button as the dictation key, and a paste
      into a window run as administrator.
- [ ] Nothing lost, less noise (v0.16.0; features.md): live-check a headset
      unplugged in the middle of a dictation, the app ended from Task Manager during one (it should
      be in History at the next start), music turned down and back, and the Word for Word shortcut.
- [ ] Fewer dead ends (v0.17.0; features.md): live-check a headset unplugged and plugged back in
      during a meeting, a dictation during one, a saved edit said by name, "write a short reply…"
      with nothing selected, and Win+L while a dictation is held.
- [ ] Notes in meetings, games left alone (v0.18.0; features.md): live-check notes typed during a
      meeting and in its export, a corrected block, a pinned note, the shortcut in a program named
      under _No shortcuts in these apps_, and that a Bluetooth headset does not show _Mic lost some
      sound_ after a good recording.
- [ ] Working with a finished meeting (v0.20.0; features.md): live-check a block moved to another
      speaker, find in a long transcript, the clock beside your notes, and Export all.
- [ ] Tidier meetings, calmer shortcuts (v0.20.0; features.md): live-check Hold or double-tap (a
      single tap, a double tap, a hold), a block split between two speakers, and a tagged meeting.
- [ ] Recordings as meetings, marks, and settings that move (v0.21.0; features.md): live-check a
      real recording opened as a meeting, Alt+Shift+M during a call, the quiet reminder, and the
      Settings File between the two laptops.
- [ ] Finding your way (v0.22.0; features.md): live-check Stop After Silence with real speech
      and pauses, and the text size on each laptop's screen.
- [ ] Correcting the last dictation (v0.23.0; features.md): in Word, Edge, a chat
      and Notepad, dictate a sentence, then say "Sorry, Wednesday" and later "Scratch that". With
      the commands (since v0.24.0): "Correct Maria to Priya", "Make that a list".
- [ ] Wispr Flow-style Snippets, per-app Styles and the no-sound warning (v0.13.0;
      features.md): live-check a whole and an inline snippet cue (one with
      `{date}`), each style in a chat, Slack-type and email app and in an app or site added under
      Your own apps and sites, that a muted microphone (and only a muted one) shows the no-sound
      warning, that Status shows a believable speaking speed and today's bar after a few
      dictations, that History's Export writes a readable Markdown file, and that _Delete shown_
      with a search removes only those entries and their recordings, and that a Dictionary file
      exported on one laptop brings its own apps and sites into Style on the other, and that
      History shows the right program name (Slack, a browser, Word) on new dictations and that
      setting a kind from that name changes the next dictation's style there.
- [ ] Back up `Data/notes.db` and `Data/settings_store.json`: add both to the workspace
      local-only vault list beside the history entry (a workspace `.claude` change, outside this
      repo; Akshat approved it, but the workspace hook blocks this repo's sessions from making it).
- [ ] Keep-for settings, secure delete, count-only logs, the egress test, the CSP and the
      security review are in v0.13.2 ([security.md](security.md)); a bench copy of its build
      loaded every page and played History audio with no CSP violation, and the keep-for settings,
      confirmation and start-up run worked on seeded notes and meetings.
      Next are the open findings in security.md (API keys in the OS keychain needs a new crate and Akshat's OK).
- [ ] Releases carry GitHub build provenance (v0.15.0's zips verify) and About has Check for updates; Authenticode
      signing needs a paid certificate and an automatic updater a new crate and a signing secret,
      each Akshat's decision. Sustained meeting soak tests and a recovery exercise are open.

## Spoken commands (in v0.33.0 to v0.37.0, not tried by voice)

Rules: [architecture.md](architecture.md#spoken-commands). Open:

- [ ] Akshat's test by voice on both laptops: every example on the Commands page, a file opened and a
      program only shown in its folder, and the card answered with a number key.
- [ ] A timer that ends during a dictation, during a meeting and while the laptop sleeps (with the
      overlay off and after a restart: passed in a test copy).
- [ ] A dictated "open Excel" is typed; the same words with the command keys open Excel.
- [ ] Unknown words do nothing and show what was heard; Escape before the action stops it.
- [ ] No spoken words, app names or file names in the log, and no recording left behind.
- [ ] From letting go of the keys to the action is no slower than from letting go to a paste.

Akshat approved eight additions, built in this order. Each new screen is a mockup for Akshat's pick
first; a new crate, network host, sign-in or online AI needs Akshat's OK:

- [ ] Websites by name, reminders and alarms at a clock time, and to-do lists (Iteration 130), and a named
      song (Iteration 131): in v0.34.0; open: a try by voice. Playing the exact song needs a sign-in, a
      separate question for Akshat.
- [ ] The notch (design B: on top, the bar stays at the bottom; Iteration 138): in v0.35.0. Open: Akshat's own
      players, two screens, and whether it is in the way over browser tabs.
- [ ] "Hey Bhoji" (Akshat's phrase): in v0.34.0, off by default. Open: Akshat's own voice (five
      readings asked for), a room with talk or a video in it (built after v0.37.0, for a voice much louder than the others; in the test copy, over the laptop's own speaker, still missed 2 of 2 before the last fix), and battery use over an hour. If it misses
      or wakes too often, bring Akshat the numbers; the phrase stays theirs to choose.
- [ ] Questions about the screen (design A: the answer beside the box; Iteration 137; rules in
      [architecture.md](architecture.md#questions-about-the-screen)): in v0.35.0, the smaller, faster
      model (Iteration 139) in v0.36.0. Open: a real voice, real windows, the
      x64 laptop, and a screen with another scale.
- [ ] The step-by-step helper (design A in its smaller version, Akshat's picks; Iteration 140; rules in
      [architecture.md](architecture.md#the-step-by-step-helper)): in v0.37.0; sliders, number boxes, putting back and "Say more" (Iteration 141) not released; quick, tried on this laptop with made-up windows only (a form, a web page and a settings window). Open:
      a real voice, real apps, Escape and the mouse as a stop, the x64
      laptop, and a screen with another scale.

## Deferred / requires another decision

Personal-only versus distributable/business use; which local meeting ASR/diarization models
(cloud speech excluded, D5); mobile packaging;
iPhone/keyboard/share extension device spike; macOS/Linux physical tests; calendar behavior;
Hindi/Hinglish (requires a new user decision, not silent reactivation);
LAN inference/auth/TLS; MCP/export integrations; encrypted-at-rest design; private-data backup
destination; cross-session voice identity; meeting summaries and questions (not wanted now; N2);
connectors/public sharing; archiving the lab and
renaming this repository (D6, once the G2 capture spike passes). No live coaching and no
automatic recording remain boundaries. Do not tick runtime/feature boxes from source research.
