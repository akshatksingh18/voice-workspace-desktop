/**
 * The everyday screens in the whole app, with a stand-in for the Rust side:
 * the Status panel and microphone test, Word Replacements, History search and
 * recording lengths, what was said before Spoken Corrections, and the Hindi
 * option's visibility. Made-up data only.
 */
import { test, expect, type Page } from "@playwright/test";

// Runs in the page before the app.
const installBackend = (options: { spoken: string[] }) => {
  const w = window as any;
  const at = new Date(2026, 0, 5, 9, 30).getTime() / 1000;
  const entry = (id: number, text: string, uncorrected?: string) => ({
    id,
    file_name: `handy-${id}.wav`,
    timestamp: at + id * 60,
    saved: false,
    title: `Recording ${id}`,
    transcription_text: text,
    post_processed_text: null,
    post_process_prompt: null,
    post_process_requested: false,
    source_name: null,
    uncorrected_text: uncorrected ?? null,
  });
  const history = [
    entry(3, "Deploy the Kubernetes cluster tonight."),
    entry(
      2,
      "Lunch moved to noon.",
      "Lunch moved to one. Sorry, lunch moved to noon.",
    ),
    entry(1, "Water the beans."),
  ];
  const model = {
    id: "parakeet-en",
    name: "Parakeet English",
    description: "",
    filename: "parakeet.gguf",
    source: "Catalog",
    size_mb: 700,
    is_downloaded: true,
    is_downloading: false,
    partial_size: 0,
    accuracy_score: 0.9,
    speed_score: 0.9,
    supports_translation: false,
    is_recommended: true,
    supported_languages: ["en"],
    supports_language_selection: false,
    is_custom: false,
    supports_streaming: true,
    supports_language_detection: false,
  };
  const binding = (id: string, keys: string) => ({
    id,
    name: id,
    description: "",
    default_binding: keys,
    current_binding: keys,
  });
  const settings: Record<string, any> = {
    onboarding_completed: true,
    selected_model: model.id,
    app_language: "en",
    spoken_languages: options.spoken,
    selected_microphone: "Default",
    word_replacements: [],
    roman_hinglish_enabled: false,
    bindings: {
      transcribe: binding("transcribe", "ctrl+space"),
      cancel: binding("cancel", "escape"),
      paste_last: binding("paste_last", "alt+shift+z"),
      quick_note: binding("quick_note", "alt+shift+n"),
    },
  };
  const backend = {
    settings,
    micTest: { peak_db: -12.4, average_db: -30, silent: false },
    searches: [] as (string | null)[],
  };
  w.backend = backend;

  const callbacks = new Map<number, (event: any) => void>();
  const listeners = new Map<string, number[]>();
  let nextId = 1;

  const handlers: Record<string, (args: any) => unknown> = {
    get_app_settings: () => settings,
    get_default_settings: () => settings,
    is_recording: () => false,
    get_available_models: () => [model],
    get_current_model: () => model.id,
    get_available_microphones: () => [
      { index: "default", name: "Default", is_default: true },
      { index: "mic-1", name: "Desk Microphone", is_default: true },
      { index: "mic-2", name: "Headset", is_default: false },
    ],
    get_history_entries: ({ limit, search }) => {
      backend.searches.push(search);
      const term = (search ?? "").toLowerCase();
      const entries = history.filter(
        (e) =>
          !term ||
          (e.title + " " + e.transcription_text).toLowerCase().includes(term),
      );
      return { entries: entries.slice(0, limit ?? undefined), has_more: false };
    },
    get_recording_duration: ({ fileName }) =>
      fileName === "handy-3.wav" ? 4.6 : 61,
    test_microphone: () =>
      new Promise((resolve) => setTimeout(() => resolve(backend.micTest), 50)),
    change_spoken_corrections_setting: ({ enabled }) => {
      settings.spoken_corrections_enabled = enabled;
      return null;
    },
    change_technical_formatting_setting: ({ enabled }) => {
      settings.technical_formatting_enabled = enabled;
      return null;
    },
    update_word_replacements: ({ replacements }) => {
      settings.word_replacements = replacements;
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
      const handler = handlers[command];
      if (handler) return handler(args);
      return /^(get|list)_.*s$/.test(command) ? [] : null;
    },
  };
};

const openApp = async (page: Page, spoken = ["en"]) => {
  page.on("pageerror", (error) => console.log("page error:", error.message));
  await page.setViewportSize({ width: 900, height: 750 });
  await page.addInitScript(installBackend, { spoken });
  await page.goto("/");
};

const goTo = (page: Page, name: string) =>
  page.getByText(name, { exact: true }).first().click();

const shot = async (page: Page, name: string) => {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: "disabled" }),
    contentType: "image/png",
  });
};

