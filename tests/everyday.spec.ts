/**
 * The everyday screens in the whole app, with a stand-in for the Rust side:
 * the Dictation page (its status panel and microphone test, History search, the Saved filter, recording lengths, what
 * was said before Spoken Corrections, editing an entry and learning a Word
 * Replacement from it, and the Hindi option's visibility. Made-up data only.
 */
import { test, expect, type Page } from "@playwright/test";
import en from "../src/i18n/locales/en/translation.json" with { type: "json" };
import { SETTING_ROWS } from "../src/lib/settingsSearch";

// Runs in the page before the app.
const installBackend = (options: { spoken: string[] }) => {
  const w = window as any;
  const at = new Date(2026, 0, 5, 9, 30).getTime() / 1000;
  const entry = (
    id: number,
    text: string,
    uncorrected?: string,
    saved = false,
    app: string | null = null,
  ) => ({
    id,
    file_name: `handy-${id}.wav`,
    timestamp: at + id * 60,
    saved,
    title: `Recording ${id}`,
    transcription_text: text,
    post_processed_text: null,
    post_process_prompt: null,
    post_process_requested: false,
    source_name: null,
    uncorrected_text: uncorrected ?? null,
    app_name: app,
  });
  const history = [
    entry(3, "Deploy the Kubernetes cluster tonight."),
    entry(
      2,
      "Lunch moved to noon.",
      "Lunch moved to one. Sorry, lunch moved to noon.",
      false,
      "Slack",
    ),
    entry(1, "Water the beans.", undefined, true),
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
    // As a new install's defaults have it.
    spoken_corrections_enabled: true,
    bindings: {
      transcribe: binding("transcribe", "ctrl+space"),
      transcribe_2: binding("transcribe_2", ""),
      cancel: binding("cancel", "escape"),
      paste_last: binding("paste_last", "alt+shift+z"),
      quick_note: binding("quick_note", "alt+shift+n"),
      mark_moment: binding("mark_moment", "alt+shift+m"),
      voice_edit: binding("voice_edit", "alt+shift+e"),
      add_word: binding("add_word", "alt+shift+w"),
      add_snippet: binding("add_snippet", "alt+shift+s"),
      fix_text: binding("fix_text", "alt+shift+g"),
      word_for_word: binding("word_for_word", "alt+shift+x"),
      voice_command: binding("voice_command", ""),
      ask_screen: binding("ask_screen", ""),
      step_helper: binding("step_helper", ""),
    },
  };
  const backend = {
    settings,
    model,
    history,
    failDelete: false,
    micTest: { peak_db: -12.4, average_db: -30, silent: false },
    searches: [] as (string | null)[],
    exports: [] as { search: string | null; savedOnly: boolean }[],
    meetingUse: { meetings: 2, ms: 4_530_000 },
    usage: {
      dictations: 3,
      words: 120,
      previous_words: 1360,
      daily_words: [0, 20, 0, 40, 0, 0, 60],
      words_per_minute: 120,
      top_apps: [
        { name: "Slack", words: 70 },
        { name: "WINWORD", words: 1 },
      ],
    },
    totals: { dictations: 31, words: 450, streak_days: 4 },
    history,
  };
  backend.localCleanup = {
    supported: true,
    installed: false,
    downloading: false,
    download_bytes: 666_000_000,
  };
  backend.localCleanupDownloads = 0;
  backend.screenModel = {
    installed: false,
    downloading: false,
    download_bytes: 3_100_000_000,
  };
  backend.screenView = { step: "mark" };
  backend.helperModel = {
    installed: false,
    downloading: false,
    download_bytes: 3_000_000_000,
  };
  backend.helperView = null;
  backend.helperDone = [];
  backend.screenDone = [];
  backend.voiceEdit = {
    installed: false,
    downloading: false,
    download_bytes: 1_942_564_800,
  };
  backend.voiceEditDownloads = 0;
  // Files the picker returns, with their lengths.
  backend.fileSeconds = {};
  backend.transcribed = [];
  // What the bar asked for, and the views its window was made to fit.
  backend.barAsked = [] as string[];
  backend.folders = ["C:\\Users\\Me\\Documents", "C:\\Users\\Me\\Downloads"];
  backend.timers = { running: [], ringing: null };
  backend.wake = { on: false, listening: false };
  backend.barViews = [] as string[];
  const barDid = (what: string) => {
    backend.barAsked.push(what);
    return null;
  };
  backend.questions = [];
  w.backend = backend;
  // The backend's History filter: Saved, then search over title, text and app.
  const shown = (e: any, search: string | null, savedOnly: boolean) =>
    (!savedOnly || e.saved) &&
    (!search ||
      [e.title, e.transcription_text, e.app_name ?? ""]
        .join(" ")
        .toLowerCase()
        .includes(search.toLowerCase()));

  const callbacks = new Map<number, (event: any) => void>();
  const listeners = new Map<string, number[]>();
  let nextId = 1;
  const emit = (event: string, payload: unknown) => {
    for (const id of listeners.get(event) ?? []) {
      callbacks.get(id)?.({ event, id, payload });
    }
  };
  w.backend.emit = emit;
  w.backend.listens = (event: string) => listeners.has(event);

  const handlers: Record<string, (args: any) => unknown> = {
    get_app_settings: () => settings,
    change_shortcut_activation_setting: ({ activation }) => {
      backend.activation = activation;
      return null;
    },
    get_default_settings: () => settings,
    is_recording: () => false,
    get_available_models: () => [model],
    get_current_model: () => model.id,
    get_available_microphones: () => [
      { index: "default", name: "Default", is_default: true },
      { index: "mic-1", name: "Desk Microphone", is_default: true },
      { index: "mic-2", name: "Headset", is_default: false },
    ],
    get_history_entries: ({ limit, search, savedOnly }) => {
      backend.searches.push(search);
      const entries = history.filter((e) => shown(e, search, savedOnly));
      return { entries: entries.slice(0, limit ?? undefined), has_more: false };
    },
    edit_history_entry_text: ({ id, text }) => {
      const target = history.find((e) => e.id === id)!;
      target.uncorrected_text ??= target.transcription_text;
      target.transcription_text = text;
      emit("history-update-payload", { action: "updated", entry: target });
      return target;
    },
    get_usage_stats: () => backend.usage,
    count_history_entries: ({ search, savedOnly }) =>
      history.filter((e) => shown(e, search, savedOnly)).length,
    delete_history_entry: ({ id }) => {
      if (backend.failDelete) throw "locked";
      history.splice(
        history.findIndex((e) => e.id === id),
        1,
      );
      return null;
    },
    delete_history_entries: ({ search, savedOnly, expected }) => {
      const before = history.length;
      const matching = history.filter((e) =>
        shown(e, search, savedOnly),
      ).length;
      if (matching !== expected) return null;
      const keep = history.filter((e) => !shown(e, search, savedOnly));
      history.splice(0, history.length, ...keep);
      return before - history.length;
    },
    export_history: ({ search, savedOnly }) => {
      backend.exports.push({ search, savedOnly });
      const term = (search ?? "").toLowerCase();
      return history.filter(
        (e) =>
          (!savedOnly || e.saved) &&
          (!term || e.transcription_text.toLowerCase().includes(term)),
      ).length;
    },
    get_usage_totals: () => backend.totals,
    get_meeting_use: () => backend.meetingUse,
    list_meetings: ({ search }) => ({
      has_more: false,
      meetings: [
        {
          id: 1,
          title: "Kubernetes planning",
          started_at: at * 1000,
          ended_at: at * 1000 + 60_000,
          block_count: 1,
          tags: [],
          folder: null,
        },
      ].filter((m) => m.title.toLowerCase().includes(search ?? "")),
    }),
    list_notes: ({ filter }) => ({
      has_more: false,
      notes: [
        {
          id: 1,
          title: "Shopping",
          body: "Beans and rice",
          preview: "Beans and rice",
          tags: [],
          pinned: false,
          created_at: at * 1000,
          updated_at: at * 1000,
          revision: 1,
          deleted_at: null,
          meeting_id: null,
        },
      ].filter((n) =>
        (n.title + n.body).toLowerCase().includes(filter.search ?? ""),
      ),
    }),
    get_note: () => ({
      id: 1,
      title: "Shopping",
      body: "Beans and rice",
      tags: [],
      pinned: false,
      created_at: at * 1000,
      updated_at: at * 1000,
      revision: 1,
      deleted_at: null,
      meeting_id: null,
    }),
    change_learn_fixes_setting: ({ enabled }) => {
      settings.learn_fixes_enabled = enabled;
      return null;
    },
    change_box_names_setting: ({ enabled }) => {
      settings.box_names_enabled = enabled;
      return null;
    },
    take_snippet_draft: () => {
      const draft = backend.snippetDraft ?? null;
      backend.snippetDraft = null;
      return draft;
    },
    audio_file_seconds: ({ path }) => backend.fileSeconds[path] ?? null,
    transcribe_file: ({ path }) => {
      backend.transcribed.push(path);
      return entry(9, "");
    },
    "plugin:dialog|open": ({ options }) =>
      options.directory ? backend.picked : Object.keys(backend.fileSeconds),
    // The dialog plugin asks through one of these, depending on its version.
    "plugin:dialog|message": ({ message }) => {
      backend.questions.push(message);
      return "Skip";
    },
    "plugin:dialog|ask": ({ message }) => {
      backend.questions.push(message);
      return false;
    },
    answer_suggested_word: ({ word, add }) => {
      settings.suggested_words = settings.suggested_words.filter(
        (other: any) => other.word !== word,
      );
      const key = add ? "custom_words" : "dismissed_words";
      settings[key] = [...(settings[key] ?? []), word];
      return null;
    },
    update_custom_words: ({ words }) => {
      settings.custom_words = words;
      return null;
    },
    set_selected_microphone: ({ deviceName }) => {
      settings.selected_microphone = deviceName;
      return null;
    },
    update_backup_microphones: ({ names }) => {
      settings.backup_microphones = names;
      return names;
    },
    change_spoken_send_setting: ({ enabled }) => {
      settings.spoken_send_enabled = enabled;
      return null;
    },
    change_mute_while_recording_setting: ({ enabled }) => {
      settings.mute_while_recording = enabled;
      return null;
    },
    change_lower_while_recording_setting: ({ enabled }) => {
      settings.lower_while_recording = enabled;
      return null;
    },
    change_resting_bar_setting: ({ enabled }) => {
      settings.resting_bar = enabled;
      return null;
    },
    change_bar_along_setting: ({ along }) => {
      settings.bar_along = along;
      return null;
    },
    change_review_before_paste_setting: ({ enabled }) => {
      settings.review_before_paste = enabled;
      return null;
    },
    drag_bar: ({ done }) => barDid(done ? "dropped" : "dragged"),
    answer_review: ({ text }) => barDid(`answer: ${text}`),
    keep_review_draft: ({ text }) => barDid(`draft: ${text}`),
    set_bar_view: ({ view }) => {
      backend.barViews.push(view);
      return true;
    },
    bar_ready: () => barDid("ready"),
    bar_dictate: () => barDid("dictate"),
    bar_action: ({ action }) => barDid(action),
    answer_command_choice: ({ place }) => barDid(`choice ${place}`),
    command_folders: () => backend.folders,
    set_command_folders: ({ folders }) => {
      backend.folders = folders;
      return null;
    },
    timers: () => backend.timers,
    change_notch_setting: ({ enabled }) => {
      settings.notch_enabled = enabled;
      return null;
    },
    notch_playing: () => backend.playing ?? null,
    notch_fit: ({ width, height }) => {
      backend.notchSize = { width, height };
      return null;
    },
    notch_control: ({ control }) => barDid(control),
    notch_items: () => backend.items ?? [],
    notch_done: ({ item }) => {
      backend.items = backend.items.filter((one: string) => one !== item);
      return null;
    },
    notch_hide: () => barDid("hide the notch"),
    wake_state: () => backend.wake,
    change_wake_phrase_setting: ({ enabled }) => {
      settings.wake_phrase_enabled = enabled;
      return null;
    },
    cancel_timer: ({ endsAt }) => barDid(`cancel timer ${endsAt}`),
    answer_timer: ({ later }) =>
      barDid(later ? "a little later" : "stop the timer"),
    finish_dictation: () => barDid("finish"),
    cancel_operation: () => barDid("cancel"),
    undo_cancelled_dictation: () => barDid("undo"),
    change_silence_stop_setting: ({ seconds }) => {
      settings.silence_stop_seconds = seconds;
      return null;
    },
    "plugin:webview|set_webview_zoom": ({ value }) => {
      backend.zoom = value;
      return null;
    },
    change_paste_to_start_setting: ({ enabled }) => {
      settings.paste_to_start_enabled = enabled;
      return null;
    },
    change_binding: ({ id, binding: keys }) => {
      settings.bindings[id].current_binding = keys;
      return { success: true, binding: settings.bindings[id], error: null };
    },
    reset_binding: ({ id }) => {
      settings.bindings[id].current_binding =
        settings.bindings[id].default_binding;
      return { success: true, binding: settings.bindings[id], error: null };
    },
    export_settings: () => true,
    import_settings: () => {
      if (!settings.append_trailing_space) {
        settings.append_trailing_space = true;
        return { added: 3, skipped: 1 };
      }
      throw "This is not a Voice Workspace settings file";
    },
    export_dictionary: () => true,
    import_dictionary: () => {
      settings.word_replacements = [
        ...(settings.word_replacements ?? []),
        { from: "jay son", to: "JSON" },
      ];
      settings.app_style_apps = [
        ...(settings.app_style_apps ?? []),
        { name: "notion", kind: "work" },
      ];
      return { words: 0, rules: 1, snippets: 0, apps: 1, skipped: 2 };
    },
    get_recording_duration: ({ fileName }) =>
      fileName === "handy-3.wav" ? 4.6 : 61,
    test_microphone: () =>
      new Promise((resolve) => setTimeout(() => resolve(backend.micTest), 50)),
    change_spoken_corrections_setting: ({ enabled }) => {
      settings.spoken_corrections_enabled = enabled;
      return null;
    },
    change_correct_last_setting: ({ enabled }) => {
      settings.correct_last_enabled = enabled;
      return null;
    },
    change_daily_word_goal_setting: ({ words }) => {
      settings.daily_word_goal = words;
      return null;
    },
    try_text_rules: ({ text }) =>
      (settings.word_replacements ?? []).reduce(
        (now: string, rule: { from: string; to: string }) =>
          now.replaceAll(rule.from, rule.to),
        text.trim() === "scratch that" ? "" : text.trim(),
      ),
    change_experimental_enabled_setting: ({ enabled }) => {
      settings.experimental_enabled = enabled;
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
    update_saved_edits: ({ edits }) => {
      settings.saved_edits = edits;
      return null;
    },
    update_snippets: ({ snippets }) => {
      settings.snippets = snippets;
      return null;
    },
    update_app_styles: ({ enabled, styles }) => {
      settings.app_styles_enabled = enabled;
      settings.app_styles = styles;
      return null;
    },
    program_style_kind: ({ name }) => {
      const own = (settings.app_style_apps ?? []).find(
        (app: { name: string }) => app.name === name.toLowerCase(),
      );
      if (own) return { kind: own.kind, browser: false };
      return name.toLowerCase() === "slack"
        ? { kind: "work", browser: false }
        : { kind: "other", browser: name.toLowerCase() === "chrome" };
    },
    update_cursor_text_setting: ({ enabled, excludedApps }) => {
      settings.fit_cursor_text_enabled = enabled;
      settings.cursor_text_excluded_apps = excludedApps;
      return excludedApps;
    },
    update_shortcut_excluded_apps: ({ apps }) => {
      settings.shortcut_excluded_apps = apps;
      return apps;
    },
    check_custom_sounds: () => ({ start: false, stop: false }),
    get_audio_file_path: () => "clip.wav",
    get_available_accelerators: () => ({
      transcribe: ["auto", "cpu"],
      gpu_devices: [],
    }),
    update_app_style_apps: ({ apps }) => {
      settings.app_style_apps = apps;
      return apps;
    },
    // Local Cleanup's files: a download that reports half way, then done.
    local_cleanup_status: () => backend.localCleanup,
    download_local_cleanup: () => {
      backend.localCleanupDownloads += 1;
      emit("local-cleanup-download-progress", {
        downloaded: 333_000_000,
        total: 666_000_000,
      });
      backend.localCleanup = { ...backend.localCleanup, installed: true };
      return null;
    },
    remove_local_cleanup: () => {
      backend.localCleanup = { ...backend.localCleanup, installed: false };
      return null;
    },
    // The voice edit's model runs on Local Cleanup's llama.cpp.
    voice_edit_model_status: () => ({
      ...backend.voiceEdit,
      llama_installed: backend.localCleanup.installed,
    }),
    download_voice_edit_model: () => {
      backend.voiceEditDownloads += 1;
      backend.voiceEdit = { ...backend.voiceEdit, installed: true };
      return null;
    },
    remove_voice_edit_model: () => {
      backend.voiceEdit = { ...backend.voiceEdit, installed: false };
      return null;
    },
    screen_question_status: () => backend.screenModel,
    download_screen_question_model: () => {
      emit("screen-question-download-progress", { downloaded: 1, total: 2 });
      return new Promise((resolve) => {
        backend.finishScreenModel = () => {
          backend.screenModel = { ...backend.screenModel, installed: true };
          resolve(null);
        };
      });
    },
    remove_screen_question_model: () => {
      backend.screenModel = { ...backend.screenModel, installed: false };
      return null;
    },
    step_helper_model_status: () => backend.helperModel,
    download_step_helper_model: () => {
      backend.helperModel = { ...backend.helperModel, installed: true };
      return null;
    },
    step_helper_view: () => backend.helperView,
    step_helper_card: ({ card }) => {
      backend.helperCard = card;
    },
    step_helper_answer: ({ yes }) => {
      backend.helperDone.push(yes);
    },
    step_helper_more: () => {
      backend.helperDone.push("more");
    },
    step_helper_put_back: () => {
      backend.helperDone.push("put back");
    },
    step_helper_close: () => {
      backend.helperDone.push("close");
    },
    screen_ask_view: () => backend.screenView,
    screen_ask_box: ({ area }) => {
      backend.screenBox = area;
      return null;
    },
    screen_ask_card: ({ card }) => {
      backend.screenCard = card;
    },
    screen_ask_again: () => {
      backend.screenDone.push("again");
    },
    screen_ask_copy: () => {
      backend.screenDone.push("copy");
      return null;
    },
    screen_ask_close: () => {
      backend.screenDone.push("close");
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

// These open inside Settings; every other page has its own tab.
const SETTINGS_PAGES = ["General", "Models", "Advanced", "Debug", "About"];
const goTo = async (page: Page, name: string) => {
  if (SETTINGS_PAGES.includes(name)) {
    await page.getByText("Settings", { exact: true }).first().click();
  }
  await page.getByText(name, { exact: true }).first().click();
};

const shot = async (page: Page, name: string) => {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: "disabled" }),
    contentType: "image/png",
  });
};

