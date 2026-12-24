/** The Notes page in the whole app, with a stand-in for the Rust side. */
import { test, expect, type Page } from "@playwright/test";

// Runs in the page before the app. Made-up notes only; the rules (revisions,
// conflicts, trash) are the store's.
const installBackend = () => {
  type Note = {
    id: number;
    title: string;
    body: string;
    tags: string[];
    meeting_id: null;
    created_at: number;
    updated_at: number;
    revision: number;
    deleted_at: number | null;
    pinned: boolean;
  };
  const w = window as any;
  const at = new Date(2026, 0, 5, 9, 30).getTime();
  const make = (id: number, title: string, body: string, tags: string[]) => ({
    id,
    title,
    body,
    tags,
    meeting_id: null,
    created_at: at,
    updated_at: at + id * 60_000,
    revision: 1,
    deleted_at: null as number | null,
    pinned: false,
  });
  const notes: Note[] = [
    make(1, "Garden", "Water the beans.\nMove the pots.", ["home"]),
    make(2, "", "Ask about the projector cable.", []),
    make(3, "Trip list", "Charger, map, rain jacket.", ["travel", "home"]),
  ];
  const dictations: Record<number, any[]> = {};
  const backend = {
    notes,
    failSaves: false,
    cancelExport: false,
    calls: [] as string[],
  };
  w.backend = backend;

  const callbacks = new Map<number, (event: any) => void>();
  const listeners = new Map<string, number[]>();
  let nextId = 1;
  w.emitEvent = (event: string, payload: unknown) => {
    for (const id of listeners.get(event) ?? []) {
      callbacks.get(id)?.({ event, id, payload });
    }
  };
  w.dictate = (id: number, text: string) => {
    const note = notes.find((n) => n.id === id)!;
    const gap = note.body && !note.body.endsWith("\n") ? "\n" : "";
    note.body += gap + text;
    note.revision += 1;
    (dictations[id] ??= []).unshift({
      id: nextId++,
      note_id: id,
      raw_text: text,
      inserted_text: text,
      created_at: at,
    });
    w.emitEvent("note-dictated-event", { note: { ...note } });
  };

  const find = (id: number) => {
    const note = notes.find((n) => n.id === id);
    if (!note) throw "No such note";
    return note;
  };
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
    get_app_settings: () => settings,
    get_default_settings: () => settings,
    is_recording: () => false,
    get_note: ({ id }) => ({ ...find(id) }),
    list_notes: ({ filter }) => ({
      has_more: false,
      notes: notes
        .filter((n) => (n.deleted_at !== null) === filter.trash)
        .filter((n) => !filter.tag || n.tags.includes(filter.tag))
        .filter(
          (n) =>
            !filter.search ||
            (n.title + n.body).toLowerCase().includes(filter.search),
        )
        .sort(
          (a, b) =>
            Number(b.pinned) - Number(a.pinned) || b.updated_at - a.updated_at,
        )
        .map((n) => ({ ...n, preview: n.body.split("\n").join(" ") })),
    }),
    list_note_tags: () => [
      ...new Set(
        notes.filter((n) => n.deleted_at === null).flatMap((n) => n.tags),
      ),
    ],
    create_note: ({ title, body, tags }) => {
      if (backend.failSaves) throw "disk full";
      const note = make(notes.length + 1, title, body, tags);
      notes.push(note);
      return { ...note };
    },
    save_note: ({ id, baseRevision, title, body, tags }) => {
      if (backend.failSaves) throw "disk full";
      const note = find(id);
      if (note.revision !== baseRevision) {
        return { outcome: "conflict", current: { ...note } };
      }
      Object.assign(note, { title: title.trim(), body, tags });
      note.revision += 1;
      return { outcome: "saved", note: { ...note } };
    },
    get_note_dictations: ({ id }) => [...(dictations[id] ?? [])],
    trash_note: ({ id }) => {
      const { pinned } = find(id);
      Object.assign(find(id), { deleted_at: at, pinned: false });
      return pinned;
    },
    pin_note: ({ id, pinned }) => {
      find(id).pinned = pinned;
      return null;
    },
    restore_note: ({ id }) => {
      find(id).deleted_at = null;
      return null;
    },
    delete_note_forever: ({ id }) => {
      notes.splice(notes.indexOf(find(id)), 1);
      return null;
    },
    count_trashed_notes: () =>
      notes.filter((n) => n.deleted_at !== null).length,
    empty_notes_trash: ({ expected }) => {
      const kept = notes.filter((n) => n.deleted_at === null);
      if (notes.length - kept.length !== expected) return false;
      notes.splice(0, notes.length, ...kept);
      return true;
    },
    export_note: () => true,
    export_all_notes: () => {
      if (backend.cancelExport) return null;
      return notes.filter((n) => n.deleted_at === null).length;
    },
    start_note_dictation: ({ id }) => {
      setTimeout(
        () =>
          w.emitEvent("recording-state-event", {
            phase: "started",
            note_id: id,
          }),
        20,
      );
      return null;
    },
    stop_note_dictation: () => {
      w.emitEvent("recording-state-event", { phase: "stopped", note_id: null });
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

const openNotes = async (page: Page) => {
  page.on("pageerror", (error) => console.log("page error:", error.message));
  await page.setViewportSize({ width: 820, height: 620 });
  await page.addInitScript(installBackend);
  await page.goto("/");
  await page.getByText("Notes", { exact: true }).first().click();
  await expect(page.getByPlaceholder("Search notes")).toBeVisible();
};

const shot = async (page: Page, name: string) => {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: "disabled" }),
    contentType: "image/png",
  });
};