test.describe("Everyday screens", () => {
  test("Status panel names the microphone and the last dictation", async ({
    page,
  }) => {
    await openApp(page);
    await expect(page.getByText("Ready", { exact: true })).toBeVisible();
    // Named in the panel and in the microphone list below it.
    await expect(
      page.getByText("Default (Desk Microphone)").first(),
    ).toBeVisible();
    await expect(
      page.getByText("Deploy the Kubernetes cluster tonight."),
    ).toBeVisible();
    await expect(page.getByText(/pastes it again/)).toBeVisible();
    await expect(page.getByText("Quick Note", { exact: true })).toBeVisible();
    await expect(page.getByText("Alt + Shift + N")).toBeVisible();
    await shot(page, "status");
  });

  test("microphone test reports what it heard", async ({ page }) => {
    await openApp(page);
    await page.getByRole("button", { name: "Test microphone" }).click();
    await expect(
      page.getByText("Heard you clearly (loudest -12 dB)."),
    ).toBeVisible();
    await page.evaluate(() => {
      (window as any).backend.micTest = {
        peak_db: -100,
        average_db: -100,
        silent: true,
      };
    });
    await page.getByRole("button", { name: "Test microphone" }).click();
    await expect(page.getByText(/No sound at all/)).toBeVisible();
    await shot(page, "microphone test");
  });

  test("word replacements are added and removed", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    await page.getByLabel("Phrase the app hears").fill("Cuba  Ernets");
    await page.getByLabel("Text to write instead").fill("Kubernetes");
    await page.getByLabel("Text to write instead").press("Enter");
    await expect(page.getByText("Cuba Ernets → Kubernetes")).toBeVisible();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.word_replacements,
      ),
    ).toEqual([{ from: "Cuba Ernets", to: "Kubernetes" }]);
    await shot(page, "word replacements");
    await page
      .getByRole("button", { name: "Remove the rule for Cuba Ernets" })
      .click();
    await expect(page.getByText("Cuba Ernets → Kubernetes")).toHaveCount(0);
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.word_replacements,
      ),
    ).toEqual([]);
  });

  test("spoken corrections and technical formatting are saved", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    const stored = (key: string) =>
      page.evaluate((k) => (window as any).backend.settings[k], key);
    const corrections = page.getByRole("checkbox", {
      name: "Spoken Corrections",
    });
    await expect(corrections).not.toBeChecked();
    // The checkbox is visually hidden behind the drawn switch.
    await corrections.dispatchEvent("click");
    await expect(corrections).toBeChecked();
    await expect.poll(() => stored("spoken_corrections_enabled")).toBe(true);
    await page
      .getByRole("checkbox", { name: "Technical & Shortcut Formatting" })
      .dispatchEvent("click");
    await expect.poll(() => stored("technical_formatting_enabled")).toBe(false);
    await shot(page, "spoken corrections");
  });

  test("history search and recording lengths", async ({ page }) => {
    await openApp(page);
    await goTo(page, "History");
    await expect(page.getByText("Lunch moved to noon.")).toBeVisible();
    // Lengths show before anything is played.
    await expect(page.getByText("0:04")).toBeVisible();
    await expect(page.getByText("1:01").first()).toBeVisible();

    await page.getByPlaceholder("Search dictations").fill("kubernetes");
    await expect(page.getByText("Lunch moved to noon.")).toHaveCount(0);
    await expect(
      page.getByText("Deploy the Kubernetes cluster tonight."),
    ).toBeVisible();
    expect(
      await page.evaluate(() => (window as any).backend.searches),
    ).toContain("kubernetes");
    await shot(page, "history search");

    // A Spoken Corrections entry keeps what was said.
    await page.getByPlaceholder("Search dictations").fill("");
    const said = "Lunch moved to one. Sorry, lunch moved to noon.";
    await expect(page.getByText(said)).toHaveCount(0);
    await page
      .getByRole("button", {
        name: "Show what you said before Spoken Corrections",
      })
      .click();
    await expect(page.getByText(said)).toBeVisible();

    await page.getByPlaceholder("Search dictations").fill("zebra");
    await expect(page.getByText("No dictations match “zebra”")).toBeVisible();
  });

  test("Hindi option shows only for Hindi speakers", async ({ page }) => {
    await openApp(page);
    await expect(
      page.getByText("Use full-recording recognition"),
    ).toBeVisible();
    await expect(page.getByText("Hindi in Roman Hinglish")).toHaveCount(0);
  });

  test("Hindi option shows when Hindi is a preferred language", async ({
    page,
  }) => {
    await openApp(page, ["en", "hi"]);
    await expect(page.getByText("Hindi in Roman Hinglish")).toBeVisible();
  });
});