test.describe("Everyday screens", () => {
  test("the first page shows the dictations and what the app is ready for", async ({
    page,
  }) => {
    await openApp(page);
    const status = page.getByRole("complementary", {
      name: "Dictation status",
    });
    await expect(status.getByText("Ready", { exact: true })).toBeVisible();
    await expect(status.getByText("Default (Desk Microphone)")).toBeVisible();
    // The main shortcut as keys, the others by name.
    await expect(status.getByText("Space", { exact: true })).toBeVisible();
    await expect(status.getByText("Quick Note", { exact: true })).toBeVisible();
    await expect(status.getByText("Alt + Shift + N")).toBeVisible();
    await expect(
      page.getByText("Deploy the Kubernetes cluster tonight."),
    ).toBeVisible();
    await shot(page, "dictation");

    // The phrases the app acts on; those for "Send it" only when it is on.
    const swap = status.getByText("“Correct Maria to Priya”");
    await expect(swap).toBeHidden();
    await status.getByText("What you can say").click();
    await expect(swap).toBeVisible();
    await expect(status.getByText("“new line”, “new paragraph”")).toBeVisible();
    await expect(status.getByText(/^“Send it”/)).toHaveCount(0);
    await shot(page, "what-to-say");
    await status.getByText("What you can say").click();

    // The panel says when a recording runs, wherever it was started.
    const phase = (phase: string) =>
      page.evaluate(
        (value) =>
          (window as any).backend.emit("recording-state-event", {
            phase: value,
          }),
        phase,
      );
    await phase("started");
    await expect(status.getByText("Listening", { exact: true })).toBeVisible();
    await phase("stopped");
    await expect(status.getByText("Ready", { exact: true })).toBeVisible();
  });

  test("the first start goes from languages to trying it out", async ({
    page,
  }) => {
    const problems: string[] = [];
    page.on("pageerror", (error) => problems.push(error.message));
    await page.setViewportSize({ width: 1040, height: 720 });
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.addInitScript(() => {
      const { backend } = window as any;
      backend.settings.onboarding_completed = false;
      // A model the app offers, so the model step has something to show.
      backend.model.source = {
        HuggingFace: {
          repo_id: "handy-computer/parakeet-unified-en-0.6b-gguf",
        },
      };
    });
    await page.goto("/");
    await expect(
      page.getByText("Speak instead of typing, in any app"),
    ).toBeVisible();
    await shot(page, "start welcome");
    // The flow takes up at the step it was left at.
    for (const step of ["model", "demo", "try", "done"]) {
      await page.evaluate((step) => {
        const kept = JSON.parse(
          localStorage.getItem("handy.onboarding") ?? "{}",
        );
        localStorage.setItem(
          "handy.onboarding",
          JSON.stringify({ ...kept, languages: ["en"], step }),
        );
      }, step);
      await page.reload();
      await expect(
        page
          .getByText(/^Step \d of \d$/)
          .or(page.getByLabel(/^Step \d of \d$/))
          .first(),
      ).toBeAttached();
      // The drawn laptop shows the dictation bar while it "listens".
      if (step === "demo") {
        await expect(page.locator('.demo-pill[data-state="rec"]')).toBeVisible({
          timeout: 10_000,
        });
        await page.waitForTimeout(700);
      }
      await shot(page, `start ${step}`);
    }
    expect(problems).toEqual([]);
  });

  test("Insights counts the week and everything kept", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Insights");
    const figure = (label: string | RegExp) =>
      page
        .locator("dt", { hasText: label })
        .locator("xpath=following-sibling::dd");
    // The last 7 days: 120 words is 3 minutes typed, 1 spoken at the measured
    // 120 words a minute. Then everything kept.
    await expect(figure("Words dictated")).toHaveText(["120", "450"]);
    await expect(figure("Dictations")).toHaveText(["3", "31"]);
    await expect(figure(/^Words a minute/)).toHaveText("120");
    await expect(figure("Minutes saved")).toHaveText("2");
    await expect(figure("Days in a row")).toHaveText("4");
    const week = page.getByRole("list", { name: "Words per day" });
    await expect(week.getByRole("listitem")).toHaveCount(7);
    await expect(week.getByRole("listitem").last()).toHaveAccessibleName(
      /: 60 words$/,
    );
    await expect(
      page.getByText("1,240 words fewer than in the 7 days before."),
    ).toBeVisible();
    // The programs dictated into most, from History's program names.
    await expect(
      page
        .getByRole("list", { name: "Where the words went" })
        .getByRole("listitem"),
    ).toHaveText(["Slack70 words", "WINWORD1 word"]);
    await expect(figure(/^Meetings$/)).toHaveText("2");
    await expect(figure("Minutes in meetings")).toHaveText("76");
    await shot(page, "insights");
  });

  test("one search finds dictations, meetings, notes and settings", async ({
    page,
  }) => {
    await openApp(page);
    const field = page.getByRole("combobox", { name: "Search everything" });
    const options = page.getByRole("option");
    const tab = (name: string) =>
      page.getByRole("button", { name, exact: true });
    // The newest of each before anything is typed.
    await page.getByRole("button", { name: "Search", exact: true }).click();
    await expect(field).toBeFocused();
    await expect(options).toHaveCount(5);
    await shot(page, "search everything");

    // A dictation: Dictation lists what was searched for, and lights it up.
    await field.fill("kubernetes");
    await expect(options).toHaveText([
      /^Kubernetes planning/,
      /^Deploy the Kubernetes cluster tonight\./,
    ]);
    await field.press("ArrowDown");
    await expect(options.nth(1)).toHaveAttribute("aria-selected", "true");
    await shot(page, "search everything found");
    await field.press("Enter");
    await expect(field).toHaveCount(0);
    await expect(page.locator('[data-entry="3"]')).toHaveClass(/found-setting/);
    await expect(page.locator("[data-entry]")).toHaveCount(1);

    // A note, from another page.
    await page.keyboard.press("Control+k");
    await field.fill("rice");
    await expect(options).toHaveCount(1);
    await options.click();
    await expect(tab("Notes")).toHaveAttribute("aria-current", "page");
    await expect(page.getByText("Beans and rice")).toBeVisible();

    // A setting.
    await page.keyboard.press("Control+k");
    await field.fill("daily goal");
    await expect(options).toHaveCount(1);
    await field.press("Enter");
    await expect(page.locator('[data-setting="Daily goal"]')).toHaveClass(
      /found-setting/,
    );
    await page.keyboard.press("Control+k");
    await field.fill("zzzz");
    await expect(page.getByText("Nothing found.")).toBeVisible();
    await field.press("Escape");
    await expect(field).toHaveCount(0);
  });

  test("a daily goal shows how far today has come", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Insights");
    const bar = page.getByRole("progressbar", { name: "Daily goal" });
    await expect(bar).toHaveCount(0);
    const row = page.locator('[data-setting="Daily goal"]');
    await row.getByRole("button", { name: "No goal" }).click();
    await row.getByRole("button", { name: "250 words" }).click();
    await expect(page.getByText("60 of 250 words today.")).toBeVisible();
    await expect(bar).toHaveAttribute("aria-valuenow", "60");
    await shot(page, "insights goal");
    await row.getByRole("button", { name: "250 words" }).click();
    await row.getByRole("button", { name: "No goal" }).click();
    await expect(bar).toHaveCount(0);
  });

  test("the text rules can be tried without speaking", async ({ page }) => {
    await openApp(page);
    await page.evaluate(() => {
      (window as any).backend.settings.word_replacements = [
        { from: "jay son", to: "JSON" },
      ];
    });
    await goTo(page, "Dictionary");
    const box = page.getByRole("textbox", { name: "Sentence to try" });
    const result = page.getByTestId("rules-result");
    await box.fill("Send the jay son file.");
    await expect(result).toHaveText("Send the JSON file.");
    await shot(page, "dictionary try");
    await box.fill("Nothing to change.");
    await expect(page.getByText("Pasted just as typed.")).toBeVisible();
    await expect(result).toHaveCount(0);
    await box.fill("scratch that");
    await expect(result).toHaveText("Nothing is pasted.");
    await box.fill("");
    await expect(result).toHaveCount(0);
  });

  test("correcting the last dictation needs Spoken Corrections", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    const last = page.getByRole("checkbox", {
      name: "Correct the Last Dictation",
    });
    await expect(last).toBeChecked();
    await last.dispatchEvent("click");
    await expect(last).not.toBeChecked();
    await last.dispatchEvent("click");
    await expect(last).toBeChecked();
    await page
      .getByRole("checkbox", { name: "Spoken Corrections" })
      .dispatchEvent("click");
    await expect(last).not.toBeChecked();
    await expect(last).toBeDisabled();
  });

  test("every setting the search knows is on its page", async ({ page }) => {
    test.slow();
    await openApp(page);
    // Everything that can be switched on is, from the next start.
    await page.addInitScript(() =>
      Object.assign((window as any).backend.settings, {
        experimental_enabled: true,
        debug_mode: true,
      }),
    );
    await page.reload();
    const text = (key: string) =>
      key.split(".").reduce((at: any, part) => at[part], en) as string;
    const missing: string[] = [];
    const pages = [...new Set(SETTING_ROWS.map((row) => row.section))];
    for (const section of pages) {
      await goTo(page, text(`sections.${section}`));
      for (const row of SETTING_ROWS.filter((r) => r.section === section)) {
        const title = text(row.title);
        expect(
          row.description && text(row.description),
          row.title,
        ).toBeTruthy();
        // A backup needs a microphone chosen first.
        if (row.title.includes("backupMicrophones")) continue;
        const shown = page.locator(`[data-setting="${title}"]`).first();
        await shown
          .waitFor({ state: "attached", timeout: 2000 })
          .catch(() => missing.push(`${section}: ${title}`));
      }
    }
    expect(missing).toEqual([]);
  });

  test("a setting is found by its name or by another word for it", async ({
    page,
  }) => {
    await openApp(page);
    await expect(page.getByRole("navigation", { name: "Pages" })).toBeVisible();
    await page.keyboard.press("Control+,");
    await page.keyboard.press("Control+f");
    const search = page.getByRole("searchbox", { name: "Find a setting" });
    await expect(search).toBeFocused();
    await search.fill("dark mode");
    const found = page
      .getByRole("list", { name: "Settings found" })
      .getByRole("button");
    await expect(found).toHaveText(["Application ThemeAbout"]);
    await found.click();
    const theme = page.locator('[data-setting="Application Theme"]');
    await expect(theme).toBeFocused();
    await expect(theme).toHaveClass(/found-setting/);

    // Enter opens the best match, and it is scrolled into view.
    await search.fill("history");
    await expect(found.first()).toHaveText("History LimitAdvanced");
    await search.press("Enter");
    await expect(
      page.locator('[data-setting="History Limit"]'),
    ).toBeInViewport();
    await shot(page, "settings search");

    // Settings that are switched off stay out of it.
    await search.fill("voice edit model");
    await expect(page.getByText("No setting by that name.")).toBeVisible();
    await search.press("Escape");
    await expect(
      page.getByRole("button", { name: "Advanced", exact: true }),
    ).toBeVisible();
  });

  test("Ctrl with a number opens a tab, with plus and minus resizes", async ({
    page,
  }) => {
    await openApp(page);
    const tab = (name: string) =>
      page
        .getByRole("navigation", { name: "Pages" })
        .getByRole("button", { name, exact: true });
    await expect(tab("Insights")).toBeVisible();
    await page.keyboard.press("Control+8");
    await expect(tab("Insights")).toHaveAttribute("aria-current", "page");
    await page.keyboard.press("Control+5");
    await expect(tab("Dictionary")).toHaveAttribute("aria-current", "page");

    const zoom = () => page.evaluate(() => (window as any).backend.zoom);
    await page.keyboard.press("Control+=");
    await page.keyboard.press("Control+=");
    await expect.poll(zoom).toBe(1.25);
    await goTo(page, "About");
    const size = page.locator('[data-setting="Text Size"]');
    await expect(size.getByRole("button", { name: "125%" })).toBeVisible();
    await page.keyboard.press("Control+-");
    await expect.poll(zoom).toBe(1.1);
    // It is still there the next time the window opens.
    await page.reload();
    await expect.poll(zoom).toBe(1.1);
    await page.keyboard.press("Control+0");
    await expect.poll(zoom).toBe(1);
  });

  test("the largest text leaves every tab within reach", async ({ page }) => {
    await openApp(page);
    // The smallest window at 140%.
    await page.setViewportSize({ width: 543, height: 430 });
    await page.getByText("Settings", { exact: true }).first().click();
    const search = page.getByRole("searchbox", { name: "Find a setting" });
    await expect(search).toBeInViewport();
    await shot(page, "largest text");
    const wider = await page.evaluate(
      () =>
        document.documentElement.scrollWidth -
        document.documentElement.clientWidth,
    );
    expect(wider).toBe(0);
  });

  test("a recording left running can end after a silence", async ({ page }) => {
    await openApp(page);
    await goTo(page, "General");
    const row = page.locator('[data-setting="Stop After Silence"]');
    await row.getByRole("button", { name: "Never" }).click();
    await row.getByRole("button", { name: "5 seconds" }).click();
    await expect(row.getByRole("button", { name: "5 seconds" })).toBeVisible();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.silence_stop_seconds,
      ),
    ).toBe(5);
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

  test("an unplugged microphone stays chosen and its backups stand in", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "General");
    const stored = (key: string) =>
      page.evaluate((k) => (window as any).backend.settings[k], key);
    // The system default needs no backup.
    await expect(page.getByText("Backup Microphones")).toHaveCount(0);
    await goTo(page, "Dictation");
    await page.evaluate(() => {
      const { settings } = (window as any).backend;
      settings.selected_microphone = "USB Mic";
      (window as any).backend.emit("settings-changed", {
        setting: "selected_microphone",
      });
    });
    await expect(
      page.getByText(
        "Not connected. Desk Microphone is used until it is back.",
      ),
    ).toBeVisible();
    await goTo(page, "General");
    await expect(
      page.getByRole("button", { name: "USB Mic (not connected)" }),
    ).toBeVisible();
    await page.getByRole("button", { name: "Add a backup..." }).click();
    await page.getByRole("button", { name: "Headset", exact: true }).click();
    await expect.poll(() => stored("backup_microphones")).toEqual(["Headset"]);
    await page
      .getByRole("list", { name: "Backup Microphones" })
      .scrollIntoViewIfNeeded();
    await shot(page, "backup microphones");
    await goTo(page, "Dictation");
    await expect(
      page.getByText("Not connected. Headset is used until it is back."),
    ).toBeVisible();
    await goTo(page, "General");
    await page
      .getByRole("button", { name: "Remove the backup Headset" })
      .click();
    await expect.poll(() => stored("backup_microphones")).toEqual([]);
  });

  test("a mouse side button can be a shortcut", async ({ page }) => {
    await openApp(page);
    await goTo(page, "General");
    await page.evaluate(() => {
      const { settings } = (window as any).backend;
      settings.keyboard_implementation = "handy_keys";
      (window as any).backend.emit("settings-changed", {
        setting: "keyboard_implementation",
      });
    });
    await page.getByText("Alt + Shift + Z", { exact: true }).click();
    // Pressing the button away from the box must not end the recording.
    await page.mouse.move(20, 700);
    await page.mouse.down({ button: "middle" });
    await page.mouse.up({ button: "middle" });
    const press = (is_key_down: boolean) =>
      page.evaluate(
        (down) =>
          (window as any).backend.emit("handy-keys-event", {
            modifiers: [],
            key: "mousex1",
            is_key_down: down,
            hotkey_string: "mousex1",
          }),
        is_key_down,
      );
    await press(true);
    await press(false);
    await expect(page.getByText("Mouse Back", { exact: true })).toBeVisible();
    expect(
      await page.evaluate(
        () =>
          (window as any).backend.settings.bindings.paste_last.current_binding,
      ),
    ).toBe("mousex1");
    await shot(page, "mouse shortcut");
  });

  test("other sound can be turned down or muted while recording", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "General");
    const stored = () =>
      page.evaluate(() => {
        const s = (window as any).backend.settings;
        return [s.mute_while_recording ?? false, s.lower_while_recording];
      });
    const pick = async (from: string, to: string) => {
      const button = (name: string) =>
        page.getByRole("button", { name, exact: true });
      await button(from).first().click();
      await button(to).last().click();
    };
    await pick("Leave as it is", "Turn down");
    await expect.poll(stored).toEqual([true, true]);
    await pick("Turn down", "Mute");
    await expect.poll(stored).toEqual([true, false]);
    await shot(page, "other sound");
    await pick("Mute", "Leave as it is");
    await expect.poll(stored).toEqual([false, false]);
    await expect(page.getByText("Word for Word")).toBeVisible();
  });

  test("Send it and pasting where the dictation started are opt-in", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    const stored = (key: string) =>
      page.evaluate((k) => (window as any).backend.settings[k], key);
    for (const [name, key] of [
      ["Say “Send it” to Send", "spoken_send_enabled"],
      ["Paste Where I Started", "paste_to_start_enabled"],
    ]) {
      const toggle = page.getByRole("checkbox", { name });
      await expect(toggle).not.toBeChecked();
      await toggle.dispatchEvent("click");
      await expect(toggle).toBeChecked();
      await expect.poll(() => stored(key)).toBe(true);
    }
    await shot(page, "send it");
  });

  test("word replacements are added, edited and removed", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Dictionary");
    await expect(page.getByText("Custom Words").first()).toBeVisible();
    await page.getByLabel("Phrase the app hears").fill("Cuba  Ernets");
    await page.getByLabel("Text to write instead").fill("Kubernetes");
    await page.getByLabel("Text to write instead").press("Enter");
    await expect(page.getByText("Cuba Ernets → Kubernetes")).toBeVisible();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.word_replacements,
      ),
    ).toEqual([{ from: "Cuba Ernets", to: "Kubernetes" }]);
    await shot(page, "dictionary");

    // Editing fills the boxes and saves over the same rule.
    await page
      .getByRole("button", { name: "Edit the rule for Cuba Ernets" })
      .click();
    await expect(page.getByLabel("Text to write instead")).toHaveValue(
      "Kubernetes",
    );
    await page.getByLabel("Text to write instead").fill("K8s");
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(page.getByText("Cuba Ernets → K8s")).toBeVisible();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.word_replacements,
      ),
    ).toEqual([{ from: "Cuba Ernets", to: "K8s" }]);

    await page
      .getByRole("button", { name: "Remove the rule for Cuba Ernets" })
      .click();
    await expect(page.getByText("Cuba Ernets → K8s")).toHaveCount(0);
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.word_replacements,
      ),
    ).toEqual([]);
    await expect(page.getByText("Removed “Cuba Ernets”.")).toBeVisible();
    await shot(page, "a removed rule");
    await page.getByRole("button", { name: "Undo" }).click();
    await expect(page.getByText("Cuba Ernets → K8s")).toBeVisible();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.word_replacements,
      ),
    ).toEqual([{ from: "Cuba Ernets", to: "K8s" }]);
  });

  test("several rules can be pasted at once", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Dictionary");
    await page.getByRole("button", { name: "Paste several" }).click();
    await page
      .getByLabel("Rules to add, one per line")
      .fill("cuba ernets -> Kubernetes\npost gress → PostgreSQL\nnot a rule");
    await page.getByRole("button", { name: "Add these" }).click();
    await expect(page.getByText("cuba ernets → Kubernetes")).toBeVisible();
    await expect(page.getByText("Added 2 rules; skipped 1.")).toBeVisible();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.word_replacements,
      ),
    ).toEqual([
      { from: "cuba ernets", to: "Kubernetes" },
      { from: "post gress", to: "PostgreSQL" },
    ]);
  });

  test("snippets are added, edited and removed", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Snippets");
    const stored = () =>
      page.evaluate(() => (window as any).backend.settings.snippets);
    await page.getByLabel("Snippet cue").fill("My address");
    // The date and time fields are explained beside the text box.
    await expect(
      page.getByText(/^\{date\}, \{day\}, \{time\} and \{isodate\}/),
    ).toBeVisible();
    await page.getByLabel("Snippet text").fill("1 Main Street\nSpringfield");
    await page.getByRole("button", { name: "Add snippet" }).click();
    await expect(page.getByText("“My address”", { exact: true })).toBeVisible();
    await expect.poll(stored).toEqual([
      {
        cue: "My address",
        text: "1 Main Street\nSpringfield",
        inline: false,
      },
    ]);
    await page
      .getByRole("button", { name: "Edit the snippet “My address”" })
      .click();
    await expect(page.getByLabel("Snippet text")).toHaveValue(
      "1 Main Street\nSpringfield",
    );
    await page.getByLabel("Snippet text").fill("2 Oak Road");
    await page.getByLabel("Snippet text").press("Control+Enter");
    await expect
      .poll(stored)
      .toEqual([{ cue: "My address", text: "2 Oak Road", inline: false }]);
    // A second snippet with the same cue, written differently, is refused.
    await page.getByLabel("Snippet cue").fill("my address!");
    await page.getByLabel("Snippet text").fill("Elsewhere");
    await page.getByRole("button", { name: "Add snippet" }).click();
    await expect(
      page.getByText("There is already a snippet for “My address”"),
    ).toBeVisible();
    await shot(page, "snippets");

    // Only a cue of two or more words can expand inside a sentence.
    const inside = page.getByRole("checkbox", { name: /inside a sentence/ });
    await page.getByLabel("Snippet cue").fill("sig");
    await expect(inside).toBeDisabled();
    // A hesitation does not count as a word of the cue.
    await page.getByLabel("Snippet cue").fill("um sig");
    await expect(inside).toBeDisabled();
    await page.getByLabel("Snippet cue").fill("booking link");
    await expect(inside).toBeEnabled();
    await inside.check();
    await page.getByLabel("Snippet text").fill("https://example.com/book");
    await page.getByRole("button", { name: "Add snippet" }).click();
    await expect(page.getByText("inside sentences too")).toBeVisible();
    await expect.poll(stored).toContainEqual({
      cue: "booking link",
      text: "https://example.com/book",
      inline: true,
    });
    await page
      .getByRole("button", { name: "Remove the snippet “My address”" })
      .click();
    await expect
      .poll(stored)
      .toEqual([
        { cue: "booking link", text: "https://example.com/book", inline: true },
      ]);
  });

  test("Style page sets a style for each kind of app", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Style");
    const stored = () =>
      page.evaluate(() => {
        const s = (window as any).backend.settings;
        return { enabled: s.app_styles_enabled, styles: s.app_styles };
      });
    const toggle = page.getByRole("checkbox", {
      name: "Match the style to the app",
    });
    await expect(toggle).not.toBeChecked();
    await toggle.dispatchEvent("click");
    await expect.poll(async () => (await stored()).enabled).toBe(true);

    const personal = page.getByRole("radiogroup", {
      name: "Personal messages",
    });
    await expect(
      personal.getByRole("radio", { name: /Formal/ }),
    ).toHaveAttribute("aria-checked", "true");
    await personal.getByRole("radio", { name: /Very casual/ }).click();
    await page
      .getByRole("radiogroup", { name: "Email" })
      .getByRole("radio", { name: /Formal/ })
      .click();
    await page
      .getByRole("radiogroup", { name: "Work messages" })
      .getByRole("radio", { name: /^Casual/ })
      .click();
    await expect.poll(stored).toEqual({
      enabled: true,
      styles: { personal: "very_casual", email: "formal", work: "casual" },
    });
    await expect(
      personal.getByRole("radio", { name: /Very casual/ }),
    ).toHaveAttribute("aria-checked", "true");
    await shot(page, "style");
  });

  test("fitting the text at the cursor can be turned off or limited", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Style");
    const stored = () =>
      page.evaluate(() => {
        const s = (window as any).backend.settings;
        return [s.fit_cursor_text_enabled, s.cursor_text_excluded_apps];
      });
    const toggle = page.getByRole("checkbox", {
      name: "Fit the text at the cursor",
    });
    // On by default, also for settings saved before it existed.
    await expect(toggle).toBeChecked();
    const excluded = page.getByLabel("Never read these apps");
    await excluded.fill("C:\\Apps\\Bank.exe, Notion,, notion");
    await excluded.press("Enter");
    await expect.poll(stored).toEqual([true, ["bank", "notion"]]);
    await expect(excluded).toHaveValue("bank, notion");
    await shot(page, "style-cursor");
    await toggle.dispatchEvent("click");
    await expect.poll(stored).toEqual([false, ["bank", "notion"]]);
  });

  test("your own apps and sites can be put into a kind", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Style");
    const stored = () =>
      page.evaluate(() => (window as any).backend.settings.app_style_apps);
    const name = page.getByLabel("App or site name");
    const add = page.getByRole("button", { name: "Add", exact: true });
    await expect(add).toBeDisabled();

    // A full path and .exe are trimmed to the program name.
    await name.fill("C:\\Program Files\\Notion\\Notion.exe");
    await add.click();
    await name.fill("Google  Docs");
    await page.getByLabel("Kind of app").selectOption("email");
    await name.press("Enter");
    await expect.poll(stored).toEqual([
      { name: "notion", kind: "work" },
      { name: "google docs", kind: "email" },
    ]);
    await expect(name).toHaveValue("");
    // Each kind's description lists what was added to it.
    await expect(
      page.getByText(
        "Outlook, Thunderbird, Gmail and other webmail · yours: google docs",
      ),
    ).toBeVisible();

    await name.fill("NOTION");
    await expect(
      page.getByText("notion is already on the list."),
    ).toBeVisible();
    await expect(add).toBeDisabled();
    await shot(page, "style-own-apps");

    await page.getByRole("button", { name: "Remove notion" }).click();
    await expect.poll(stored).toEqual([{ name: "google docs", kind: "email" }]);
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
    // On for new installs; it can be turned off and on again.
    await expect(corrections).toBeChecked();
    // The checkbox is visually hidden behind the drawn switch.
    await corrections.dispatchEvent("click");
    await expect(corrections).not.toBeChecked();
    await expect.poll(() => stored("spoken_corrections_enabled")).toBe(false);
    await corrections.dispatchEvent("click");
    await expect(corrections).toBeChecked();
    await expect.poll(() => stored("spoken_corrections_enabled")).toBe(true);
    await page
      .getByRole("checkbox", { name: "Technical & Shortcut Formatting" })
      .dispatchEvent("click");
    await expect.poll(() => stored("technical_formatting_enabled")).toBe(false);
    await shot(page, "spoken corrections");
  });

  test("local cleanup files download only on a click and can be removed", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    // Local Cleanup sits in the Experimental group.
    await page
      .getByRole("checkbox", { name: "Experimental Features" })
      .dispatchEvent("click");
    const downloads = () =>
      page.evaluate(() => (window as any).backend.localCleanupDownloads);
    const button = page.getByRole("button", { name: "Download (666 MB)" });
    await expect(button).toBeVisible();
    // Opening the page downloads nothing.
    expect(await downloads()).toBe(0);
    // The row sits low on the page; bring it into the screenshot.
    await button.scrollIntoViewIfNeeded();
    await shot(page, "local cleanup files");
    await button.click();
    await expect(page.getByText("Installed", { exact: true })).toBeVisible();
    expect(await downloads()).toBe(1);
    await page.getByRole("button", { name: "Remove", exact: true }).click();
    await expect(
      page.getByRole("button", { name: "Download (666 MB)" }),
    ).toBeVisible();
  });

  test("saved edits are added, changed and removed", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    await page
      .getByRole("checkbox", { name: "Experimental Features" })
      .dispatchEvent("click");
    const saved = () =>
      page.evaluate(() => (window as any).backend.settings.saved_edits);
    const name = page.getByLabel("Saved edit name");
    const instruction = page.getByLabel("Saved edit instruction");
    await name.fill("Polish");
    await instruction.fill("Make it clear and friendly");
    await instruction.press("Enter");
    await expect(page.getByText("“Polish”")).toBeVisible();
    expect(await saved()).toEqual([
      { name: "Polish", instruction: "Make it clear and friendly" },
    ]);
    // The same name again is refused.
    await name.fill("polish!");
    await instruction.fill("Something else");
    await instruction.press("Enter");
    await expect(
      page.getByText("There is already a saved edit with this name"),
    ).toBeVisible();
    expect(await saved()).toHaveLength(1);
    await page.getByRole("button", { name: "Edit saved edit Polish" }).click();
    await expect(name).toHaveValue("Polish");
    await instruction.fill("Make it formal");
    await instruction.press("Enter");
    await expect(page.getByText("Make it formal")).toBeVisible();
    await name.scrollIntoViewIfNeeded();
    await shot(page, "saved edits");
    await page
      .getByRole("button", { name: "Remove saved edit Polish" })
      .click();
    await expect(page.getByText("“Polish”", { exact: true })).toHaveCount(0);
    expect(await saved()).toEqual([]);
    await page.getByRole("button", { name: "Undo" }).click();
    await expect.poll(saved).toHaveLength(1);
  });

  test("the voice edit model waits for Local Cleanup Files, then downloads on a click", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    await page
      .getByRole("checkbox", { name: "Experimental Features" })
      .dispatchEvent("click");
    const needsLlama = page.getByText("Download Local Cleanup Files first");
    await expect(needsLlama).toBeVisible();
    await page.getByRole("button", { name: "Download (666 MB)" }).click();
    // The row below notices by itself.
    const button = page.getByRole("button", { name: "Download (1943 MB)" });
    await expect(button).toBeVisible();
    expect(
      await page.evaluate(() => (window as any).backend.voiceEditDownloads),
    ).toBe(0);
    await button.scrollIntoViewIfNeeded();
    await shot(page, "voice edit model");
    await button.click();
    // Both rows now say Installed.
    await expect(page.getByText("Installed", { exact: true })).toHaveCount(2);
    expect(
      await page.evaluate(() => (window as any).backend.voiceEditDownloads),
    ).toBe(1);

    // A download that was running when the page was opened: its end shows too.
    const downloading = (on: boolean) =>
      page.evaluate((on) => {
        const { backend } = window as any;
        backend.voiceEdit = {
          ...backend.voiceEdit,
          downloading: on,
          installed: !on,
        };
      }, on);
    await downloading(true);
    await goTo(page, "General");
    await goTo(page, "Advanced");
    await expect(page.getByText("Downloading… 0%")).toBeVisible();
    await downloading(false);
    await expect(page.getByText("Installed", { exact: true })).toHaveCount(2);
  });

  test("history search and recording lengths", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Dictation");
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
    await page.getByRole("button", { name: "Show the original text" }).click();
    await expect(page.getByText(said)).toBeVisible();

    // Ctrl+F jumps to the search box.
    await page.getByText("Lunch moved to noon.", { exact: true }).click();
    await page.keyboard.press("Control+f");
    await expect(page.getByPlaceholder("Search dictations")).toBeFocused();

    await page.getByPlaceholder("Search dictations").fill("zebra");
    await expect(page.getByText("No dictations match “zebra”")).toBeVisible();
  });

  test("history is grouped by day", async ({ page }) => {
    await openApp(page);
    // In place before the page asks for them, so not a matter of who is first.
    await page.addInitScript(() => {
      const { history } = (window as any).backend;
      const now = Math.floor(Date.now() / 1000);
      history.forEach((e: any) => (e.timestamp = now));
      history[history.length - 1].timestamp = now - 86_400;
    });
    await page.reload();
    await goTo(page, "Dictation");
    await expect(page.getByRole("heading", { level: 3 })).toHaveText([
      "Today",
      "Yesterday",
    ]);
    await shot(page, "history by day");
  });

  test("the shortcut can need a double tap to stay on", async ({ page }) => {
    await openApp(page);
    await goTo(page, "General");
    const button = (name: string | RegExp) =>
      page.getByRole("button", { name });
    await button("Auto").first().click();
    await shot(page, "shortcut behavior");
    await button(/^Hold or double-tap/).click();
    await expect(button("Hold or double-tap")).toBeVisible();
    await expect
      .poll(() => page.evaluate(() => (window as any).backend.activation))
      .toBe("hold_or_double_tap");
  });

  test("spoken commands start with no keys, and get them on their page", async ({
    page,
  }) => {
    await openApp(page);
    // Asking "what can I say?" opens it.
    await expect(page.getByRole("navigation", { name: "Pages" })).toBeVisible();
    await expect
      .poll(() =>
        page.evaluate(() => (window as any).backend.listens("show-commands")),
      )
      .toBe(true);
    await page.evaluate(() => (window as any).backend.emit("show-commands"));
    await expect(
      page.getByRole("heading", { name: "Commands", exact: true }),
    ).toBeVisible();
    const button = (name: string) => page.getByRole("button", { name });
    await expect(button("Turn off")).toHaveCount(0);
    await shot(page, "commands without keys");

    await button("Use Alt + Shift + C").click();
    await expect(
      page.getByRole("img", { name: /Alt.*Shift.*C/ }),
    ).toBeVisible();
    await expect(
      page.getByText("Hold, say one command, let go."),
    ).toBeVisible();
    await shot(page, "commands with keys");

    // Escape leaves the keys as they were.
    await button("Change keys").click();
    await expect(page.getByText("Press the new keys")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(
      page.getByRole("img", { name: /Alt.*Shift.*C/ }),
    ).toBeVisible();

    await button("Turn off").click();
    await expect(button("Use Alt + Shift + C")).toBeVisible();
    await expect(page.getByText("Open Excel")).toBeVisible();
    await expect(page.getByText("Volume 30")).toBeVisible();

    // Off until the user wants it: the microphone stays open for it.
    const wake = page.getByRole("checkbox", { name: /Hey Bhoji/ });
    await expect(wake).not.toBeChecked();
    await wake.dispatchEvent("click");
    await expect(wake).toBeChecked();
    const notch = page.getByRole("checkbox", { name: /Music and timers/ });
    await expect(notch).toBeChecked();
    await notch.dispatchEvent("click");
    await expect(notch).not.toBeChecked();
    await shot(page, "commands wake phrase");

    // The folders files are looked for in.
    const folders = page
      .locator("div")
      .filter({ hasText: /^[CD]:\\[^ ]*Remove$/ });
    await expect(folders).toHaveCount(2);
    await button("Remove C:\\Users\\Me\\Downloads").click();
    await expect(folders).toHaveCount(1);
    await button("Remove C:\\Users\\Me\\Documents").click();
    await expect(page.getByText("Without a folder, no file")).toBeVisible();
    await page.evaluate(() => {
      (window as any).backend.picked = "D:\\Papers";
    });
    await button("Add a folder").click();
    await expect(folders).toHaveText([/^D:.Papers/]);
    await shot(page, "commands folders");

    // Timers are listed only while there are some.
    const timers = page.getByRole("heading", {
      name: "Timers and reminders",
      exact: true,
    });
    await expect(timers).toHaveCount(0);
    const endsAt = await page.evaluate(() => {
      const endsAt = Date.now() + 9.7 * 60_000;
      const backend = (window as any).backend;
      backend.timers = {
        running: [
          { ends_at: endsAt, length_ms: 600_000, text: null },
          {
            ends_at: new Date().setHours(36, 0, 0, 0),
            length_ms: 80_000_000,
            text: "Call the dentist",
          },
        ],
        ringing: {
          ends_at: Date.now() - 120_000,
          length_ms: 5_400_000,
          late_ms: 120_000,
          text: null,
        },
      };
      backend.emit("timers-changed");
      return endsAt;
    });
    await expect(timers).toBeVisible();
    await expect(page.getByText("10 minutes", { exact: true })).toBeVisible();
    await expect(page.getByText(/^9:[34]\d$/)).toBeVisible();
    await expect(page.getByText("1 hour 30 minutes")).toBeVisible();
    await expect(page.getByText(/Time was up 2 minutes before/)).toBeVisible();
    // A reminder says what and when; it has no clock.
    await expect(page.getByText("Call the dentist")).toBeVisible();
    await expect(page.getByText(/^Tomorrow, 12:00\sPM$/)).toBeVisible();
    await shot(page, "commands timers");
    await button("Cancel").first().click();
    await button("Stop").click();
    expect(await page.evaluate(() => (window as any).backend.barAsked)).toEqual(
      [`cancel timer ${endsAt}`, "stop the timer"],
    );
  });

  test("a list asked for by voice opens in Notes", async ({ page }) => {
    await openApp(page);
    await expect
      .poll(() =>
        page.evaluate(() => (window as any).backend.listens("show-note")),
      )
      .toBe(true);
    await page.evaluate(() => (window as any).backend.emit("show-note", 1));
    await expect(page.getByRole("textbox", { name: "Title" })).toBeVisible();
  });

  test("without the shortcut, as on a Mac, there is no Commands page", async ({
    page,
  }) => {
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.addInitScript(() => {
      delete (window as any).backend.settings.bindings.voice_command;
    });
    await page.goto("/");
    const pages = page.getByRole("navigation", { name: "Pages" });
    await expect(pages.getByRole("button", { name: "Notes" })).toBeVisible();
    await expect(pages.getByRole("button", { name: "Commands" })).toHaveCount(
      0,
    );
    await page.keyboard.press("Control+4");
    await expect(
      pages.getByRole("button", { name: "Dictionary" }),
    ).toHaveAttribute("aria-current", "page");
  });

  test("questions about the screen get their model, then their keys", async ({
    page,
  }) => {
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.goto("/");
    await page
      .getByRole("navigation", { name: "Pages" })
      .getByRole("button", { name: "Commands" })
      .click();
    const button = (name: string) => page.getByRole("button", { name });
    await expect(button("Use Alt + Shift + A")).toHaveCount(0);
    await button("Download (3100 MB)").click();
    await expect(page.getByText("Downloading… 50%")).toBeVisible();
    await page.evaluate(() => (window as any).backend.finishScreenModel());
    await button("Use Alt + Shift + A").click();
    await expect(
      page.getByRole("img", { name: /Alt.*Shift.*A/ }),
    ).toBeVisible();
    await button("Remove model").scrollIntoViewIfNeeded();
    await shot(page, "screen questions ready");
    await button("Remove model").click();
    await expect(button("Download (3100 MB)")).toBeVisible();
  });

  test("a box on the screen is asked about and answered beside it", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1000, height: 600 });
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.goto("/src/screen-ask/index.html");
    const backend = (name: string) =>
      page.evaluate((key) => (window as any).backend[key], name);
    const show = (view: unknown) =>
      page.evaluate((next) => {
        const { backend } = window as any;
        backend.screenView = next;
        backend.emit("screen-ask-changed");
      }, view);
    await expect(page.getByText("Draw a box around")).toBeVisible();

    // A click is not a box.
    await page.mouse.click(500, 300);
    expect(await backend("screenBox")).toBeUndefined();
    await expect(page.getByText("Draw a box around")).toBeVisible();

    await page.mouse.move(300, 250);
    await page.mouse.down();
    await page.mouse.move(100, 100);
    await shot(page, "screen question box");
    await page.mouse.up();
    expect(await backend("screenBox")).toEqual({
      x: 0.1,
      y: 100 / 600,
      width: 0.2,
      height: 0.25,
    });

    await show({ step: "listening" });
    await expect(page.getByText("Ask your question")).toBeVisible();
    await page.evaluate(() =>
      (window as any).backend.emit("screen-ask-level", 0.8),
    );
    await shot(page, "screen question listening");
    await show({ step: "thinking", question: "When is it due?" });
    await expect(page.getByText("When is it due?")).toBeVisible();
    await show({
      step: "answer",
      question: "When is it due?",
      answer: "On Friday, March 6.",
    });
    const answer = page.getByText("On Friday, March 6.");
    await expect(answer).toBeVisible();
    await shot(page, "screen question answer");
    // The app is told where the card is, right of the box.
    const card = await backend("screenCard");
    expect(card.x).toBeCloseTo(0.31, 2);
    expect(card.width).toBeCloseTo(0.34, 2);

    await page.getByRole("button", { name: "Copy" }).click();
    await expect(page.getByRole("button", { name: "Copied" })).toBeVisible();
    await page.getByRole("button", { name: "Ask again" }).click();
    await show({ step: "problem", problem: "nothing-heard" });
    await expect(page.getByText("I didn’t hear a question.")).toBeVisible();
    await page.getByRole("button", { name: "Close" }).click();
    expect(await backend("screenDone")).toEqual(["copy", "again", "close"]);
  });

  test("the step-by-step helper has its keys before its model", async ({
    page,
  }) => {
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.goto("/");
    await page
      .getByRole("navigation", { name: "Pages" })
      .getByRole("button", { name: "Commands" })
      .click();
    const use = page.getByRole("button", { name: "Use Alt + Shift + D" });
    await use.scrollIntoViewIfNeeded();
    await shot(page, "step helper ready");
    await use.click();
    await expect(
      page.getByRole("img", { name: /Alt.*Shift.*D/ }),
    ).toBeVisible();
    await page.getByRole("button", { name: "Download (3000 MB)" }).click();
    await expect(
      page.getByRole("button", { name: "Remove model" }),
    ).toBeVisible();
  });

  test("the helper shows each step, asks first and lists what it did", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1000, height: 600 });
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.goto("/src/step-helper/index.html");
    const backend = (name: string) =>
      page.evaluate((key) => (window as any).backend[key], name);
    const step = (kind: string, name: string, more = {}) => ({
      kind,
      name,
      text: "",
      over: "",
      asked: false,
      ...more,
    });
    const typed = step("write", "Title", { text: "lunch with Sam" });
    const save = step("press", "Save", { asked: true });
    const show = (stage: object, more = {}) =>
      page.evaluate(
        (next) => {
          const { backend } = window as any;
          backend.helperView = next;
          backend.emit("step-helper-changed");
        },
        {
          stage,
          request: "Add lunch with Sam",
          steps: [] as object[],
          place: { x: 0.1, y: 0.1, width: 0.6, height: 0.8 },
          frame: null,
          can_put_back: false,
          names: [],
          ...more,
        },
      );
    const button = (name: string) =>
      page.getByRole("button", { name, exact: true });

    await show({ stage: "listening" }, { request: "" });
    await expect(page.getByText("Say what to do in this window")).toBeVisible();
    await show({ stage: "thinking" });
    await expect(page.getByText("Add lunch with Sam")).toBeVisible();
    await shot(page, "step helper thinking");

    const frame = { x: 0.15, y: 0.3, width: 0.3, height: 0.06 };
    await show({ stage: "doing", step: typed }, { frame });
    await expect(page.getByText("Step 1")).toBeVisible();
    await expect(page.getByText("Typing “lunch with Sam”")).toBeVisible();
    await shot(page, "step helper doing");
    // At the bottom of the window it works in, in its middle.
    const card = await backend("helperCard");
    expect(card.x + card.width / 2).toBeCloseTo(0.4, 2);
    expect(card.y + card.height).toBeCloseTo(0.9 - 20 / 600, 2);

    await show(
      { stage: "asking", step: save },
      { steps: [typed], frame: { x: 0.35, y: 0.8, width: 0.1, height: 0.05 } },
    );
    await expect(page.getByText("Press “Save”?")).toBeVisible();
    await shot(page, "step helper asking");
    // It does not hide the button it asks about.
    const above = await backend("helperCard");
    expect(above.y + above.height).toBeLessThan(0.8);
    await button("Press Save").click();

    const over = step("write", "Place", {
      text: "Cafe",
      over: "Office",
      asked: true,
    });
    await show({ stage: "asking", step: over }, { steps: [typed] });
    await expect(page.getByText("It replaces “Office”.")).toBeVisible();
    await button("Stop").click();

    await show(
      { stage: "finished", end: "as-far-as-i-got" },
      { steps: [typed, over, save] },
    );
    await expect(page.getByText("This is as far as I got.")).toBeVisible();
    await expect(page.getByRole("listitem")).toHaveText([
      "Typed “lunch with Sam”",
      "Typed “Cafe”, after you said yes",
      "Pressed “Save”, after you said yes",
    ]);
    await shot(page, "step helper finished");
    await expect(button("Put it back")).toHaveCount(0);
    await button("Close").click();

    const slid = step("slide", "Text size", { text: "18" });
    await show(
      { stage: "finished", end: "as-far-as-i-got" },
      { steps: [typed, slid], can_put_back: true, names: ["Title"] },
    );
    await expect(page.getByRole("listitem").last()).toHaveText(
      "Moved “Text size” to 18",
    );
    await expect(page.getByText("Here I can use")).toHaveCount(0);
    await shot(page, "step helper put back");
    await button("Put it back").click();
    await show(
      { stage: "finished", end: "nothing-found" },
      { names: ["Title", "Place", "All day", "Save"] },
    );
    await expect(
      page.getByText("Here I can use: Title, Place, All day, Save."),
    ).toBeVisible();
    await shot(page, "step helper names");
    await button("Say more").click();
    await show({ stage: "finished", end: "off-limits" });
    await expect(button("Close")).toBeVisible();
    await expect(button("Say more")).toHaveCount(0);
    expect(await backend("helperDone")).toEqual([
      true,
      "close",
      "close",
      "put back",
      "more",
    ]);
  });

  test("the small overlay shows how long it has recorded", async ({ page }) => {
    await page.clock.install();
    await page.setViewportSize({ width: 256, height: 46 });
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.goto("/src/overlay/index.html");
    const emit = (event: string, payload?: unknown) =>
      page.evaluate(
        ([name, value]) => (window as any).backend.emit(name, value),
        [event, payload] as const,
      );
    await expect
      .poll(() =>
        page.evaluate(() => (window as any).backend.listens("mic-level")),
      )
      .toBe(true);
    await emit("show-overlay", "recording");
    await expect(page.getByLabel("cancel")).toBeVisible();
    await emit("recording-ready");
    await emit("mic-level", Array(16).fill(0.4));
    await page.clock.runFor(29_000);
    await expect(page.getByText(/^0:(29|3\d)$/)).toBeVisible();
    await shot(page, "overlay time");
    // The next recording starts from nothing.
    await emit("show-overlay", "recording");
    await expect(page.getByText("0:00", { exact: true })).toBeVisible();
  });

  // The bar's own page, in its own small window.
  const openBar = async (page: Page, width: number, height: number) => {
    await page.setViewportSize({ width, height });
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.goto("/src/overlay/index.html");
    const asked = () =>
      page.evaluate(() => (window as any).backend.barAsked as string[]);
    await expect.poll(asked).toContain("ready");
    return {
      asked,
      show: (state: string) =>
        page.evaluate(
          (value) => (window as any).backend.emit("show-overlay", value),
          state,
        ),
    };
  };

  test("the bar says how a spoken command went", async ({ page }) => {
    const bar = await openBar(page, 340, 50);
    const report = async (payload: unknown) => {
      await page.evaluate(
        (value) => (window as any).backend.emit("command-report", value),
        payload,
      );
      await bar.show("command");
    };
    await report({ kind: "volume", percent: 30 });
    await expect(page.getByRole("status")).toContainText("Volume 30%");
    await shot(page, "command done");
    await report({ kind: "nothing-playing" });
    await expect(page.getByRole("alert")).toContainText("Nothing is playing");
    await report({ kind: "not-understood", heard: "Open the window." });
    await expect(page.getByRole("alert")).toContainText(
      "Heard “Open the window.”",
    );
    await shot(page, "command not understood");
    await report({ kind: "opening", name: "Excel" });
    await expect(page.getByRole("status")).toContainText("Opening Excel");
    // A long sentence is cut off, not spilled over the edge.
    await report({
      kind: "not-understood",
      heard: "I said something much longer than any command could ever be",
    });
    await expect(page.getByRole("alert")).toContainText("much longer");
    const card = await page.getByRole("alert").boundingBox();
    expect(card!.width).toBeLessThanOrEqual(340);
    expect(card!.x).toBeGreaterThanOrEqual(0);
    await shot(page, "command long");
    // The time comes first, so a long reminder never hides it.
    await report({
      kind: "reminder-set",
      name: "Call the dentist about the appointment on Thursday",
      at_ms: new Date().setHours(36, 0, 0, 0),
    });
    await expect(page.getByRole("status")).toContainText(
      /Tomorrow, 12:00\sPM: Call the dentist/,
    );
    await shot(page, "command reminder");
    await report({ kind: "the-time" });
    await expect(page.getByRole("status")).toContainText(
      /^✓?\d+:\d\d\s[AP]M, \w+day, \w+ \d+$/,
    );
    await shot(page, "command time");
    await report({ kind: "item-added", name: "Milk", list: "Shopping list" });
    await expect(page.getByRole("status")).toContainText(
      "Shopping list: Milk added",
    );
    await report({ kind: "needs-time" });
    await expect(page.getByRole("alert")).toContainText("Say when");
  });

  test("a command that fits several apps lets the user pick one", async ({
    page,
  }) => {
    const bar = await openBar(page, 340, 240);
    await page.evaluate(() =>
      (window as any).backend.emit("command-report", {
        kind: "choose",
        name: "outlook",
        apps: [
          { name: "Outlook (classic)" },
          { name: "Outlook (new)" },
          { name: "Outlook with a name that is far too long for the list" },
          { name: "Outlook 4" },
          { name: "Outlook 5" },
        ],
      }),
    );
    await bar.show("command-choice");
    const list = page.getByRole("dialog");
    await expect(list).toContainText("Which “outlook”?");
    // Five rows fit the window.
    const box = (await list.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(240);
    expect(box.x + box.width).toBeLessThanOrEqual(340);
    await shot(page, "command choice");
    await page.getByRole("button", { name: "Outlook (new)" }).click();
    await page.getByRole("button", { name: "Close" }).click();
    await expect.poll(bar.asked).toContain("choice 1");
    await expect.poll(bar.asked).toContain("choice null");

    // Files say where they are and how old, and a long name keeps that in view.
    const changed = new Date(2026, 7, 3, 12).getTime();
    await page.evaluate((changed) => {
      const file = (name: string, folder: string) => ({
        name,
        folder,
        changed,
      });
      (window as any).backend.emit("command-report", {
        kind: "choose-file",
        name: "resume",
        files: [
          file("Resume.pdf", "Documents"),
          file("Resume of everything done so far, final.docx", "Downloads"),
        ],
      });
    }, changed);
    await expect(list).toContainText("Which “resume”?");
    await expect(list).toContainText("Documents, Aug 3, 2026");
    const second = page.getByText("Downloads, Aug 3, 2026");
    const at = (await second.boundingBox())!;
    expect(at.x + at.width).toBeLessThanOrEqual(332);
    await shot(page, "command choice of files");
  });

  const setTimers = (page: Page, timers: unknown) =>
    page.evaluate((value) => {
      (window as any).backend.timers = value;
      (window as any).backend.emit("timers-changed");
    }, timers);

  test("a timer that ends waits on the bar for an answer", async ({ page }) => {
    const bar = await openBar(page, 340, 50);
    const ringing = {
      ends_at: Date.now(),
      length_ms: 600_000,
      late_ms: null,
      text: null,
    };
    await setTimers(page, { running: [], ringing });
    await bar.show("time-up");
    const card = page.getByRole("alert");
    await expect(card).toContainText("Time’s up: 10 minutes");
    await shot(page, "timer rings");
    await page.getByRole("button", { name: "+1 min" }).click();
    await page.getByRole("button", { name: "Stop" }).click();
    const asked = await bar.asked();
    expect(asked.slice(-2)).toEqual(["a little later", "stop the timer"]);
    // The longest words still leave both buttons inside the window.
    await setTimers(page, {
      running: [],
      ringing: { ...ringing, length_ms: 5_445_000, late_ms: 7_325_000 },
    });
    await expect(card).toContainText("late");
    const stop = page.getByRole("button", { name: "Stop" });
    await shot(page, "timer rings late");
    const box = await stop.boundingBox();
    expect(box!.x + box!.width).toBeLessThanOrEqual(340);
    // The usual ones fit whole.
    await setTimers(page, {
      running: [],
      ringing: { ...ringing, late_ms: 754_000 },
    });
    const words = card.getByText("10 min timer, 13 min late");
    await expect(words).toBeVisible();
    expect(
      await words.evaluate((text) => text.scrollWidth <= text.clientWidth),
    ).toBe(true);
  });

  test("a reminder that rings shows its words", async ({ page }) => {
    const bar = await openBar(page, 340, 156);
    const ends_at = new Date().setHours(15, 0, 0, 0);
    const ringing = { ends_at, length_ms: 600_000, late_ms: null };
    const text =
      "Call the dentist about Thursday, ask whether the x-ray from last year is still good, and find out where to park";
    await setTimers(page, { running: [], ringing: { ...ringing, text } });
    await bar.show("reminder-up");
    const card = page.getByRole("alert");
    await expect(card).toContainText(/Reminder, 3:00\sPM/);
    await expect(card).toContainText("Call the dentist about Thursday");
    await shot(page, "reminder rings");
    // Even the longest one fits the window with its buttons.
    await setTimers(page, {
      running: [],
      ringing: { ...ringing, late_ms: 7_325_000, text: `${text}. ${text}` },
    });
    await expect(card).toContainText("2 hr 2 min late");
    await shot(page, "reminder rings late");
    const box = (await card.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(156);
    expect(box.x + box.width).toBeLessThanOrEqual(340);
    // With the bar along the top edge, the words still come before the buttons.
    const stop = page.getByRole("button", { name: "Stop" });
    await page
      .locator(".ov-stage")
      .evaluate((stage) => stage.classList.add("top"));
    const above = (await card.getByText("Call the dentist").boundingBox())!;
    expect(above.y).toBeLessThan((await stop.boundingBox())!.y);
    await page.getByRole("button", { name: "+10 min" }).click();
    await stop.click();
    const asked = await bar.asked();
    expect(asked.slice(-2)).toEqual(["a little later", "stop the timer"]);

    // An alarm has no words, so it is as small as a timer.
    await page.setViewportSize({ width: 340, height: 50 });
    await setTimers(page, { running: [], ringing: { ...ringing, text: "" } });
    await bar.show("time-up");
    await expect(card).toContainText(/Alarm: 3:00\sPM/);
    await shot(page, "alarm rings");
  });

  test("the resting bar shows what is left of the next timer", async ({
    page,
  }) => {
    const bar = await openBar(page, 72, 22);
    // The notch shows it instead, unless it is off.
    await page.evaluate(async () => {
      const { backend, __TAURI_INTERNALS__: tauri } = window as any;
      await tauri.invoke("change_notch_setting", { enabled: false });
      backend.emit("settings-changed", {});
    });
    await setTimers(page, {
      running: [
        // A reminder comes first, but only a timer counts down here.
        { ends_at: Date.now() + 60_000, length_ms: 60_000, text: "Stretch" },
        { ends_at: Date.now() + 5_048_000, length_ms: 5_400_000, text: null },
        { ends_at: Date.now() + 9_000_000, length_ms: 9_000_000, text: null },
      ],
      ringing: null,
    });
    await bar.show("resting");
    const clock = page.getByText(/^1:24:0\d$/);
    await expect(clock).toBeVisible();
    const box = await clock.boundingBox();
    expect(box!.x).toBeGreaterThanOrEqual(0);
    expect(box!.x + box!.width).toBeLessThanOrEqual(72);
    expect(box!.y).toBeGreaterThanOrEqual(0);
    await shot(page, "bar with a timer");
    await setTimers(page, { running: [], ringing: null });
    await expect(clock).toHaveCount(0);
  });

  test("the notch shows music, timers and the to-do list", async ({ page }) => {
    await page.setViewportSize({ width: 380, height: 320 });
    await page.addInitScript(installBackend, { spoken: ["en"] });
    await page.goto("/src/notch/index.html");
    const backend = (name: string) =>
      page.evaluate((key) => (window as any).backend[key], name);
    const play = (playing: unknown) =>
      page.evaluate((value) => {
        const { backend } = window as any;
        backend.playing = value;
        backend.items = ["Buy milk", "Call the bank"];
        backend.emit("notch-changed");
      }, playing);
    const song = {
      title: "A Quiet Afternoon",
      artist: "The Made-Up Band",
      paused: false,
      can_next: true,
      can_previous: false,
    };
    const timer = { ends_at: Date.now() + 754_000, length_ms: 900_000 };
    // Nothing to show, so no window.
    await expect
      .poll(() => backend("notchSize"))
      .toEqual({
        width: 0,
        height: 0,
      });
    await play(song);
    await setTimers(page, {
      running: [
        { ...timer, text: null },
        { ...timer, ends_at: Date.now() + 9_000_000, text: "Water the plants" },
      ],
      ringing: null,
    });
    await expect(page.getByText(song.title)).toBeVisible();
    await expect(page.getByText(/^12:3\d$/)).toBeVisible();
    await expect(page.getByText("Water the plants")).toHaveCount(0);
    await shot(page, "notch small");
    // Clicks beside the tab reach the app below it.
    const small = await backend("notchSize");
    expect(small.height).toBeLessThanOrEqual(30);

    await page.getByText(song.title).hover();
    await expect(page.getByText(song.artist)).toBeVisible();
    await expect(page.getByText("Water the plants")).toBeVisible();
    await expect(page.getByRole("button", { name: "Previous" })).toBeDisabled();
    await page.getByRole("button", { name: "Pause" }).click();
    expect(await backend("barAsked")).toContain("pause");
    await shot(page, "notch open");
    expect((await backend("notchSize")).height).toBeGreaterThan(100);
    await page.getByRole("button", { name: "Done: Buy milk" }).click();
    await expect(page.getByText("Buy milk")).toHaveCount(0);
    await expect(page.getByText("Call the bank")).toBeVisible();
    await page.getByRole("button", { name: "Hide for 1 hour" }).click();
    expect(await backend("barAsked")).toContain("hide the notch");

    // The app says so when the page missed the mouse leaving.
    await page.evaluate(() => (window as any).backend.emit("notch-close"));
    await expect(page.getByText(song.artist)).toHaveCount(0);

    await setTimers(page, {
      running: [],
      ringing: { ...timer, late_ms: null, text: null },
    });
    await expect(page.getByRole("alert")).toContainText("Time’s up");
    await shot(page, "notch rings");
    await page.getByRole("button", { name: "Stop" }).click();
    expect(await backend("barAsked")).toContain("stop the timer");
    await setTimers(page, { running: [], ringing: null });
    await play(null);
    await expect
      .poll(() => backend("notchSize"))
      .toEqual({
        width: 0,
        height: 0,
      });
  });

  test("the resting bar dictates on a click and opens its menu", async ({
    page,
  }) => {
    const bar = await openBar(page, 256, 176);
    await bar.show("resting");
    const pill = page.getByRole("button", { name: "Click to dictate" });
    await expect(pill).toBeVisible();
    await shot(page, "bar resting");
    // Under the mouse it says what a click does, with the shortcut.
    await pill.hover();
    await expect(page.getByText("Ctrl + Space")).toBeVisible();
    await shot(page, "bar hint");
    await page.getByText("Click to dictate").click();
    await expect.poll(bar.asked).toContain("dictate");

    await page.getByText("Click to dictate").click({ button: "right" });
    await expect(page.getByRole("menuitem")).toHaveCount(5);
    await shot(page, "bar menu");
    await page.getByRole("menuitem", { name: "Hide for 1 hour" }).click();
    await expect.poll(bar.asked).toContain("hide_for_hour");
    await expect(page.getByRole("menuitem")).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).backend.barViews)).toEqual(
      ["hint", "menu", "small"],
    );
  });

  test("the resting bar shows that it listens, and stops it", async ({
    page,
  }) => {
    const bar = await openBar(page, 256, 208);
    const setWake = (on: boolean) =>
      page.evaluate((on) => {
        (window as any).backend.wake = { on, listening: on };
        (window as any).backend.emit("wake-changed", null);
      }, on);
    await bar.show("resting");
    const plain = page.getByRole("button", { name: "Click to dictate" });
    await expect(plain).toBeVisible();
    await setWake(true);
    const pill = page.getByRole("button", {
      name: /Listening for “Hey Bhoji”/,
    });
    await expect(pill).toBeVisible();
    await shot(page, "bar listens");
    await bar.show("command");
    await page.evaluate(() =>
      (window as any).backend.emit("command-report", { kind: "listening" }),
    );
    await expect(page.getByText("Listening for a command")).toBeVisible();
    await shot(page, "bar heard the phrase");
    await bar.show("resting");
    await pill.click({ button: "right" });
    await expect(page.getByRole("menuitem")).toHaveCount(6);
    await shot(page, "bar menu listens");
    await page.getByRole("menuitem", { name: "Stop listening" }).click();
    await expect.poll(bar.asked).toContain("stop_listening");
    await setWake(false);
    await expect(plain).toBeVisible();
  });

  test("the resting bar can be dragged, which is not a click", async ({
    page,
  }) => {
    const bar = await openBar(page, 256, 144);
    await bar.show("resting");
    const pill = page.getByRole("button", { name: "Click to dictate" });
    const box = (await pill.boundingBox())!;
    const [x, y] = [box.x + box.width / 2, box.y + box.height - 8];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x - 40, y - 30, { steps: 4 });
    await expect.poll(bar.asked).toContain("dragged");
    await page.mouse.up();
    await expect.poll(bar.asked).toContain("dropped");
    expect(await bar.asked()).not.toContain("dictate");
    // A shaky click is still a click.
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + 2, y);
    await page.mouse.up();
    await expect.poll(bar.asked).toContain("dictate");
  });

  test("the microphone is chosen from the bar's menu", async ({ page }) => {
    const bar = await openBar(page, 320, 208);
    await bar.show("resting");
    await page
      .getByRole("button", { name: "Click to dictate" })
      .click({ button: "right" });
    await expect(page.getByRole("menuitem").last()).toHaveText(
      "MicrophoneDefault",
    );
    await page.getByRole("menuitem", { name: "Microphone" }).click();
    await expect(
      page.getByRole("menuitemradio", { name: "Default" }),
    ).toBeChecked();
    await shot(page, "bar microphones");
    await page.getByRole("menuitemradio", { name: "Headset" }).click();
    await expect(page.getByRole("menuitemradio")).toHaveCount(0);
    await expect
      .poll(() =>
        page.evaluate(
          () => (window as any).backend.settings.selected_microphone,
        ),
      )
      .toBe("Headset");
  });

  test("a list of microphones that comes late stays closed", async ({
    page,
  }) => {
    const bar = await openBar(page, 320, 208);
    await bar.show("resting");
    await page.evaluate(`(() => {
      const tauri = window.__TAURI_INTERNALS__;
      const invoke = tauri.invoke;
      tauri.invoke = async (name, ...rest) => {
        if (name === "get_available_microphones") {
          window.asksForMicrophones = true;
          await new Promise((go) => (window.listMicrophones = go));
        }
        return invoke(name, ...rest);
      };
    })()`);
    await page
      .getByRole("button", { name: "Click to dictate" })
      .click({ button: "right" });
    await page.getByRole("menuitem", { name: "Microphone" }).click();
    await page.waitForFunction(() => (window as any).asksForMicrophones);
    // The mouse leaves before Windows has made the list.
    await page.evaluate(() =>
      (window as any).backend.emit("bar-close", undefined),
    );
    await expect(page.getByRole("menu")).toHaveCount(0);
    await page.evaluate(() => (window as any).listMicrophones());
    await page.waitForTimeout(300);
    await expect(page.getByRole("menu")).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).backend.barViews)).toEqual(
      ["menu", "small"],
    );
  });

  test("keys too long for the bar's hint are left out", async ({ page }) => {
    const bar = await openBar(page, 256, 50);
    await page.evaluate(() => {
      (window as any).backend.settings.bindings.transcribe.current_binding =
        "ctrl+alt+shift+scrolllock";
    });
    await bar.show("resting");
    const pill = page.getByRole("button", { name: "Click to dictate" });
    await pill.hover();
    const keys = page.locator(".rtalk kbd");
    await expect(keys).toHaveCount(1);
    const label = (await page.locator(".rtalk span").boundingBox())!;
    const row = (await page.locator(".rhint").boundingBox())!;
    expect((await keys.boundingBox())!.y).toBeGreaterThan(
      row.y + row.height - 4,
    );
    expect(label.y).toBeLessThan(row.y + 4);
    await shot(page, "bar long keys");
  });

  test("a dictation is checked and changed before it is pasted", async ({
    page,
  }) => {
    const bar = await openBar(page, 400, 190);
    const show = async (text: string) => {
      await page.evaluate(
        (value) => (window as any).backend.emit("review-text", value),
        text,
      );
      await bar.show("review");
    };
    await show("See you at quarter to two.");
    const text = page.getByRole("textbox", { name: "Your dictation" });
    await expect(text).toBeFocused();
    await expect(text).toHaveValue("See you at quarter to two.");
    await shot(page, "bar review");
    await page.keyboard.press("Shift+Enter");
    await page.keyboard.type("Bring the slides.");
    // Kept as it is typed, in case a new dictation takes the bar.
    await expect
      .poll(bar.asked)
      .toContain("draft: See you at quarter to two.\nBring the slides.");
    await page.keyboard.press("Enter");
    await expect
      .poll(bar.asked)
      .toContain("answer: See you at quarter to two.\nBring the slides.");
    // The next one starts from its own text; Escape leaves it.
    await show("Never mind.");
    await expect(text).toHaveValue("Never mind.");
    await page.keyboard.press("Escape");
    await expect.poll(bar.asked).toContain("answer: null");
  });

  test("the bar's place and the check before pasting are settings", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    const setting = (name: string) =>
      page.evaluate((key) => (window as any).backend.settings[key], name);
    await page.getByRole("button", { name: "Middle" }).click();
    await page.getByRole("button", { name: "Right", exact: true }).click();
    await expect.poll(() => setting("bar_along")).toBe(1);
    await page
      .getByRole("checkbox", { name: "Check Before Pasting" })
      .click({ force: true });
    await expect.poll(() => setting("review_before_paste")).toBe(true);
    await shot(page, "bar place setting");
  });

  test("the resting bar closes when the mouse has left", async ({ page }) => {
    const bar = await openBar(page, 256, 144);
    await bar.show("resting");
    await page
      .getByRole("button", { name: "Click to dictate" })
      .click({ button: "right" });
    await expect(page.getByRole("menu")).toBeVisible();
    await page.evaluate(() =>
      (window as any).backend.emit("bar-close", undefined),
    );
    await expect(page.getByRole("menu")).toHaveCount(0);
  });

  test("a dictation is finished, or cancelled and taken back, on the bar", async ({
    page,
  }) => {
    const bar = await openBar(page, 256, 50);
    await bar.show("recording");
    await page.getByRole("button", { name: "Finish" }).click();
    await expect.poll(bar.asked).toContain("finish");
    await page.getByLabel("cancel").click();
    await expect.poll(bar.asked).toContain("cancel");
    await bar.show("cancelled");
    await expect(page.getByRole("status")).toContainText("Cancelled");
    await shot(page, "bar cancelled");
    await page.getByRole("button", { name: "Undo" }).click();
    await expect.poll(bar.asked).toContain("undo");
  });

  test("the bar can go away between dictations", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    const kept = page.getByRole("checkbox", { name: "Keep the bar on screen" });
    await expect(kept).toBeChecked();
    await kept.click({ force: true });
    await expect
      .poll(() =>
        page.evaluate(() => (window as any).backend.settings.resting_bar),
      )
      .toBe(false);
  });

  test("a second dictation shortcut starts without keys", async ({ page }) => {
    await openApp(page);
    await goTo(page, "General");
    await expect(page.getByText("Second Transcribe Shortcut")).toBeVisible();
    await expect(page.getByText("Not set", { exact: true })).toBeVisible();
    await shot(page, "second shortcut");
  });

  test("closing the window stops a playing recording", async ({ page }) => {
    await openApp(page);
    // There is no sound to play here, only the player's events.
    await page.evaluate(() => {
      for (const name of ["play", "pause"] as const) {
        HTMLMediaElement.prototype[name] = async function (
          this: HTMLMediaElement,
        ) {
          this.dispatchEvent(new Event(name));
        };
      }
    });
    await goTo(page, "Dictation");
    await page.getByRole("button", { name: "Play" }).first().click();
    const pause = page.getByRole("button", { name: "Pause" });
    await expect(pause).toHaveCount(1);
    await page.evaluate(() =>
      (window as any).backend.emit("main-window-closed", null),
    );
    await expect(pause).toHaveCount(0);
  });

  test("the shortcuts can be kept out of chosen apps", async ({ page }) => {
    await openApp(page);
    await goTo(page, "General");
    const stored = () =>
      page.evaluate(
        () => (window as any).backend.settings.shortcut_excluded_apps,
      );
    const apps = page.getByLabel("No shortcuts in these apps");
    await expect(apps).toHaveValue("");
    await apps.fill("C:\\Games\\Chess.exe, Racer, chess");
    await apps.press("Enter");
    await expect.poll(stored).toEqual(["chess", "racer"]);
    await expect(apps).toHaveValue("chess, racer");
    await apps.scrollIntoViewIfNeeded();
    await shot(page, "shortcut-apps");
    await apps.fill("");
    await apps.blur();
    await expect.poll(stored).toEqual([]);
  });

  test("several Custom Words can be added at once", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Dictionary");
    const box = page.getByPlaceholder("Words, comma-separated");
    await box.fill("Kubernetes, Redis; kubernetes");
    await box.press("Enter");
    await expect(
      page.getByText("Added 2 words; skipped 1 already there"),
    ).toBeVisible();
    await expect
      .poll(() =>
        page.evaluate(() => (window as any).backend.settings.custom_words),
      )
      .toEqual(["Kubernetes", "Redis"]);
    // A word already there, in another case, is refused.
    await box.fill("REDIS");
    await box.press("Enter");
    await expect(
      page.getByText("Already in Custom Words: REDIS"),
    ).toBeVisible();
  });

  test("names corrected in other apps are offered, never added alone", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Dictionary");
    const toggle = page.getByRole("checkbox", {
      name: "Suggest words I correct in other apps",
    });
    // Off until switched on.
    await expect(toggle).not.toBeChecked();
    await toggle.dispatchEvent("click");
    await expect(toggle).toBeChecked();

    // Names arrive while the window is open.
    await page.evaluate(() => {
      const { backend } = window as any;
      backend.settings.custom_words = ["Postgres"];
      backend.settings.suggested_words = [
        { word: "Redis", heard: "readies" },
        { word: "Kubernetes", heard: "cuba ernets" },
        { word: "postgres", heard: "post gress" },
      ];
      backend.emit("word-suggested", null);
    });
    await expect(page.getByLabel("2 words to look at")).toBeVisible();
    const waiting = page.getByRole("list", { name: "Words you corrected" });
    await expect(
      waiting.getByText("You changed “readies” to “Redis”."),
    ).toBeVisible();
    // One that is a Custom Word already is not offered.
    await expect(waiting.getByRole("listitem")).toHaveCount(2);
    await shot(page, "dictionary-suggested");
    const stored = () =>
      page.evaluate(() => {
        const s = (window as any).backend.settings;
        return [s.custom_words, s.dismissed_words ?? []];
      });
    expect(await stored()).toEqual([["Postgres"], []]);

    await waiting
      .getByRole("button", { name: "Add “Redis” to Custom Words" })
      .click();
    await expect.poll(stored).toEqual([["Postgres", "Redis"], []]);
    await waiting
      .getByRole("button", { name: "Don't suggest “Kubernetes” again" })
      .click();
    await expect.poll(stored).toEqual([["Postgres", "Redis"], ["Kubernetes"]]);
    await expect(waiting).toHaveCount(0);
    await expect(page.getByLabel(/words? to look at/)).toHaveCount(0);
  });

  test("names from the text box are used only when switched on", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Dictionary");
    const toggle = page.getByRole("checkbox", {
      name: "Spell names as in the box I'm typing in",
    });
    await expect(toggle).not.toBeChecked();
    await toggle.dispatchEvent("click");
    await expect(toggle).toBeChecked();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.box_names_enabled,
      ),
    ).toBe(true);
  });

  test("text highlighted in another app opens as a new snippet", async ({
    page,
  }) => {
    await openApp(page);
    await expect(page.getByLabel("Snippet cue")).toHaveCount(0);
    const highlight = (text: string) =>
      page.evaluate((text) => {
        const { backend } = window as any;
        backend.snippetDraft = text;
        backend.emit("snippet-draft", null);
      }, text);
    // From another page, then with Snippets already open.
    await highlight("Best,\nDana");
    await expect(page.getByLabel("Snippet text")).toHaveValue("Best,\nDana");
    await expect(page.getByLabel("Snippet cue")).toBeFocused();
    await shot(page, "snippet-draft");
    await highlight("12 Main Street");
    await expect(page.getByLabel("Snippet text")).toHaveValue("12 Main Street");
    await expect(page.getByLabel("Snippet cue")).toHaveValue("");
  });

  test("a very long file is transcribed only after a yes", async ({ page }) => {
    await openApp(page);
    await page.evaluate(() => {
      (window as any).backend.fileSeconds = {
        "C:\\talks\\short.mp3": 600,
        "C:\\talks\\unknown.mp3": undefined,
        "C:\\talks\\conference.mp3": 3 * 3600 + 25 * 60,
      };
    });
    await goTo(page, "Dictation");
    await page.getByRole("button", { name: "Transcribe File" }).click();
    const asked = () =>
      page.evaluate(() => {
        const { questions, transcribed } = (window as any).backend;
        return [questions, transcribed];
      });
    await expect
      .poll(asked)
      .toEqual([
        [expect.stringContaining("conference.mp3 is 3 h 25 min long.")],
        ["C:\\talks\\short.mp3", "C:\\talks\\unknown.mp3"],
      ]);
  });

  test("dictionary import reports what it added", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Dictionary");
    await expect(page.getByText("Add Highlighted Word")).toBeVisible();
    await expect(page.getByText("Alt + Shift + W")).toBeVisible();
    await page.getByRole("button", { name: "Import", exact: true }).click();
    await expect(
      page.getByText(
        "New from the file: words 0, rules 1, snippets 0, own apps and sites 1; skipped 2",
      ),
    ).toBeVisible();
    await page.getByRole("button", { name: "Export", exact: true }).click();
    await expect(page.getByText("Dictionary saved")).toBeVisible();
    // The imported app shows on the Style page under its kind.
    await goTo(page, "Style");
    await expect(
      page.getByRole("button", { name: "Remove notion" }),
    ).toBeVisible();
  });

  test("settings move through a file", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Advanced");
    await page.getByRole("button", { name: "Save to a file" }).click();
    await expect(page.getByText("Settings saved")).toBeVisible();
    const load = page.getByRole("button", { name: "Load from a file" });
    await load.click();
    await expect(
      page.getByText("Settings loaded. New entries: 3; skipped: 1"),
    ).toBeVisible();
    await shot(page, "settings-file");
    await load.click();
    await expect(
      page.getByText("This is not a Voice Workspace settings file"),
    ).toBeVisible();
  });

  test("selected words can be added to Custom Words", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Dictation");
    const text = page.getByText("Deploy the Kubernetes cluster tonight.", {
      exact: true,
    });
    await expect(text).toBeVisible();
    // Select "Kubernetes" in the entry, as a double-click would.
    await text.evaluate((p) => {
      const node = p.firstChild!;
      const start = node.textContent!.indexOf("Kubernetes");
      const range = document.createRange();
      range.setStart(node, start);
      range.setEnd(node, start + "Kubernetes".length);
      const selection = window.getSelection()!;
      selection.removeAllRanges();
      selection.addRange(range);
      p.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
    });
    await page
      .getByRole("button", { name: "Add “Kubernetes” to Custom Words" })
      .click();
    await expect
      .poll(() =>
        page.evaluate(() => (window as any).backend.settings.custom_words),
      )
      .toEqual(["Kubernetes"]);
  });

  test("Saved filter shows only starred entries", async ({ page }) => {
    await openApp(page);
    await goTo(page, "Dictation");
    await expect(page.getByText("Lunch moved to noon.")).toBeVisible();
    const saved = page.getByRole("button", { name: "Saved", exact: true });
    await saved.click();
    await expect(saved).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByText("Water the beans.")).toBeVisible();
    await expect(page.getByText("Lunch moved to noon.")).toHaveCount(0);
    await shot(page, "saved filter");

    // Export writes what the page shows: here only the saved entries.
    const exportButton = page.getByRole("button", {
      name: "Export",
      exact: true,
    });
    await exportButton.click();
    await expect(
      page.getByText(/^Saved \d+ entr(y|ies) to a Markdown file$/),
    ).toBeVisible();
    await saved.click();
    await expect(page.getByText("Lunch moved to noon.")).toBeVisible();
    await page.getByPlaceholder("Search dictations").fill("no such words");
    await expect(
      page.getByText("No dictations match “no such words”"),
    ).toBeVisible();
    await exportButton.click();
    await expect(
      page.getByText("Nothing to export: no entries match"),
    ).toBeVisible();
    await expect
      .poll(() => page.evaluate(() => (window as any).backend.exports))
      .toEqual([
        { search: null, savedOnly: true },
        { search: "no such words", savedOnly: false },
      ]);
  });

  test("an entry shows the app it went into, and search finds it", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Dictation");
    await expect(page.getByTitle("Dictated into Slack")).toBeVisible();
    await expect(page.getByTitle(/Dictated into/)).toHaveCount(1);
    await page.getByPlaceholder("Search dictations").fill("slack");
    await expect(page.getByText("Lunch moved to noon.")).toBeVisible();
    await expect(
      page.getByText("Deploy the Kubernetes cluster tonight."),
    ).toHaveCount(0);
    await shot(page, "app name");

    // The label sets the app's style kind from History.
    await page.getByRole("button", { name: "Slack: set its style" }).click();
    const dialog = page.getByRole("dialog", { name: "Style for Slack" });
    const kind = dialog.getByLabel("Slack counts as:");
    await expect(kind).toHaveValue("work");
    const save = dialog.getByRole("button", { name: "Save" });
    await expect(save).toBeDisabled();
    await expect(dialog.getByText(/Styles are off/)).toBeVisible();
    await kind.selectOption("personal");
    await shot(page, "app style dialog");
    await save.click();
    await expect(
      page.getByText("Slack is now in Personal messages"),
    ).toBeVisible();
    await expect(dialog).toHaveCount(0);
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.app_style_apps,
      ),
    ).toContainEqual({ name: "slack", kind: "personal" });
  });

  test("a deleted entry comes back with Undo, or goes for good", async ({
    page,
  }) => {
    await page.clock.install();
    await openApp(page);
    await goTo(page, "Dictation");
    const entries = page.locator("[data-entry]");
    const stored = () =>
      page.evaluate(() => (window as any).backend.history.length);
    await expect(entries.first()).toBeVisible();
    const before = await entries.count();
    const remove = () =>
      entries.first().getByRole("button", { name: "Delete entry" }).click();

    await remove();
    await expect(entries).toHaveCount(before - 1);
    expect(await stored()).toBe(before);
    await shot(page, "a deleted entry");
    await page.getByRole("button", { name: "Undo" }).click();
    await expect(entries).toHaveCount(before);
    await page.clock.runFor(20_000);
    expect(await stored()).toBe(before);

    await remove();
    await page.clock.runFor(9_000);
    await expect.poll(stored).toBe(before - 1);
    await expect(entries).toHaveCount(before - 1);

    // One that could not be deleted is shown again.
    await page.evaluate(() => ((window as any).backend.failDelete = true));
    await remove();
    await expect(entries).toHaveCount(before - 2);
    await page.clock.runFor(9_000);
    await expect(
      page.getByText("Failed to delete entry. Please try again."),
    ).toBeVisible();
    await expect(entries).toHaveCount(before - 1);
  });

  test("Delete shown deletes only what the search lists, after asking", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Dictation");
    await expect(page.getByText("Lunch moved to noon.")).toBeVisible();
    await page.getByPlaceholder("Search dictations").fill("kubernetes");
    await expect(page.getByText("Lunch moved to noon.")).toHaveCount(0);
    const deleteShown = page.getByRole("button", { name: "Delete shown" });

    // Cancelling keeps everything.
    await deleteShown.click();
    const dialog = page.getByRole("dialog", { name: "Delete 1 entry?" });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByText(/match the search and filter/)).toBeVisible();
    await shot(page, "delete shown");
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(
      page.getByText("Deploy the Kubernetes cluster tonight."),
    ).toBeVisible();

    // A matching dictation arriving while the dialog is open: nothing goes.
    await deleteShown.click();
    await page.evaluate(() => {
      const list = (window as any).backend.history;
      list.push({ ...list[0], id: 99, transcription_text: "kubernetes" });
    });
    await page
      .getByRole("dialog", { name: "Delete 1 entry?" })
      .getByRole("button", { name: "Delete", exact: true })
      .click();
    await expect(page.getByText(/The list changed/)).toBeVisible();
    await page.evaluate(() => {
      const list = (window as any).backend.history;
      list.splice(
        list.findIndex((e: { id: number }) => e.id === 99),
        1,
      );
    });

    await deleteShown.click();
    await page
      .getByRole("dialog", { name: "Delete 1 entry?" })
      .getByRole("button", { name: "Delete", exact: true })
      .click();
    await expect(page.getByText("Deleted 1 entry")).toBeVisible();
    await expect(
      page.getByText("Deploy the Kubernetes cluster tonight."),
    ).toHaveCount(0);
    await expect(deleteShown).toBeDisabled();
    await page.getByPlaceholder("Search dictations").fill("");
    await expect(page.getByText("Lunch moved to noon.")).toBeVisible();
  });

  test("editing an entry offers the fix as a Word Replacement", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Dictation");
    await page.getByTitle("Edit text").first().click();
    const box = page.getByLabel("Edit the text");
    await expect(box).toHaveValue("Deploy the Kubernetes cluster tonight.");
    await box.fill("Deploy the Kubernetes cluster at noon.");
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(
      page.getByText("Deploy the Kubernetes cluster at noon."),
    ).toBeVisible();
    // A one-word-for-two fix is offered; nothing is learned without a click.
    const offer = page.getByRole("button", {
      name: "Always write “at noon” for “tonight”",
    });
    await expect(offer).toBeVisible();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.word_replacements,
      ),
    ).toEqual([]);
    await shot(page, "learn from edit");
    await offer.click();
    await expect(offer).toHaveCount(0);
    await expect
      .poll(() =>
        page.evaluate(() => (window as any).backend.settings.word_replacements),
      )
      .toEqual([{ from: "tonight", to: "at noon" }]);
    // The text the app first wrote is still there, and can be put back.
    await page
      .getByRole("button", { name: "Show the original text" })
      .first()
      .click();
    await expect(
      page.getByText("Deploy the Kubernetes cluster tonight."),
    ).toBeVisible();
    await page
      .getByRole("button", { name: "Use the original text instead" })
      .click();
    await expect(
      page.getByText("Deploy the Kubernetes cluster at noon."),
    ).toHaveCount(0);
    await expect(
      page.getByText("Deploy the Kubernetes cluster tonight."),
    ).toBeVisible();
  });

  test("a name fixed in an entry is offered as a Custom Word", async ({
    page,
  }) => {
    await openApp(page);
    await goTo(page, "Dictation");
    await page.getByTitle("Edit text").first().click();
    await page
      .getByLabel("Edit the text")
      .fill("Deploy the Kubeflow cluster tonight.");
    await page.getByRole("button", { name: "Save", exact: true }).click();
    // Both the exact rule and the Custom Word are offered; neither is added
    // without a click.
    const word = page.getByRole("button", {
      name: "Add “Kubeflow” to Custom Words",
    });
    await expect(word).toBeVisible();
    await expect(
      page.getByRole("button", {
        name: "Always write “Kubeflow” for “Kubernetes”",
      }),
    ).toBeVisible();
    expect(
      await page.evaluate(
        () => (window as any).backend.settings.custom_words ?? [],
      ),
    ).toEqual([]);
    await word.click();
    await expect(word).toHaveCount(0);
    await expect
      .poll(() =>
        page.evaluate(() => (window as any).backend.settings.custom_words),
      )
      .toEqual(["Kubeflow"]);
  });

  test("Hindi option shows only for Hindi speakers", async ({ page }) => {
    await openApp(page);
    await goTo(page, "General");
    await expect(
      page.getByText("Use full-recording recognition"),
    ).toBeVisible();
    await expect(page.getByText("Hindi in Roman Hinglish")).toHaveCount(0);
  });

  test("Hindi option shows when Hindi is a preferred language", async ({
    page,
  }) => {
    await openApp(page, ["en", "hi"]);
    await goTo(page, "General");
    await expect(page.getByText("Hindi in Roman Hinglish")).toBeVisible();
  });
});