const row = (page: Page, text: string) =>
  page.getByRole("button").filter({ hasText: text });
const body = (page: Page) => page.getByPlaceholder("Type, or press Dictate");
const stored = (page: Page, id: number) =>
  page.evaluate(
    (wanted) => (window as any).backend.notes.find((n: any) => n.id === wanted),
    id,
  );

test.describe("Notes page", () => {
  test.beforeEach(async ({ page }) => openNotes(page));

  test("lists, searches and filters", async ({ page }) => {
    await expect(row(page, "Garden")).toBeVisible();
    await expect(row(page, "Ask about the projector cable")).toBeVisible();
    await shot(page, "list");
    await page.getByRole("button", { name: "travel", exact: true }).click();
    await expect(row(page, "Garden")).toHaveCount(0);
    await page.getByRole("button", { name: "travel", exact: true }).click();
    await page.getByPlaceholder("Search notes").fill("zebra");
    await expect(page.getByText("No note matches.")).toBeVisible();
    await shot(page, "no match");
  });

  test("a pinned note stays at the top", async ({ page }) => {
    const open = page.getByRole("button", { name: /Garden|Trip|projector/ });
    await expect(open).toHaveText([/Trip list/, /projector/, /Garden/]);
    await page.getByRole("button", { name: "Pin to the top" }).last().click();
    await expect(open).toHaveText([/Garden/, /Trip list/, /projector/]);
    await shot(page, "pinned");
    await page.getByRole("button", { name: "Unpin" }).click();
    await expect(open).toHaveText([/Trip list/, /projector/, /Garden/]);
    // Nothing to pin in the trash.
    await row(page, "Garden").click();
    await page.getByRole("button", { name: "Move to Trash" }).click();
    await page.getByRole("button", { name: "Trash", exact: true }).click();
    await expect(row(page, "Garden")).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Pin to the top" }),
    ).toHaveCount(0);
  });

  test("a new note saves itself and is in the list", async ({ page }) => {
    await page.getByRole("button", { name: "New note" }).click();
    await body(page).fill("Buy seeds");
    await page.getByPlaceholder("Title").fill("Seeds");
    await page.getByLabel("Add a tag").fill("shop");
    await page.getByLabel("Add a tag").press("Enter");
    await expect(page.getByText(/^Saved /)).toBeVisible();
    await shot(page, "editor");
    await page.getByRole("button", { name: "Back to notes" }).click();
    await expect(row(page, "Seeds")).toBeVisible();
    expect(await stored(page, 4)).toMatchObject({
      title: "Seeds",
      body: "Buy seeds",
      tags: ["shop"],
    });
  });

  test("unsaved text survives leaving the page", async ({ page }) => {
    await row(page, "Garden").click();
    await body(page).fill("Water the peas.");
    await page.getByText("Dictation", { exact: true }).first().click();
    const storedBody = async () => (await stored(page, 1)).body;
    await expect.poll(storedBody).toBe("Water the peas.");
  });

  test("dictating into a note", async ({ page }) => {
    await row(page, "Garden").click();
    await page.getByRole("button", { name: "Dictate", exact: true }).click();
    const stop = page.getByRole("button", { name: "Stop", exact: true });
    await expect(stop).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Move to Trash" }),
    ).toBeDisabled();
    await shot(page, "recording");
    await stop.click();
    await expect(page.getByText("Transcribing…")).toBeVisible();
    await page.evaluate(() => {
      (window as any).dictate(1, "Check the timer.");
      (window as any).emitEvent("transcription-complete-event", {
        outcome: "noted",
        audio_seconds: 2,
        wait_seconds: 1,
      });
    });
    await expect(body(page)).toHaveValue(/Move the pots\.\nCheck the timer\.$/);
    await page.getByRole("button", { name: "Dictations" }).click();
    await expect(page.getByText(/as transcribed/)).toBeVisible();
    await shot(page, "dictations");
  });

  test("a dictation over unsaved text keeps both", async ({ page }) => {
    await row(page, "Garden").click();
    await body(page).pressSequentially("Hello. ");
    await page.evaluate(() => (window as any).dictate(1, "Spoken."));
    await expect(page.getByText(/Nothing was overwritten/)).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Dictations" }),
    ).toContainText("1");
    await shot(page, "conflict");
    await page.getByRole("button", { name: "Keep both" }).click();
    await expect(page.getByText(/^Saved /)).toBeVisible();
    const note = await stored(page, 1);
    expect(note.body).toContain("Hello.");
    expect(note.body).toContain("Spoken.");
    expect(note.body).toContain("Water the beans.");
  });

  test("a failed save keeps the text, even across pages", async ({ page }) => {
    await row(page, "Garden").click();
    await page.evaluate(() => ((window as any).backend.failSaves = true));
    await body(page).fill("Not lost");
    await expect(page.getByText(/Could not save/)).toBeVisible();
    await shot(page, "save failed");
    await page.getByText("Dictation", { exact: true }).first().click();
    await page.getByText("Notes", { exact: true }).first().click();
    await expect(body(page)).toHaveValue("Not lost");
    await page.evaluate(() => ((window as any).backend.failSaves = false));
    await page.getByRole("button", { name: "Try again" }).click();
    await expect(page.getByText(/^Saved /)).toBeVisible();
    expect((await stored(page, 1)).body).toBe("Not lost");
  });

  test("trash, restore and delete forever", async ({ page }) => {
    await row(page, "Garden").click();
    await page.getByRole("button", { name: "Move to Trash" }).click();
    await expect(row(page, "Trip list")).toBeVisible();
    await expect(row(page, "Garden")).toHaveCount(0);
    await page.getByRole("button", { name: "Trash", exact: true }).click();
    await row(page, "Garden").click();
    await shot(page, "in trash");
    await page.getByRole("button", { name: "Restore" }).click();
    await expect(page.getByText("Trash is empty.")).toBeVisible();
    await page.getByRole("button", { name: "Trash", exact: true }).click();
    await row(page, "Garden").click();
    await page.getByRole("button", { name: "Move to Trash" }).click();
    await page.getByRole("button", { name: "Trash", exact: true }).click();
    await row(page, "Garden").click();
    await page.getByRole("button", { name: "Delete forever" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toBeVisible();
    await shot(page, "delete forever");
    await dialog.getByRole("button", { name: "Cancel" }).last().click();
    expect(await stored(page, 1)).toBeTruthy();
    await page.getByRole("button", { name: "Delete forever" }).click();
    await dialog.getByRole("button", { name: "Delete forever" }).click();
    await expect(page.getByText("Trash is empty.")).toBeVisible();
    expect(await stored(page, 1)).toBeUndefined();
  });

  test("a note moved to the trash comes back with Undo", async ({ page }) => {
    await page.evaluate(() => ((window as any).backend.notes[0].pinned = true));
    await row(page, "Garden").click();
    await page.getByRole("button", { name: "Move to Trash" }).click();
    await expect(row(page, "Garden")).toHaveCount(0);
    await page.getByRole("button", { name: "Undo" }).click();
    await expect(row(page, "Garden")).toBeVisible();
    // With its pin.
    await expect(page.getByRole("button", { name: "Unpin" })).toBeVisible();
  });

  test("the trash gives one note back and is emptied at once", async ({
    page,
  }) => {
    for (const name of ["Garden", "Trip list"]) {
      await row(page, name).click();
      await page.getByRole("button", { name: "Move to Trash" }).click();
      await expect(row(page, name)).toHaveCount(0);
    }
    await page.getByRole("button", { name: "Trash", exact: true }).click();
    await page.getByRole("button", { name: "Restore Garden" }).click();
    await expect(page.getByText("Garden")).toHaveCount(0);
    expect((await stored(page, 1)).deleted_at).toBeNull();
    await shot(page, "the notes trash");
    await page.getByRole("button", { name: "Empty trash" }).click();
    const dialog = page.getByRole("dialog", {
      name: "Delete 1 note forever?",
    });
    await shot(page, "emptying the notes trash");
    await dialog.getByRole("button", { name: "Delete forever" }).click();
    await expect(page.getByText("Trash is empty.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Empty trash" })).toHaveCount(
      0,
    );
    expect(await stored(page, 1)).toBeTruthy();
  });

  test("export all says how many notes it saved", async ({ page }) => {
    await page.evaluate(() => ((window as any).backend.cancelExport = true));
    await page.getByRole("button", { name: "Export all" }).click();
    await expect(page.getByText(/^Exported/)).toHaveCount(0);
    await page.evaluate(() => ((window as any).backend.cancelExport = false));
    await page.getByRole("button", { name: "Export all" }).click();
    await expect(
      page.getByText("Exported 3 notes to the “Voice Workspace notes” folder."),
    ).toBeVisible();
    await shot(page, "exported");
  });

  test("dark theme", async ({ page }) => {
    await page.evaluate(
      () => (document.documentElement.dataset.theme = "dark"),
    );
    await shot(page, "dark list");
    await row(page, "Trip list").click();
    await expect(body(page)).toBeVisible();
    await shot(page, "dark editor");
  });
});
