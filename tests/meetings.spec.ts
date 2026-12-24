/** The Meetings page in the whole app, with a stand-in for the Rust side. */
import { test, expect, type Page } from "@playwright/test";

// Runs in the page before the app. Made-up meetings only.
const installBackend = () => {
  const w = window as any;
  const at = new Date(2026, 0, 5, 9, 30).getTime();
  const block = (
    id: number,
    source: string,
    text: string,
    start: number,
    final = true,
  ) => ({
    id,
    source,
    speaker_key: source === "mic" ? "you" : "others",
    text,
    start_ms: start,
    end_ms: start + 2000,
    is_final: final,
  });
  const meetings: any[] = [
    {
      meeting: {
        id: 1,
        title: "Design review",
        started_at: at,
        ended_at: at + 754_000,
        sources: ["mic", "system"],
        model: "test",
        gaps: [
          {
            source: "system",
            start_ms: 30_000,
            end_ms: 33_000,
            reason: "Capture stopped",
          },
        ],
      },
      blocks: [
        block(1, "mic", "Shall we start with the header?", 1_000),
        block(2, "system", "Yes, the colours look off.", 62_000),
      ],
      names: { others: "Sam" },
      tags: ["Work"],
      folder: null,
      marks: [],
    },
    {
      meeting: {
        id: 2,
        title: "Weekly sync",
        started_at: at - 86_400_000,
        ended_at: at - 86_400_000 + 1_800_000,
        sources: ["mic"],
        model: "test",
        gaps: [],
      },
      blocks: [],
      names: {},
      tags: [],
      folder: null,
      marks: [],
    },
  ];
  const backend = {
    meetings,
    folders: [] as { id: number; name: string }[],
    notes: [] as any[],
    running: null as null | {
      meeting: any;
      paused: boolean;
      file_ms: number | null;
      done_ms: number;
    },
    copied: null as string | null,
    calls: [] as string[],
    speakerModel: {
      installed: false,
      downloading: false,
      download_bytes: 139_321_394,
    },
    speakerDownloads: 0,
    refuseFile: true,
    finishDownload: null as null | (() => void),
  };
  w.backend = backend;
  Object.defineProperty(navigator, "clipboard", {
    value: {
      writeText: async (text: string) => {
        backend.copied = text;
      },
    },
  });

  const callbacks = new Map<number, (event: any) => void>();
  const listeners = new Map<string, number[]>();
  let nextId = 1;
  const emit = (event: string, payload: unknown) => {
    for (const id of listeners.get(event) ?? []) {
      callbacks.get(id)?.({ event, id, payload });
    }
  };
  w.meetingUpdate = (update: unknown) =>
    emit("meeting-update", {
      meeting_id: backend.running!.meeting.id,
      update,
    });
  w.block = block;

  const find = (id: number) => {
    const found = meetings.find((m) => m.meeting.id === id);
    if (!found) throw "No such meeting";
    return found;
  };
  const kept = () => meetings.filter((m) => !m.deleted_at);
  const settings = {
    onboarding_completed: true,
    selected_model: "",
    app_language: "en",
    bindings: {
      transcribe: {
        id: "transcribe",
        name: "Transcribe",
        description: "",
        default_binding: "ctrl+space",
        current_binding: "ctrl+space",
      },
    },
  };

  const handlers: Record<string, (args: any) => unknown> = {
    get_history_entries: () => ({ entries: [], has_more: false }),
    // The speaker model: a download that reports 70 MB, then waits for the
    // test to finish it.
    speaker_model_status: () => ({ ...backend.speakerModel }),
    download_speaker_model: () => {
      backend.speakerDownloads += 1;
      backend.speakerModel.downloading = true;
      emit("speaker-model-download-progress", {
        downloaded: 70_000_000,
        total: 139_321_394,
      });
      return new Promise((resolve) => {
        backend.finishDownload = () => {
          backend.speakerModel.downloading = false;
          backend.speakerModel.installed = true;
          resolve(null);
        };
      });
    },
    remove_speaker_model: () => {
      backend.speakerModel.installed = false;
      return null;
    },
    change_meeting_speakers_setting: ({ enabled }) => {
      (settings as any).meeting_speakers_enabled = enabled;
      return null;
    },
    get_app_settings: () => settings,
    get_default_settings: () => settings,
    is_recording: () => false,
    current_meeting: () => backend.running,
    list_notes: () => ({ notes: [], has_more: false }),
    list_note_tags: () => [],
    start_meeting: ({ title, microphone, systemAudio }) => {
      const sources = [
        ...(microphone ? ["mic"] : []),
        ...(systemAudio ? ["system"] : []),
      ];
      const meeting = {
        id: meetings.length + 1,
        title: title || "Meeting 5 Jan 9:30",
        started_at: Date.now(),
        ended_at: null,
        sources,
        model: "test",
        gaps: [],
      };
      meetings.push({
        meeting,
        blocks: [],
        names: {},
        tags: [],
        folder: null,
        marks: [],
      });
      backend.running = { meeting, paused: false, file_ms: null, done_ms: 0 };
      return { ...meeting };
    },
    "plugin:dialog|open": () => "C:\\Recordings\\Interview.m4a",
    audio_file_seconds: () => 600,
    start_meeting_from_file: ({ path }) => {
      if (backend.refuseFile) throw "The file has no audio";
      const meeting = {
        id: meetings.length + 1,
        title: path
          .split("\\")
          .pop()!
          .replace(/\.\w+$/, ""),
        started_at: Date.now(),
        ended_at: null,
        sources: ["system"],
        model: "test",
        gaps: [],
      };
      meetings.push({
        meeting,
        blocks: [],
        names: {},
        tags: [],
        folder: null,
        marks: [],
      });
      backend.running = {
        meeting,
        paused: false,
        file_ms: 600_000,
        done_ms: 0,
      };
      return { ...backend.running };
    },
    mark_meeting_block: ({ meetingId, blockId, marked }) => {
      const found = find(meetingId);
      found.marks = found.marks.filter((id: number) => id !== blockId);
      if (marked) found.marks.push(blockId);
      return null;
    },
    pause_meeting: ({ paused }) => {
      backend.running!.paused = paused;
      return null;
    },
    stop_meeting: () => {
      const meeting = backend.running!.meeting;
      meeting.ended_at = meeting.started_at + 65_000;
      backend.running = null;
      return { ...meeting };
    },
    list_meetings: ({ search, tag, folder, before }) => ({
      has_more: false,
      meetings: kept()
        .filter((m) => before === null || m.meeting.started_at < before)
        .filter((m) => !tag || m.tags.includes(tag))
        .filter((m) => folder === null || (m.folder ?? 0) === folder)
        .filter(
          (m) =>
            !search ||
            m.meeting.title.toLowerCase().includes(search) ||
            m.blocks.some((b: any) => b.text.toLowerCase().includes(search)),
        )
        .sort((a, b) => b.meeting.started_at - a.meeting.started_at)
        .map((m) => ({
          id: m.meeting.id,
          title: m.meeting.title,
          started_at: m.meeting.started_at,
          ended_at: m.meeting.ended_at,
          block_count: m.blocks.length,
          tags: [...m.tags],
          folder: m.folder,
        })),
    }),
    list_meeting_tags: () => [...new Set(kept().flatMap((m) => m.tags))].sort(),
    tag_meeting: ({ id, tags }) => [...(find(id).tags = tags)],
    list_meeting_folders: () => ({
      folders: [...backend.folders]
        .sort((a, b) => a.name.localeCompare(b.name))
        .map((f) => {
          const inside = kept().filter((m) => m.folder === f.id);
          return {
            ...f,
            meetings: inside.length,
            ms: inside.reduce(
              (sum, { meeting: m }) => sum + (m.ended_at - m.started_at),
              0,
            ),
          };
        }),
      loose: kept().filter((m) => m.folder === null).length,
      trashed: meetings.length - kept().length,
    }),
    create_meeting_folder: ({ name }) => {
      const known = backend.folders.find(
        (f) => f.name.toLowerCase() === name.toLowerCase(),
      );
      if (known) return { ...known, meetings: 0 };
      const folder = { id: nextId++, name };
      backend.folders.push(folder);
      return { ...folder, meetings: 0, ms: 0 };
    },
    rename_meeting_folder: ({ id, name }) => {
      if (backend.folders.some((f) => f.id !== id && f.name === name))
        throw `There is already a folder called “${name}”`;
      return (backend.folders.find((f) => f.id === id)!.name = name);
    },
    delete_meeting_folder: ({ id }) => {
      backend.folders = backend.folders.filter((f) => f.id !== id);
      for (const m of meetings) if (m.folder === id) m.folder = null;
      return null;
    },
    list_meeting_titles: () => {
      const titles = new Map<string, any>();
      for (const m of kept().sort(
        (a, b) => b.meeting.started_at - a.meeting.started_at,
      )) {
        const key = m.meeting.title.toLowerCase();
        const known = titles.get(key) ?? {
          title: m.meeting.title,
          folder: null,
        };
        titles.set(key, { ...known, folder: known.folder ?? m.folder });
      }
      return [...titles.values()];
    },
    file_meetings: ({ ids, folder }) => {
      for (const id of ids) find(id).folder = folder;
      return null;
    },
    split_meeting_block: ({ meetingId, blockId, first, second }) => {
      const { blocks } = find(meetingId);
      const at = blocks.findIndex((b: any) => b.id === blockId);
      const cut = blocks[at].start_ms + 1000;
      const added = {
        ...blocks[at],
        id: Math.max(...blocks.map((b: any) => b.id)) + 1,
        text: second.trim(),
        start_ms: cut,
      };
      Object.assign(blocks[at], { text: first.trim(), end_ms: cut });
      blocks.splice(at + 1, 0, added);
      return { ...added };
    },
    join_meeting_block: ({ meetingId, blockId }) => {
      const { blocks } = find(meetingId);
      const at = blocks.findIndex((b: any) => b.id === blockId);
      const [gone] = blocks.splice(at, 1);
      const above = blocks[at - 1];
      above.text += ` ${gone.text}`;
      above.end_ms = gone.end_ms;
      return { ...above };
    },
    get_meeting: ({ id }) => structuredClone(find(id)),
    export_meeting: ({ id, subtitles }) => {
      backend.calls.push(`export ${id} ${subtitles ? "srt" : "md"}`);
      backend.calls.push(`notes: ${backend.notes.map((n) => n.body)}`);
      // The second save dialog is cancelled.
      return !subtitles;
    },
    rename_meeting: ({ id, title }) => {
      const found = find(id);
      found.meeting.title = title;
      return { ...found.meeting };
    },
    name_meeting_speaker: ({ meetingId, speakerKey, name }) => {
      const names = find(meetingId).names;
      if (name) names[speakerKey] = name;
      else delete names[speakerKey];
      return null;
    },
    correct_meeting_block: ({ meetingId, blockId, text }) => {
      const block = find(meetingId).blocks.find((b: any) => b.id === blockId);
      if (text === "refuse") throw "disk full";
      block.text = text;
      return text;
    },
    move_meeting_block: ({ meetingId, blockId, speakerKey }) => {
      const block = find(meetingId).blocks.find((b: any) => b.id === blockId);
      block.speaker_key = speakerKey;
      return null;
    },
    delete_meeting_block: ({ meetingId, blockId }) => {
      const found = find(meetingId);
      found.blocks = found.blocks.filter((b: any) => b.id !== blockId);
      return null;
    },
    list_speaker_names: () => ["Ana", "Sam"],
    export_all_meetings: ({ folder, ids }) =>
      kept().filter(
        (m) =>
          (folder === null || (m.folder ?? 0) === folder) &&
          (!ids || ids.includes(m.meeting.id)),
      ).length,
    get_meetings_text: ({ ids }) =>
      ids.map((id: number) => `# ${find(id).meeting.title}`).join("\n\n"),
    get_meeting_note: ({ meetingId }) => {
      const note = backend.notes.find((n) => n.meeting_id === meetingId);
      return note ? { ...note } : null;
    },
    create_meeting_note: ({ meetingId, title, body, tags }) => {
      const note = {
        id: 100 + backend.notes.length,
        meeting_id: meetingId,
        title,
        body,
        tags,
        created_at: at,
        updated_at: at,
        revision: 1,
        deleted_at: null,
      };
      backend.notes.push(note);
      return { ...note };
    },
    save_note: ({ id, title, body, tags }) => {
      const note = backend.notes.find((n) => n.id === id);
      Object.assign(note, { title, body, tags, revision: note.revision + 1 });
      return { outcome: "saved", note: { ...note } };
    },
    trash_meetings: ({ ids }) => {
      for (const id of ids) find(id).deleted_at = at;
      return null;
    },
    restore_meetings: ({ ids }) => {
      for (const id of ids) delete find(id).deleted_at;
      return null;
    },
    list_trashed_meetings: () =>
      meetings
        .filter((m) => m.deleted_at)
        .map((m) => ({
          id: m.meeting.id,
          title: m.meeting.title,
          started_at: m.meeting.started_at,
          ended_at: m.meeting.ended_at,
          deleted_at: m.deleted_at,
        })),
    delete_trashed_meetings: ({ ids }) => {
      for (const id of ids) meetings.splice(meetings.indexOf(find(id)), 1);
      return null;
    },
    "plugin:event|listen": ({ event, handler }) => {
      listeners.set(event, [...(listeners.get(event) ?? []), handler]);
      return handler;
    },
  };

  w.__TAURI_OS_PLUGIN_INTERNALS__ = {
    platform: "windows",
    os_type: "windows",
    family: "windows",
    version: "10.0",
    arch: "aarch64",
    eol: "\n",
    exe_extension: "exe",
  };
  w.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (event: string, id: number) =>
      listeners.set(
        event,
        (listeners.get(event) ?? []).filter((other) => other !== id),
      ),
  };
  w.__TAURI_INTERNALS__ = {
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { windowLabel: "main", label: "main" },
    },
    convertFileSrc: (path: string) => path,
    transformCallback: (callback: (event: any) => void) => {
      const id = nextId++;
      callbacks.set(id, callback);
      return id;
    },
    unregisterCallback: (id: number) => callbacks.delete(id),
    invoke: async (command: string, args: any) => {
      backend.calls.push(command);
      const handler = handlers[command];
      if (handler) return handler(args);
      return /^(get|list)_.*s$/.test(command) ? [] : null;
    },
  };
};

