//! Reads the text around the cursor through Windows UI Automation.

use super::{is_break, is_invisible, CursorText};
use std::sync::mpsc;
use std::time::Duration;
use windows::core::{Interface, BSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, IUIAutomationValuePattern, TextPatternRangeEndpoint_End as END,
    TextPatternRangeEndpoint_Start as START, TextUnit_Line, TextUnit_Word, UIA_TextPatternId,
    UIA_ValuePatternId,
};

/// The paste never waits longer than this for another app's answer.
const WAIT: Duration = Duration::from_millis(250);
const WORDS_BEFORE: i32 = 12;
const WORDS_AFTER: i32 = 3;
const MAX_CHARS: i32 = 400;
/// A box with more text than this is not read again after a paste.
const MAX_BOX_CHARS: i32 = 10_000;
/// How far above the focused element its text may be found: some editors
/// put focus on a part of the document that holds the text.
const MAX_PARENTS: usize = 5;

/// The text around the cursor in the focused box, or `None` when there is no
/// readable box, it is a password box or the app takes too long.
pub fn read() -> Option<CursorText> {
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("cursor-text".into())
        .spawn(move || {
            let _ = sender.send(read_focused());
        })
        .ok()?;
    receiver.recv_timeout(WAIT).ok().flatten()
}

struct Com;

impl Com {
    fn start() -> Option<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()? };
        Some(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

/// COM must be initialized on this thread.
unsafe fn focused_element() -> Option<(IUIAutomation, IUIAutomationElement)> {
    let automation: IUIAutomation =
        CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
    // So a hung app ends this thread too, not only the wait for it.
    if let Ok(limits) = automation.cast::<IUIAutomation2>() {
        let _ = limits.SetConnectionTimeout(WAIT.as_millis() as u32);
        let _ = limits.SetTransactionTimeout(WAIT.as_millis() as u32);
    }
    let focused = automation.GetFocusedElement().ok()?;
    Some((automation, focused))
}

fn read_focused() -> Option<CursorText> {
    let _com = Com::start()?;
    unsafe {
        let (automation, focused) = focused_element()?;
        read_element(&automation, &focused)
    }
}

/// Highlights `text` when it is what stands right before the cursor, together
/// with one space after it when `with_space`. On its own thread: COM ends with
/// it, and every question to the app gives up after `WAIT`.
pub fn select_before(text: &str, with_space: bool) -> bool {
    let text = text.to_string();
    std::thread::spawn(move || {
        let _com = Com::start()?;
        unsafe {
            let (automation, focused) = focused_element()?;
            select_in(&automation, &focused, &text, with_space)
        }
    })
    .join()
    .ok()
    .flatten()
    .is_some()
}

/// # Safety
/// COM must be initialized on this thread.
pub unsafe fn select_in(
    automation: &IUIAutomation,
    focused: &IUIAutomationElement,
    text: &str,
    with_space: bool,
) -> Option<()> {
    if focused.CurrentIsPassword().ok()?.as_bool() {
        return None;
    }
    let (pattern, own) = text_of(automation, focused)?;
    let cursor = pattern.GetSelection().ok()?.GetElement(0).ok()?;
    // Something is highlighted already, and the paste is meant for that.
    if cursor.CompareEndpoints(START, &cursor, END).ok()? != 0 {
        return None;
    }
    // Chromium reports a cursor at the very end as just past the box.
    let past_end = cursor.CompareEndpoints(START, &own, END).ok()? > 0;
    if !past_end {
        own.MoveEndpointByRange(END, &cursor, START).ok()?;
    }
    let found = own.FindText(&BSTR::from(text), true, false).ok()?;
    if found.GetText(-1).ok()? != text {
        return None;
    }
    let gap = found.Clone().ok()?;
    gap.MoveEndpointByRange(END, &cursor, START).ok()?;
    gap.MoveEndpointByRange(START, &found, END).ok()?;
    let between = gap.GetText(MAX_CHARS).ok()?.to_string();
    let between = between.trim_matches(|c| is_invisible(c) || c == '\u{fffc}');
    let space = matches!(between, " " | "\u{a0}");
    if !(between.is_empty() || space || (past_end && is_blank(&gap)?)) {
        return None;
    }
    if space && with_space {
        found.MoveEndpointByRange(END, &cursor, START).ok()?;
    }
    found.Select().ok()?;
    // The app must agree before anything is pasted over it.
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(20));
        let now = pattern.GetSelection().ok()?.GetElement(0).ok()?;
        if now.GetText(-1).ok()?.to_string().trim() == text {
            return Some(());
        }
    }
    let _ = cursor.Select();
    None
}

/// One box, kept to read it again later even when it is no longer focused.
/// Stays on the thread that made it.
pub struct HeldBox {
    // Dropped in this order: COM ends last.
    element: IUIAutomationElement,
    automation: IUIAutomation,
    _com: Com,
}

impl HeldBox {
    /// The box that has the focus now.
    pub fn focused() -> Option<Self> {
        let com = Com::start()?;
        let (automation, element) = unsafe { focused_element()? };
        Some(Self {
            element,
            automation,
            _com: com,
        })
    }

