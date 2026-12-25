# Voice Workspace (desktop app)

Akshat's one voice app (decision D1): Wispr Flow-style dictation now, then personal notes and
bot-free meeting notes, in this Tauri (Rust + React) codebase. This repository owns the product
requirements, architecture and open work as well as the code (D2); the sibling
`../voice-workspace/` repository is the test lab. It started from the MIT-licensed Handy app and
is maintained as its own project, with its own name, icons, CI and release process. There is no
upstream remote, no automatic updater (About's Check for updates only opens this project's
release page) and no runtime download from Handy's servers. The consolidation
decisions D1–D6 are recorded in `architecture.md`.

**Status:** English dictation in acceptance (G1, Windows-first; notes built alongside); next is
the hands-on sitting in the lab's `testing-guide.md`, then meeting notes ([todo.md](todo.md)).

## Files

- `README.md` — public entry point: what the app does, platforms, build/run, credits.
- `product-framework.md` — Wispr capability framework, Akshat's explicit needs, priorities and
  acceptance requirements for dictation, notes and meetings; read before feature work.
- `architecture.md` — ownership and decisions D1–D6, module seams, data contracts, licence and
  privacy constraints, implementation gates; read before integration or dependency work. Its
  research claims are not runtime verification; refresh external facts before relying on them.
- `security.md` — the security and privacy review: what is protected, the controls and how they
  are checked, and open findings; read before network, permission, storage or release changes.
- `todo.md` — open work and transition gates only; done items live in Git history.
- `ROADMAP.md` — the enhancement loop's working file: current batch, completed iterations,
  backlog and rejected ideas; todo.md keeps the acceptance gates.
- `market-research.md` — Wispr Flow (features, architecture, failures), competitors and local
  speech and punctuation models, with sources; refreshed in each iteration's audit.
- `plans/meeting-notes.md` — accepted plan for notes and local bot-free meeting notes
  (clean-room rule, design, phases, acceptance list); read before notes or meeting work.
- `plans/command-mode.md` — accepted plan; design pick open, only the parser is built: a separate shortcut for
  spoken commands (apps, volume, media, timers, files); read before any command work.
- `../voice-workspace/CLAUDE.md` — the lab: per-laptop setup, measurements, test procedures and
  fixtures, test scripts and pinned reference sources; read before testing or measuring.
- `development.md` — architecture map, commands, code conventions and the library pins still
  maintained by Handy's authors; read before code changes.
- `BUILD.md` — platform prerequisites and source builds; read before building or changing
  dependencies or packaging.
- `windows-local-setup.md` — CI workflows, Windows build recipes, verified runs and limits; read
  before rebuilding.
- `features.md` — what the app does now (English profile, full-recording mode, idle re-warm,
  early phrases, diagnostics, voice edit, notes, meetings) and its evidence; read before feature
  changes.
- `docs/troubleshooting.md` — platform notes and troubleshooting carried over from Handy's README;
  the in-app Linux and Secure Input help links point here.
- `src-tauri/` — Rust/Tauri backend, transcription pipeline, packaging config and icons.
- `scripts/make-icons.py` — draws every app and tray icon (needs Pillow); change it, not the PNGs.
- `src/` — React/TypeScript interface; `src/lib/model-catalog/` is the vendored model catalog
  library (see its README for provenance and license).
- `tests/` — Playwright tests against a stand-in backend: app smoke tests, the Notes and Meetings
  pages and the everyday screens (first start, Dictation with its status panel, microphone test,
  Insights, Dictionary and its file, Snippets, Style, History search, editing, learning, restoring,
  export, _Delete shown_, program names, Saved Edits and the Voice Edit Model row).
- `.github/workflows/` — code quality, Rust tests (on Linux), Playwright, the manual Windows
  ARM64 and x64 builds and macOS build, and `release.yml`, which builds the two Windows builds and
  publishes a GitHub Release.
- `package.json` and `bun.lock` — Bun-managed frontend dependencies.
- `.ignore` — keeps `bun.lock`, `src-tauri/Cargo.lock` and the 39k-line common-words list out of
  agent searches (ripgrep).
- `LICENSE` — MIT license with Handy's original copyright notice; keep it.

## Working agreement

- Publish only to Akshat's public
  `akshatksingh18/voice-workspace-desktop` repository; review every push as public content.
- Keep the MIT license, the original copyright notice and the Handy credit in README and the
  About page. Do not reintroduce Handy's name, logo or brand assets as this app's branding.
- No upstream remote and no automatic upstream sync. Pulling a later Handy change is a manual,
  reviewed port. Library pins (`transcribe-cpp`, `handy-recorder`, the `cjpais` git pins) change
  only on purpose; `development.md` lists them.
- The portable marker text stays `Handy Portable Mode` so existing portable `Data/` folders keep
  loading; do not change it without a migration. Other internal "handy" names are also kept on
  purpose because nothing user-visible depends on them and renaming risks existing data:
  the `handy_app_lib` crate name, `HANDY_*` environment variables, the `handy_keys` module,
  `handy-*.wav` recording names, the `handy.png` tray resource names and the x64 laptop's
  `%LOCALAPPDATA%\handy-build-deps` folder.
- The look follows Wispr Flow's layout and feel (features.md, _Look and layout_), at Akshat's
  request, with this project's own logo, icons, wording, colour values and system fonts: never copy
  Wispr Flow's code, artwork, fonts or text, and keep it unlike Handy's.
- Releases: bump the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` (and its
  lock entry) and `package.json` together, then run `release.yml`; it refuses an existing tag.
  Push nothing that changes `.github/workflows/` until it has published: GitHub then refuses to
  tag the older commit (a 403 in the Publish step), and the release needs a new version.
  Release zips are public and must never contain settings, models, history or recordings.
- English only is the active scope. Translation, Roman Hinglish and AI cleanup stay off in the
  test profile; keep the dormant converter for recovery, not as a Hindi readiness claim.
- Keep implemented, CI-verified and live-tested behavior distinct. A live microphone/paste test
  needs Akshat's speech; record aggregate results in the lab's `performance.md`/`setup.md`.
- Notes and meetings: no Natively code (clean-room), local speech only (D5), manual start, no
  live coaching; `plans/meeting-notes.md` owns the details.
- Recordings, transcripts, notes and speaker data never enter Git, logs or release zips.
- Whenever a new project-owned working file or top-level source area is added, add it under
  `## Files` in the same edit. Synchronize README, BUILD, development and setup documents when
  code, build, privacy or platform behavior changes.