const openMeetings = async (page: Page) => {
  page.on("pageerror", (error) => console.log("page error:", error.message));
  await page.setViewportSize({ width: 820, height: 620 });
  await page.addInitScript(installBackend);
  await page.goto("/");
  await page.getByText("Meetings", { exact: true }).first().click();
  await expect(page.getByPlaceholder("Search meetings")).toBeVisible();
};

const shot = async (page: Page, name: string) => {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: "disabled" }),
    contentType: "image/png",
  });
};

const update = (page: Page, value: unknown) =>
  page.evaluate((u) => (window as any).meetingUpdate(u), value);
const upsert = (
  page: Page,
  version: number,
  args: [number, string, string, number, boolean?],
) =>
  page.evaluate(
    ([v, a]) =>
      (window as any).meetingUpdate({
        kind: "block",
        change: {
          kind: "upsert",
          version: v,
          block: (window as any).block(...(a as any[])),
        },
      }),
    [version, args] as const,
  );
const backend = (page: Page) => page.evaluate(() => (window as any).backend);

test.describe("Meetings page", () => {
  test.beforeEach(async ({ page }) => openMeetings(page));

  test("lists and searches past meetings", async ({ page }) => {
    await expect(
      page.getByRole("button", { name: /Design review/ }),
    ).toBeVisible();
    await expect(page.getByText("12:34 · 2 blocks")).toBeVisible();
    await shot(page, "home");
    await page.getByPlaceholder("Search meetings").fill("zebra");
    await expect(page.getByText("No meeting matches.")).toBeVisible();
    await page.getByPlaceholder("Search meetings").fill("weekly");
    await expect(
      page.getByRole("button", { name: /Weekly sync/ }),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: /Design review/ }),
    ).toHaveCount(0);
  });

  test("transcribes live, then opens the finished meeting", async ({
    page,
  }) => {
    await page.getByLabel("Meeting title").fill("Standup");
    await page.getByRole("button", { name: "Start meeting" }).click();
    await expect(page.getByText("Recording")).toBeVisible();
    await expect(
      page.getByRole("meter", { name: "You · Microphone" }),
    ).toBeVisible();
    await expect(
      page.getByRole("meter", { name: "Others · System audio" }),
    ).toBeVisible();
    await expect(page.getByText("Listening.", { exact: false })).toBeVisible();

    // Provisional text, then the final text; blocks keep time order.
    await upsert(page, 2, [2, "system", "Morning all", 4_000, false]);
    await upsert(page, 3, [1, "mic", "Hi, I can start.", 1_000]);
    await upsert(page, 4, [
      2,
      "system",
      "Morning all, ready when you are.",
      4_000,
    ]);
    await upsert(page, 1, [2, "system", "Morning", 4_000, false]);
    await expect(
      page.getByText("Morning all, ready when you are."),
    ).toBeVisible();
    await expect(page.getByText("Morning", { exact: true })).toHaveCount(0);
    await upsert(page, 5, [3, "system", "uh", 9_000]);
    await update(page, {
      kind: "block",
      change: { kind: "retract", id: 3, version: 6 },
    });
    await expect(page.getByText("uh", { exact: true })).toHaveCount(0);
    await update(page, {
      kind: "gap",
      gap: {
        source: "system",
        start_ms: 6_000,
        end_ms: 8_000,
        reason: "Capture stopped",
      },
    });
    await expect(
      page.getByText("Others: 2 s missing (Capture stopped)"),
    ).toBeVisible();
    // The same gap, longer: the device is not back yet.
    await update(page, {
      kind: "gap",
      gap: {
        source: "system",
        start_ms: 6_000,
        end_ms: 14_000,
        reason: "Capture stopped",
      },
    });
    await expect(page.getByText("s missing (Capture stopped)")).toHaveText([
      /Others: 8 s missing/,
    ]);
    await update(page, { kind: "level", source: "mic", level: 0.1 });
    await expect(
      page.getByRole("meter", { name: "You · Microphone" }),
    ).toHaveAttribute("aria-valuenow", "67");
    await shot(page, "live");

    // Name the other side; every block from that speaker follows.
    await page.getByRole("button", { name: "Others", exact: true }).click();
    await page.getByLabel("New name for Others").fill("Priya");
    await page.getByLabel("New name for Others").press("Enter");
    await expect(
      page.getByRole("button", { name: "Priya", exact: true }),
    ).toBeVisible();

    await page.getByRole("button", { name: "Copy all" }).click();
    expect((await backend(page)).copied).toBe(
      "You [0:01]: Hi, I can start.\n\nPriya [0:04]: Morning all, ready when you are.",
    );
    await page.getByText("Hi, I can start.").click();
    await page.getByRole("button", { name: "Copy block" }).click();
    expect((await backend(page)).copied).toBe("You [0:01]: Hi, I can start.");

    await page.getByRole("button", { name: "Pause" }).click();
    await expect(page.getByText("Paused")).toBeVisible();
    await page.getByRole("button", { name: "Resume" }).click();
    await expect(page.getByText("Recording")).toBeVisible();

    await page.getByRole("button", { name: "Stop" }).click();
    await expect(
      page.getByRole("button", { name: "All meetings" }),
    ).toBeVisible();
    await expect(page.getByLabel("Meeting title")).toHaveValue("Standup");
    await expect(page.getByText(/· 1:05$/)).toBeVisible();
  });

  test("downloads the speaker model only on a click, then switches it", async ({
    page,
  }) => {
    const others = page.getByRole("checkbox", { name: /^Others/ });
    const download = page.getByRole("button", { name: "Download (139 MB)" });
    await expect(download).toBeVisible();
    // The row belongs to "Others" and goes with it.
    await others.uncheck();
    await expect(download).toHaveCount(0);
    await others.check();
    await expect(download).toBeVisible();
    // Opening the page downloads nothing.
    expect((await backend(page)).speakerDownloads).toBe(0);

    await download.click();
    await expect(page.getByText("Downloading… 70 of 139 MB")).toBeVisible();
    await expect(page.getByRole("progressbar")).toHaveAttribute(
      "aria-valuenow",
      "50",
    );
    await shot(page, "speaker model downloading");
    await page.evaluate(() => (window as any).backend.finishDownload());

    const speakers = page.getByRole("checkbox", {
      name: "Tell speakers apart in “Others”",
    });
    await expect(speakers).toBeChecked();
    expect((await backend(page)).speakerDownloads).toBe(1);
    await shot(page, "speaker model installed");
    // The checkbox is visually hidden behind the drawn switch.
    await speakers.dispatchEvent("click");
    await expect(speakers).not.toBeChecked();
    await expect
      .poll(() =>
        page.evaluate(() =>
          (window as any).backend.calls.includes(
            "change_meeting_speakers_setting",
          ),
        ),
      )
      .toBe(true);

    await page.getByRole("button", { name: "Remove", exact: true }).click();
    await expect(download).toBeVisible();
  });

  test("returns to a meeting that is still running", async ({ page }) => {
    await page.getByRole("button", { name: "Start meeting" }).click();
    await expect(page.getByText("Recording")).toBeVisible();
    await page.getByText("Notes", { exact: true }).first().click();
    await page.getByText("Meetings", { exact: true }).first().click();
    await expect(page.getByText("Recording")).toBeVisible();
    await upsert(page, 1, [1, "mic", "Still here.", 500]);
    await expect(page.getByText("Still here.")).toBeVisible();
  });

  test("own notes start in the meeting and stay with it", async ({ page }) => {
    const notes = page.getByLabel("Your notes", { exact: true });
    const saved = () =>
      page.evaluate(() =>
        (window as any).backend.notes.map((n: any) => [n.title, n.body]),
      );
    await page.getByLabel("Meeting title").fill("Standup");
    await page.getByRole("button", { name: "Start meeting" }).click();
    await expect(notes).toHaveValue("");
    // Opening the box alone makes no note.
    expect(await saved()).toEqual([]);
    await notes.fill("Ask about the date");
    await shot(page, "live notes");
    // Stopped before the autosave: the finished meeting still has them.
    await page.getByRole("button", { name: "Stop" }).click();
    await expect(
      page.getByRole("button", { name: "All meetings" }),
    ).toBeVisible();
    await expect(notes).toHaveValue("Ask about the date");
    expect(await saved()).toEqual([["Standup", "Ask about the date"]]);

    // The note's title follows the meeting's.
    await page.getByLabel("Meeting title").fill("Monday standup");
    await page.getByLabel("Meeting title").press("Enter");
    await notes.fill("Ask about the date and the room");
    await expect
      .poll(saved)
      .toEqual([["Monday standup", "Ask about the date and the room"]]);
  });

  test("an export has the notes typed just before it", async ({ page }) => {
    await page.getByRole("button", { name: /Design review/ }).click();
    await page
      .getByLabel("Your notes", { exact: true })
      .fill("Blue, not green");
    await page.getByRole("button", { name: "Text (.md)" }).click();
    await expect(page.getByText("Meeting saved.")).toBeVisible();
    expect((await backend(page)).calls).toContain("notes: Blue, not green");
  });

  test("corrects the words of a past meeting", async ({ page }) => {
    await page.getByRole("button", { name: /Design review/ }).click();
    const pencils = page.getByRole("button", {
      name: "Correct this text",
      exact: true,
    });
    const field = page.getByLabel("Corrected text");
    await expect(pencils).toHaveCount(2);

    // Escape and an empty text change nothing.
    await pencils.last().click();
    await field.fill("Something else");
    await field.press("Escape");
    await expect(page.getByText("Yes, the colours look off.")).toBeVisible();
    await pencils.last().click();
    await field.fill(" ");
    await field.press("Enter");
    await expect(page.getByText("Yes, the colours look off.")).toBeVisible();

    // A failed save keeps what was typed.
    await pencils.last().click();
    await field.fill("refuse");
    await field.press("Enter");
    await expect(page.getByText(/disk full/)).toBeVisible();
    await expect(field).toHaveValue("refuse");
    await field.fill("Yes, the corners look off.");
    await shot(page, "correcting");
    await field.press("Enter");
    await expect(field).toHaveCount(0);
    await expect(page.getByText("Yes, the corners look off.")).toBeVisible();
    expect((await backend(page)).meetings[0].blocks[1].text).toBe(
      "Yes, the corners look off.",
    );
    // Copying uses the corrected words, and none of this selected a block.
    await page.getByRole("button", { name: "Copy all" }).click();
    expect((await backend(page)).copied).toContain("corners");
  });

  test("gives a block to another speaker, or deletes it", async ({ page }) => {
    await page.getByRole("button", { name: /Design review/ }).click();
    const pencils = page.getByRole("button", {
      name: "Correct this text",
      exact: true,
    });
    const blocks = async () =>
      (await backend(page)).meetings[0].blocks.map((b: any) => [
        b.speaker_key,
        b.text,
      ]);
    const spokenBy = page.getByLabel("Spoken by");
    await pencils.last().click();
    await expect(spokenBy.locator("option")).toHaveText([
      "You",
      "Sam",
      "New: Speaker 1",
    ]);
    await spokenBy.selectOption("speaker-1");
    await shot(page, "moving a block");
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(spokenBy).toHaveCount(0);
    expect(await blocks()).toEqual([
      ["you", "Shall we start with the header?"],
      ["speaker-1", "Yes, the colours look off."],
    ]);

    // The new speaker can be named, with earlier meetings' names offered.
    await page.getByRole("button", { name: "Speaker 1", exact: true }).click();
    const name = page.getByLabel("New name for Speaker 1");
    await expect(page.locator("datalist option")).toHaveCount(2);
    await name.fill("Ana");
    await name.press("Enter");
    await expect(
      page.getByRole("button", { name: "Ana", exact: true }),
    ).toBeVisible();

    // Deleting asks first.
    const trash = page.getByRole("button", {
      name: "Delete block",
      exact: true,
    });
    await pencils.first().click();
    await trash.click();
    await page.getByRole("button", { name: "Keep it", exact: true }).click();
    expect(await blocks()).toHaveLength(2);
    await trash.click();
    await shot(page, "deleting a block");
    await trash.click();
    await expect(page.getByText("Shall we start")).toHaveCount(0);
    expect(await blocks()).toEqual([
      ["speaker-1", "Yes, the colours look off."],
    ]);
  });

  test("splits a block at the cursor and joins it again", async ({ page }) => {
    await page.getByRole("button", { name: /Design review/ }).click();
    const button = (name: string) =>
      page.getByRole("button", { name, exact: true });
    const blocks = async () =>
      (await backend(page)).meetings[0].blocks.map((b: any) => [
        b.speaker_key,
        b.text,
      ]);
    const field = page.getByLabel("Corrected text");
    await button("Correct this text").last().click();

    // Nothing to cut off at either end.
    await field.press("End");
    await expect(button("Split at the cursor")).toBeDisabled();
    await field.press("Home");
    await expect(button("Split at the cursor")).toBeDisabled();
    for (let i = 0; i < 4; i++) await field.press("ArrowRight");
    await shot(page, "splitting a block");
    await button("Split at the cursor").click();

    // The second half opens, to say who spoke it.
    await expect(field).toHaveValue("the colours look off.");
    await page.getByLabel("Spoken by").selectOption("you");
    await button("Save").click();
    await expect(field).toHaveCount(0);
    expect(await blocks()).toEqual([
      ["you", "Shall we start with the header?"],
      ["others", "Yes,"],
      ["you", "the colours look off."],
    ]);

    await button("Correct this text").last().click();
    await button("Join with the block above").click();
    await expect(page.getByText("Yes, the colours look off.")).toBeVisible();
    await expect(field).toHaveCount(0);
    expect(await blocks()).toEqual([
      ["you", "Shall we start with the header?"],
      ["others", "Yes, the colours look off."],
    ]);
    // Nothing is above the first block.
    await button("Correct this text").first().click();
    await expect(button("Join with the block above")).toBeDisabled();
  });

  test("opens a recording as a meeting", async ({ page }) => {
    const open = page.getByRole("button", { name: "Open a recording" });
    await open.click();
    await expect(
      page.getByText(
        "The recording could not be opened: The file has no audio",
      ),
    ).toBeVisible();
    await page.evaluate(() => {
      (window as any).backend.refuseFile = false;
    });
    await open.click();

    await expect(page.getByLabel("Meeting title")).toHaveValue("Interview");
    await expect(
      page.getByText("Text appears as the recording is transcribed."),
    ).toBeVisible();
    await expect(page.getByRole("meter")).toHaveCount(0);
    await upsert(page, 1, [1, "system", "Tell me about yourself.", 2_000]);
    await update(page, { kind: "progress", done_ms: 150_000 });
    await expect(page.getByText("2:30 of 10:00")).toBeVisible();
    await expect(page.getByRole("progressbar")).toHaveAttribute(
      "aria-valuenow",
      "25",
    );
    // The shortcut marks what was said last.
    const star = page.getByRole("button", {
      name: "Mark as important",
      exact: true,
    });
    await expect(star).toHaveAttribute("aria-pressed", "false");
    await update(page, { kind: "marked", block_id: 1 });
    await expect(star).toHaveAttribute("aria-pressed", "true");
    await shot(page, "recording-as-meeting");

    // It ends by itself.
    await page.evaluate(() => {
      const w = window as any;
      const { meeting } = w.backend.running;
      meeting.ended_at = meeting.started_at + 600_000;
      w.meetingUpdate({ kind: "ended", meeting });
      w.backend.running = null;
    });
    await expect(
      page.getByRole("button", { name: "All meetings" }),
    ).toBeVisible();
    await expect(page.getByText(/· 10:00$/)).toBeVisible();
  });

  test("marks blocks, shows only those, and adds up who talked", async ({
    page,
  }) => {
    await page.getByRole("button", { name: /Design review/ }).click();
    await expect(
      page.getByText("Talk time: You 50% (0:02) · Sam 50% (0:02)"),
    ).toBeVisible();
    const first = page.getByText("Shall we start with the header?");
    const second = page.getByText("Yes, the colours look off.");
    const stars = page.getByRole("button", {
      name: "Mark as important",
      exact: true,
    });
    await expect(page.getByText("Marked only", { exact: false })).toHaveCount(
      0,
    );
    await stars.nth(1).click();
    expect((await backend(page)).meetings[0].marks).toEqual([2]);
    await page.getByRole("button", { name: "Marked only (1)" }).click();
    await expect(second).toBeVisible();
    await expect(first).toHaveCount(0);
    await expect(page.getByText("s missing", { exact: false })).toHaveCount(0);
    await shot(page, "marked-only");
    // Copy all copies what is shown.
    await page.getByRole("button", { name: "Copy all" }).click();
    expect((await backend(page)).copied).toBe(
      "Sam [1:02]: Yes, the colours look off.",
    );
    // With the last mark gone, everything is back.
    await stars.click();
    await expect(first).toBeVisible();
    await expect(second).toBeVisible();
  });

  test("tags meetings and filters by a tag", async ({ page }) => {
    const row = (name: RegExp) => page.getByRole("button", { name });
    const chip = (name: string) =>
      page.getByRole("button", { name, exact: true });
    await chip("Work").click();
    await expect(row(/Design review/)).toBeVisible();
    await expect(row(/Weekly sync/)).toHaveCount(0);
    await shot(page, "meetings with a tag");
    await chip("Work").click();

    await row(/Weekly sync/).click();
    const add = page.getByLabel("Add a tag");
    await add.fill("#team");
    await add.press("Enter");
    await expect(page.getByLabel("Remove tag team")).toBeVisible();
    await expect(add).toHaveValue("");
    expect((await backend(page)).meetings[1].tags).toEqual(["team"]);

    await page.getByRole("button", { name: "All meetings" }).click();
    await chip("team").click();
    await expect(row(/Weekly sync/)).toBeVisible();
    await expect(row(/Design review/)).toHaveCount(0);
    await row(/Weekly sync/).click();
    await page.getByLabel("Remove tag team").click();
    await expect(page.getByLabel("Remove tag team")).toHaveCount(0);
    expect((await backend(page)).meetings[1].tags).toEqual([]);
  });

  test("shows each day as a timeline", async ({ page }) => {
    await page.evaluate(() => {
      const { meetings } = (window as any).backend;
      const today = new Date();
      const add = (id: number, title: string, days: number, hour: number) => {
        const start = new Date(today);
        start.setDate(start.getDate() - days);
        start.setHours(hour, 15, 0, 0);
        const first = structuredClone(meetings[0]);
        Object.assign(first.meeting, {
          id,
          title,
          started_at: start.getTime(),
          ended_at: start.getTime() + 1_500_000,
        });
        meetings.push(first);
      };
      const { folders } = (window as any).backend;
      folders.push({ id: 901, name: "Clients" }, { id: 902, name: "Team" });
      add(11, "Planning", 0, 9);
      meetings[2].folder = 902;
      add(12, "Interview", 0, 11);
      add(13, "Budget check", 1, 16);
    });
    // The page reads its meetings and folders again when it opens.
    await page.getByText("Notes", { exact: true }).first().click();
    await page.getByText("Meetings", { exact: true }).first().click();
    const day = (name: string | RegExp) =>
      page.locator("section").filter({
        has: page.getByRole("heading", { name, level: 4 }),
      });
    const row = (name: RegExp) => page.getByRole("button", { name });
    await expect(day("Today").getByText("2 meetings · 50:00")).toBeVisible();
    // The latest first, each beside its start time.
    await expect(
      day("Today").getByRole("button", { name: /25:00/ }),
    ).toHaveText([/11:15.*Interview/, /09:15.*Planning/]);
    await expect(day("Yesterday").getByText(/^1 meeting/)).toHaveCount(0);
    await expect(
      day("Yesterday").getByRole("button", { name: /Budget check/ }),
    ).toBeVisible();
    await expect(day(/January 5/).locator(row(/Design review/))).toBeVisible();
    await expect(row(/^Team 1 meeting$/)).toBeVisible();
    await page.setViewportSize({ width: 1180, height: 800 });
    await shot(page, "meeting timeline");
  });

  test("keeps meetings in folders", async ({ page }) => {
    const row = (name: RegExp) => page.getByRole("button", { name });
    const folderOf = async (index: number) =>
      (await backend(page)).meetings[index].folder;

    // A folder made above the list, and a meeting moved into it from its row.
    await page.getByRole("button", { name: "New folder" }).click();
    await page.getByLabel("Folder name").fill("Clients");
    await page.getByLabel("Folder name").press("Enter");
    await expect(row(/^Clients 0 meetings/)).toBeVisible();
    await page
      .getByRole("button", { name: "Move to a folder" })
      .first()
      .click();
    const menu = page.getByRole("group", { name: "Move to a folder" });
    await shot(page, "folder menu");
    await menu.getByRole("button", { name: "Clients" }).click();
    await expect(menu).toHaveCount(0);
    await expect(row(/^Clients 1 meeting$/)).toBeVisible();
    await expect(row(/Design review.*Clients/)).toBeVisible();
    await shot(page, "meeting folders");

    // Only its meetings, also after reading one.
    await row(/^Clients 1 meeting$/).click();
    await expect(page.getByRole("heading", { name: "Clients" })).toBeVisible();
    await expect(row(/Weekly sync/)).toHaveCount(0);
    await shot(page, "an open folder");
    await row(/Design review/).click();
    await expect(
      page.getByRole("button", { name: "Move to a folder" }),
    ).toHaveText("Clients");
    await shot(page, "a meeting in a folder");
    await page.getByRole("button", { name: "All meetings" }).click();
    await expect(page.getByRole("heading", { name: "Clients" })).toBeVisible();
    await expect(row(/Weekly sync/)).toHaveCount(0);
    await page.getByRole("button", { name: "Export folder" }).click();
    await expect(page.getByText("Exported 1 meeting to the")).toBeVisible();

    // A meeting started here goes in.
    await expect(page.getByText("Goes into “Clients”")).toBeVisible();
    await page.getByRole("button", { name: "Start meeting" }).click();
    await page.getByRole("button", { name: "Stop" }).click();
    expect(await folderOf(2)).toBe(await folderOf(0));
    // Out of it again, from the meeting.
    await page.getByRole("button", { name: "Move to a folder" }).click();
    await menu.getByRole("button", { name: "Take out of “Clients”" }).click();
    await expect.poll(() => folderOf(2)).toBe(null);
    await page.getByRole("button", { name: "All meetings" }).click();

    // Moved into a new folder made in the menu, it leaves this one.
    await page.getByRole("button", { name: "Move to a folder" }).click();
    await menu.getByRole("button", { name: "New folder" }).click();
    await menu.getByLabel("Folder name").fill("Design");
    await menu.getByLabel("Folder name").press("Enter");
    await expect(page.getByText("Nothing here yet.")).toBeVisible();

    // Renamed, and deleted without its meetings.
    await page.getByRole("button", { name: "All folders" }).click();
    await row(/^Design 1 meeting$/).click();
    await page.getByRole("button", { name: "Rename folder" }).click();
    await page.getByLabel("Folder name").fill("Clients");
    await page.getByLabel("Folder name").press("Enter");
    await expect(page.getByText("already a folder called")).toBeVisible();
    await page.getByRole("button", { name: "Rename folder" }).click();
    await page.getByLabel("Folder name").fill("Looks");
    await page.getByLabel("Folder name").press("Enter");
    await expect(page.getByRole("heading", { name: "Looks" })).toBeVisible();
    await page.getByRole("button", { name: "Delete folder" }).click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Delete folder" })
      .click();
    await expect(page.getByRole("heading", { name: "Looks" })).toHaveCount(0);
    await expect(row(/Design review/)).toBeVisible();
    expect(await folderOf(0)).toBe(null);
    expect((await backend(page)).folders.map((f: any) => f.name)).toEqual([
      "Clients",
    ]);
  });

  test("puts a meeting that comes round again in its folder", async ({
    page,
  }) => {
    await page.evaluate(() => {
      const { folders, meetings } = (window as any).backend;
      folders.push({ id: 901, name: "Team" });
      meetings[1].folder = 901;
    });
    await page.getByText("Notes", { exact: true }).first().click();
    await page.getByText("Meetings", { exact: true }).first().click();
    const title = page.getByLabel("Meeting title");
    await expect(page.locator("datalist option")).toHaveCount(2);
    await title.fill("weekly  Sync ");
    await expect(page.getByText("Goes into “Team”")).toBeVisible();
    await shot(page, "a known title");
    // Refused, it goes nowhere.
    await page
      .getByRole("button", { name: "Don’t put it in a folder" })
      .click();
    await expect(page.getByText("Goes into")).toHaveCount(0);
    await page.getByRole("button", { name: "Start meeting" }).click();
    await page.getByRole("button", { name: "Stop" }).click();
    expect((await backend(page)).meetings[2].folder).toBe(null);
    await page.getByRole("button", { name: "All meetings" }).click();
    await title.fill("Weekly sync");
    await expect(page.getByText("Goes into “Team”")).toBeVisible();
    await page.getByRole("button", { name: "Start meeting" }).click();
    await page.getByRole("button", { name: "Stop" }).click();
    expect((await backend(page)).meetings[3].folder).toBe(901);
    // One moved a moment ago on this page counts too.
    await page.getByRole("button", { name: "All meetings" }).click();
    await title.fill("Design review");
    await expect(page.getByText("Goes into")).toHaveCount(0);
    const design = page
      .locator("section")
      .filter({ has: page.getByRole("button", { name: /Design review/ }) });
    await design.getByRole("button", { name: "Move to a folder" }).click();
    await design.getByRole("button", { name: "Team", exact: true }).click();
    await expect(page.getByText("Goes into “Team”")).toBeVisible();
  });

  test("moves and deletes several meetings at once", async ({ page }) => {
    await page.evaluate(() => {
      const { folders, meetings } = (window as any).backend;
      folders.push({ id: 901, name: "Clients" });
      const third = structuredClone(meetings[1]);
      Object.assign(third.meeting, { id: 3, title: "Interview" });
      third.folder = 901;
      meetings.push(third);
    });
    await page.getByText("Notes", { exact: true }).first().click();
    await page.getByText("Meetings", { exact: true }).first().click();
    const tile = (name: RegExp) => page.getByRole("button", { name });
    const box = (name: RegExp) => page.getByRole("checkbox", { name });
    const bar = page.getByRole("group", { name: "Selected meetings" });

    // Those in no folder are a list of their own.
    await expect(tile(/^Clients 1 meeting$/)).toBeVisible();
    await tile(/^Not in a folder 2 meetings$/).click();
    await expect(
      page.getByRole("heading", { name: "Not in a folder" }),
    ).toBeVisible();
    await expect(page.getByRole("button", { name: /Interview/ })).toHaveCount(
      0,
    );
    await page.getByRole("button", { name: "Export these" }).click();
    await expect(page.getByText("Exported 2 meetings to the")).toBeVisible();

    // Two picked and moved together.
    await page.getByRole("button", { name: "Select", exact: true }).click();
    await expect(bar.getByText("None selected")).toBeVisible();
    await expect(bar.getByRole("button", { name: "Delete" })).toBeDisabled();
    await box(/Design review/).click();
    await bar.getByRole("button", { name: "Select all" }).click();
    await expect(box(/Weekly sync/)).toBeChecked();
    await expect(bar.getByRole("button", { name: "Select all" })).toHaveCount(
      0,
    );
    await expect(bar.getByText("2 selected")).toBeVisible();
    await shot(page, "several meetings picked");
    await bar.getByRole("button", { name: "Move to a folder" }).click();
    await shot(page, "several meetings to a folder");
    await bar.getByRole("button", { name: "Clients" }).click();
    await expect(page.getByText("Every meeting is in a folder.")).toBeVisible();
    await expect(bar).toHaveCount(0);

    // One hidden by a search is not deleted with the rest.
    await page.getByRole("button", { name: "All folders" }).click();
    await tile(/^Clients 3 meetings$/).click();
    await expect(page.getByText(/^3 meetings · /)).toBeVisible();
    // The usual window, with a name that needs the whole line.
    await page.setViewportSize({ width: 1040, height: 720 });
    await page.getByRole("button", { name: "Rename folder" }).click();
    await page.getByLabel("Folder name").fill("Clients and partners abroad");
    await page.getByLabel("Folder name").press("Enter");
    const heading = page.getByRole("heading", { name: /^Clients and/ });
    await expect(heading).toBeVisible();
    expect(await heading.evaluate((h) => h.scrollWidth <= h.clientWidth)).toBe(
      true,
    );
    await shot(page, "a folder with its total");
    await page.getByRole("button", { name: "Select", exact: true }).click();
    await box(/Design review/).click();
    await box(/Interview/).click();
    await page.getByPlaceholder("Search meetings").fill("interview");
    await expect(bar.getByText("1 selected")).toBeVisible();
    await bar.getByRole("button", { name: "Delete" }).click();
    await expect(page.getByText("Meeting moved to the trash.")).toBeVisible();
    expect(
      (await backend(page)).meetings
        .filter((m: any) => m.deleted_at)
        .map((m: any) => m.meeting.title),
    ).toEqual(["Interview"]);
  });

  test("a deleted meeting waits in the trash", async ({ page }) => {
    const row = (name: RegExp) => page.getByRole("button", { name });
    const remove = async () => {
      await row(/Design review/).click();
      await page.getByRole("button", { name: "Delete meeting" }).click();
      await expect(row(/^Trash 1 meeting$/)).toBeVisible();
      await expect(row(/Design review/)).toHaveCount(0);
    };
    // Taken back at once.
    await remove();
    await shot(page, "a meeting moved to the trash");
    await page.getByRole("button", { name: "Undo" }).click();
    await expect(row(/Design review/)).toBeVisible();
    await expect(row(/^Trash/)).toHaveCount(0);

    // Or later, from the trash.
    await remove();
    await row(/^Trash 1 meeting$/).click();
    const trash = page.getByRole("list", { name: "Trash" });
    await expect(trash.getByText("Design review")).toBeVisible();
    await shot(page, "the meetings trash");
    await trash.getByRole("button", { name: "Restore" }).click();
    await expect(page.getByText("The trash is empty.")).toBeVisible();
    await page.getByRole("button", { name: "All meetings" }).click();
    await expect(row(/Design review/)).toBeVisible();

    // For good only after a yes.
    await remove();
    await row(/^Trash 1 meeting$/).click();
    await page.getByRole("button", { name: "Empty trash" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("Delete 1 meeting for good?");
    await dialog.getByRole("button", { name: "Cancel" }).last().click();
    expect((await backend(page)).meetings).toHaveLength(2);
    await trash.getByRole("button", { name: "Delete for good" }).click();
    await dialog.getByRole("button", { name: "Delete for good" }).click();
    await expect(page.getByText("The trash is empty.")).toBeVisible();
    expect((await backend(page)).meetings).toHaveLength(1);
  });

  test("moving meetings can be undone", async ({ page }) => {
    await page.evaluate(() => {
      const { folders, meetings } = (window as any).backend;
      folders.push({ id: 901, name: "Clients" }, { id: 902, name: "Team" });
      meetings[1].folder = 902;
    });
    await page.getByText("Notes", { exact: true }).first().click();
    await page.getByText("Meetings", { exact: true }).first().click();
    const folders = async () =>
      (await backend(page)).meetings.map((m: any) => m.folder);
    const bar = page.getByRole("group", { name: "Selected meetings" });
    await page.getByRole("button", { name: "Select", exact: true }).click();
    await bar.getByRole("button", { name: "Select all" }).click();
    await bar.getByRole("button", { name: "Move to a folder" }).click();
    await bar.getByRole("button", { name: "Clients" }).click();
    await expect(
      page.getByText("2 meetings moved into “Clients”."),
    ).toBeVisible();
    expect(await folders()).toEqual([901, 901]);
    // Each goes back to where it was.
    await page.getByRole("button", { name: "Undo" }).click();
    await expect.poll(folders).toEqual([null, 902]);
    await expect(
      page.getByRole("button", { name: /^Team 1 meeting$/ }),
    ).toBeVisible();

    // Also while the meeting is open.
    await page.getByRole("button", { name: /Design review/ }).click();
    const move = page.getByRole("button", { name: "Move to a folder" });
    await move.click();
    await page.getByRole("button", { name: "Team", exact: true }).click();
    await expect(move).toHaveText("Team");
    await page.getByRole("button", { name: "Undo" }).first().click();
    await expect(move).not.toHaveText("Team");
    expect(await folders()).toEqual([null, 902]);
  });

  test("copies and exports the meetings picked", async ({ page }) => {
    const bar = page.getByRole("group", { name: "Selected meetings" });
    await page.getByRole("button", { name: "Select", exact: true }).click();
    await page.getByRole("checkbox", { name: /Weekly sync/ }).click();
    await bar.getByRole("button", { name: "Export" }).click();
    await expect(page.getByText("Exported 1 meeting to the")).toBeVisible();
    await bar.getByRole("button", { name: "Select all" }).click();
    await bar.getByRole("button", { name: "Copy" }).click();
    await expect(page.getByText("2 meetings copied.")).toBeVisible();
    expect((await backend(page)).copied).toBe(
      "# Design review\n\n# Weekly sync",
    );
    // Still picked, for the next thing.
    await expect(bar.getByText("2 selected")).toBeVisible();
    await shot(page, "picked meetings copied");
  });

  test("the list can start at an earlier day", async ({ page }) => {
    const row = (name: RegExp) => page.getByRole("button", { name });
    // The button opens the field's own calendar.
    const day = page.locator('input[type="date"]');
    await day.evaluate((field: HTMLInputElement) => {
      const show = field.showPicker.bind(field);
      field.showPicker = () => {
        show();
        (window as any).backend.calls.push("calendar");
      };
    });
    await page.getByRole("button", { name: "Go to a day" }).click();
    expect((await backend(page)).calls).toContain("calendar");
    await page.keyboard.press("Escape");
    await day.fill("2026-01-04");
    await expect(row(/Design review/)).toHaveCount(0);
    await expect(row(/Weekly sync/)).toBeVisible();
    await shot(page, "meetings up to a day");
    await day.fill("2026-01-03");
    await expect(page.getByText("No meeting matches.")).toBeVisible();
    // The day itself counts.
    await day.fill("2026-01-05");
    await expect(row(/Design review/)).toBeVisible();
    await row(/^Up to /).click();
    await expect(row(/^Up to /)).toHaveCount(0);
    await expect(day).toHaveValue("");
  });

  test("the search over everything opens a meeting", async ({ page }) => {
    const field = page.getByRole("combobox", { name: "Search everything" });
    const options = page.getByRole("option");
    await page.getByRole("button", { name: /Weekly sync/ }).click();
    // Over another open meeting, at the words looked for.
    await page.keyboard.press("Control+k");
    await field.fill("colours");
    await expect(options).toHaveCount(1);
    await field.press("Enter");
    await expect(field).toHaveCount(0);
    await expect(page.getByLabel("Meeting title")).toHaveValue("Design review");
    await expect(page.locator("mark")).toHaveText(["colours"]);
    // Also at other words, or the same again, while it is open already.
    const look = async (words: string) => {
      await page.keyboard.press("Control+k");
      await field.fill(words);
      await expect(options).toHaveCount(1);
      await field.press("Enter");
      await expect(page.locator("mark")).toHaveText([words]);
    };
    await look("header");
    await page.getByLabel("Find in this transcript").fill("");
    await expect(page.locator("mark")).toHaveCount(0);
    await look("header");

    // The running one opens where it is recorded.
    await page.getByRole("button", { name: "All meetings" }).click();
    await page.getByRole("button", { name: "Start meeting" }).click();
    const stop = page.getByRole("button", { name: "Stop" });
    await expect(stop).toBeVisible();
    await page.keyboard.press("Control+k");
    await field.fill("weekly");
    await expect(options).toHaveCount(1);
    await options.click();
    await expect(page.getByLabel("Meeting title")).toHaveValue("Weekly sync");
    await page.keyboard.press("Control+k");
    await expect(options.first()).toContainText("Meeting 5 Jan");
    await options.first().click();
    await expect(stop).toBeVisible();
  });

  test("finds words in a transcript", async ({ page }) => {
    // What the list was searched for is looked for in the meeting too.
    await page.getByPlaceholder("Search meetings").fill("colours");
    await expect(page.getByRole("button", { name: /Weekly sync/ })).toHaveCount(
      0,
    );
    await page.getByRole("button", { name: /Design review/ }).click();
    const find = page.getByLabel("Find in this transcript");
    const marks = page.locator("mark");
    await expect(find).toHaveValue("colours");
    await expect(marks).toHaveText(["colours"]);
    await expect(page.getByText("1 of 1")).toBeVisible();

    await find.fill("THE");
    await expect(marks).toHaveText(["the", "the"]);
    await expect(page.getByText("1 of 2")).toBeVisible();
    await shot(page, "finding words");
    await find.press("Enter");
    await expect(page.getByText("2 of 2")).toBeVisible();
    await find.press("Enter");
    await expect(page.getByText("1 of 2")).toBeVisible();
    await page.getByRole("button", { name: "Previous match" }).click();
    await expect(page.getByText("2 of 2")).toBeVisible();

    // Signs are looked for as they are, not as a pattern.
    await find.fill("off.");
    await expect(marks).toHaveText(["off."]);
    await find.fill(".*");
    await expect(page.getByText("Not found")).toBeVisible();
    await find.press("Escape");
    await expect(find).toHaveValue("");
    await expect(marks).toHaveCount(0);
  });

  test("adds the meeting's time to the notes", async ({ page }) => {
    await page.getByRole("button", { name: "Start meeting" }).click();
    const notes = page.getByLabel("Your notes", { exact: true });
    const addTime = page.getByRole("button", {
      name: "Add the meeting’s time to your notes",
    });
    await addTime.click();
    await expect(notes).toBeFocused();
    await page.keyboard.type("Budget");
    await addTime.click();
    await expect(notes).toBeFocused();
    await page.keyboard.type("Dates");
    await expect(notes).toHaveValue(
      /^\[\d+:\d\d\] Budget\n\[\d+:\d\d\] Dates$/,
    );
    await shot(page, "time in notes");
    // A finished meeting has no running time.
    await page.getByRole("button", { name: "Stop" }).click();
    await expect(
      page.getByRole("button", { name: "All meetings" }),
    ).toBeVisible();
    await expect(notes).toHaveValue(/Dates$/);
    await expect(addTime).toHaveCount(0);
  });

  test("a meeting found by its title opens without a search", async ({
    page,
  }) => {
    await page.getByPlaceholder("Search meetings").fill("design");
    await expect(page.getByRole("button", { name: /Weekly sync/ })).toHaveCount(
      0,
    );
    await page.getByRole("button", { name: /Design review/ }).click();
    await expect(page.getByLabel("Find in this transcript")).toHaveValue("");
    await expect(page.getByText("Not found")).toHaveCount(0);
  });

  test("exports every meeting", async ({ page }) => {
    await page.getByRole("button", { name: "Export all" }).click();
    await expect(page.getByText("Exported 2 meetings to the")).toBeVisible();
  });

  test("renames and deletes a past meeting", async ({ page }) => {
    await page.getByRole("button", { name: /Design review/ }).click();
    await expect(page.getByText("Yes, the colours look off.")).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Sam", exact: true }),
    ).toBeVisible();
    await expect(
      page.getByText("Others: 3 s missing (Capture stopped)"),
    ).toBeVisible();
    await shot(page, "past");

    await page.getByRole("button", { name: "Text (.md)" }).click();
    await expect(page.getByText("Meeting saved.")).toHaveCount(1);
    await page.getByRole("button", { name: "Subtitles (.srt)" }).click();
    await expect
      .poll(() => page.evaluate(() => (window as any).backend.calls))
      .toEqual(expect.arrayContaining(["export 1 md", "export 1 srt"]));
    await expect(page.getByText("Meeting saved.")).toHaveCount(1);

    await page.getByLabel("Meeting title").fill("Header review");
    await page.getByLabel("Meeting title").press("Enter");
    await expect
      .poll(async () => (await backend(page)).meetings[0].meeting.title)
      .toBe("Header review");

    await page.getByRole("button", { name: "Delete meeting" }).click();
    await expect(page.getByText("Meeting moved to the trash.")).toBeVisible();
    await expect(
      page.getByRole("button", { name: /Header review/ }),
    ).toHaveCount(0);
    await expect(
      page.getByRole("button", { name: /Weekly sync/ }),
    ).toBeVisible();
  });
});