    /// All of its text, or `None` when the box is gone, is a password box or
    /// holds too much.
    pub fn text(&self) -> Option<String> {
        unsafe { box_text(&self.automation, &self.element) }
    }

    /// Its text, cut at the end when there is much of it. `None` like
    /// [`Self::text`].
    pub fn start_text(&self) -> Option<String> {
        unsafe { box_start(&self.automation, &self.element) }.map(|(text, _)| text)
    }
}

/// # Safety
/// COM must be initialized on this thread.
pub unsafe fn box_text(
    automation: &IUIAutomation,
    element: &IUIAutomationElement,
) -> Option<String> {
    box_start(automation, element).and_then(|(text, whole)| whole.then_some(text))
}

/// The box's first `MAX_BOX_CHARS` characters and whether that is all.
unsafe fn box_start(
    automation: &IUIAutomation,
    element: &IUIAutomationElement,
) -> Option<(String, bool)> {
    if element.CurrentIsPassword().ok()?.as_bool() {
        return None;
    }
    let (_, own) = text_of(automation, element)?;
    let text = own.GetText(MAX_BOX_CHARS + 1).ok()?;
    Some((text.to_string(), text.len() <= MAX_BOX_CHARS as usize))
}

/// # Safety
/// COM must be initialized on this thread.
pub unsafe fn read_element(
    automation: &IUIAutomation,
    focused: &IUIAutomationElement,
) -> Option<CursorText> {
    // Not knowing counts as a password box.
    if focused.CurrentIsPassword().ok()?.as_bool() {
        return None;
    }
    // An empty box can still show its placeholder as text.
    if let Ok(value) = focused.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
    {
        if value.CurrentValue().is_ok_and(|value| value.is_empty()) {
            return None;
        }
    }
    let (pattern, own) = text_of(automation, focused)?;
    let selections = pattern.GetSelection().ok()?;
    if selections.Length().ok()? < 1 {
        return None;
    }
    let selection = selections.GetElement(0).ok()?;
    // A cursor outside the focused box says nothing about the paste. Chromium
    // reports one at the very end as just past the box, so only text between
    // the two counts as outside.
    if selection.CompareEndpoints(START, &own, START).ok()? < 0 {
        return None;
    }
    if selection.CompareEndpoints(START, &own, END).ok()? > 0 {
        let gap = selection.Clone().ok()?;
        gap.MoveEndpointByRange(END, &selection, START).ok()?;
        gap.MoveEndpointByRange(START, &own, END).ok()?;
        if !is_blank(&gap)? {
            return None;
        }
    }

    // Chromium puts a cursor on an empty line, and one before a CSS
    // placeholder, at the end of the text before it; only the cursor's own
    // line shows that it is blank.
    let line = selection.Clone().ok()?;
    line.MoveEndpointByRange(END, &selection, START).ok()?;
    line.ExpandToEnclosingUnit(TextUnit_Line).ok()?;
    if is_blank(&line)? {
        return None;
    }

    let before = selection.Clone().ok()?;
    before.MoveEndpointByRange(END, &selection, START).ok()?;
    before
        .MoveEndpointByUnit(START, TextUnit_Word, -WORDS_BEFORE)
        .ok()?;
    if before.CompareEndpoints(START, &own, START).ok()? < 0 {
        before.MoveEndpointByRange(START, &own, START).ok()?;
    }
    let after = selection.Clone().ok()?;
    after.MoveEndpointByRange(START, &selection, END).ok()?;
    after
        .MoveEndpointByUnit(END, TextUnit_Word, WORDS_AFTER)
        .ok()?;
    if after.CompareEndpoints(END, &own, END).ok()? > 0 {
        after.MoveEndpointByRange(END, &own, END).ok()?;
    }
    Some(CursorText {
        // Not cut short: a cut would drop the end, next to the cursor.
        before: before.GetText(-1).ok()?.to_string(),
        after: after.GetText(MAX_CHARS).ok()?.to_string(),
    })
}

/// The focused element's text and the part of it that is the element's own.
unsafe fn text_of(
    automation: &IUIAutomation,
    focused: &IUIAutomationElement,
) -> Option<(IUIAutomationTextPattern, IUIAutomationTextRange)> {
    let text_pattern = |element: &IUIAutomationElement| {
        element
            .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
            .ok()
    };
    if let Some(pattern) = text_pattern(focused) {
        let own = pattern.DocumentRange().ok()?;
        return Some((pattern, own));
    }
    let walker = automation.ControlViewWalker().ok()?;
    let mut element = focused.clone();
    for _ in 0..MAX_PARENTS {
        element = walker.GetParentElement(&element).ok()?;
        if let Some(pattern) = text_pattern(&element) {
            let own = pattern.RangeFromChild(focused).ok()?;
            return Some((pattern, own));
        }
    }
    None
}

unsafe fn is_blank(range: &IUIAutomationTextRange) -> Option<bool> {
    let text = range.GetText(MAX_CHARS).ok()?.to_string();
    Some(
        text.chars()
            .all(|c| c.is_whitespace() || is_break(c) || is_invisible(c) || c == '\u{fffc}'),
    )
}
