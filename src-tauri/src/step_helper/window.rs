//! The window in front as Windows' accessibility interface (UI Automation)
//! describes it: a list of controls that can be used by name. Nothing here
//! presses keys or moves the mouse, and nothing it reads is logged.

use super::rules::{same_words, Act, Control, Place, Role};
use super::steps::{Blocked, Seen, NOT_TAKEN};
use crate::screen_ask::Area;
use crate::target_window::TargetWindow;
use std::time::{Duration, Instant};
use windows::core::{Interface, BSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetClassNameW, GetWindowRect, GetWindowTextW, GA_ROOTOWNER,
};

/// A big page can take a moment; a hung app must not hold the helper.
const WAIT: Duration = Duration::from_secs(4);
/// More would not fit in what the model reads at once.
const MAX_CONTROLS: usize = 60;
pub const MAX_OPTIONS: usize = 20;
/// Of a list that was opened for it: every country, not every city.
const MAX_READ: usize = 300;
const MAX_CHARS: usize = 80;
/// A list that opens shows its options a moment later.
const OPENS_WITHIN: Duration = Duration::from_millis(600);
/// A box shows what was put into it a moment later, in a browser after 40 ms.
const TAKEN_WITHIN: Duration = Duration::from_millis(600);

/// These hold other programs' windows, so only the window itself and its own
/// dialogs count as the same program.
const SHARED_PROGRAMS: &[&str] = &["applicationframehost", "explorer"];
/// In a browser, and in apps made of a web page, only the page is used: never
/// the browser's own buttons, address bar or questions.
const PAGE_WINDOWS: &[&str] = &["Chrome_WidgetWin_1", "MozillaWindowClass"];

/// The app's window, held while the helper works in it. Stays on the thread
/// that made it.
pub struct Window {
    // Dropped in this order: COM ends last.
    found: Vec<IUIAutomationElement>,
    scrolls: Option<IUIAutomationElement>,
    /// The boxes the helper wrote into.
    written: Vec<IUIAutomationElement>,
    cache: IUIAutomationCacheRequest,
    automation: IUIAutomation,
    _com: Com,
    started_in: TargetWindow,
    program: String,
}

struct Com;

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

impl Window {
    pub fn new(started_in: TargetWindow) -> windows::core::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let com = Com;
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(limits) = automation.cast::<IUIAutomation2>() {
                let _ = limits.SetConnectionTimeout(WAIT.as_millis() as u32);
                let _ = limits.SetTransactionTimeout(WAIT.as_millis() as u32);
            }
            let cache = automation.CreateCacheRequest()?;
            for property in [
                UIA_NamePropertyId,
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsValuePatternAvailablePropertyId,
                UIA_ValueIsReadOnlyPropertyId,
                UIA_IsTogglePatternAvailablePropertyId,
                UIA_ToggleToggleStatePropertyId,
                UIA_SelectionItemIsSelectedPropertyId,
            ] {
                cache.AddProperty(property)?;
            }
            Ok(Self {
                found: Vec::new(),
                scrolls: None,
                written: Vec::new(),
                cache,
                automation,
                _com: com,
                started_in,
                program: program_of(started_in.process()),
            })
        }
    }

    /// The window in front while it is still this program's.
    fn in_front(&self) -> Result<HWND, Blocked> {
        let front = TargetWindow::front().ok_or(Blocked::OtherWindow)?;
        let own_dialog =
            unsafe { GetAncestor(front.handle(), GA_ROOTOWNER) } == self.started_in.handle();
        let same_program = front.process() == self.started_in.process()
            && !SHARED_PROGRAMS.contains(&self.program.to_lowercase().as_str());
        if front.handle() == self.started_in.handle() || own_dialog || same_program {
            Ok(front.handle())
        } else {
            Err(Blocked::OtherWindow)
        }
    }

    /// What can be used in it now.
    pub fn look(&mut self) -> Result<Seen, Blocked> {
        self.found.clear();
        self.scrolls = None;
        let window = self.in_front()?;
        if self.started_in.process() == std::process::id()
            || crate::target_window::front_blocks_input()
        {
            return Err(Blocked::OffLimits);
        }
        unsafe { self.read(window) }
    }

    unsafe fn read(&mut self, window: HWND) -> Result<Seen, Blocked> {
        let nothing = |_| Blocked::NothingToUse;
        let is = |property, value: bool| {
            self.automation
                .CreatePropertyCondition(property, &VARIANT::from(value))
        };
        let whole = self.automation.ElementFromHandle(window).map_err(nothing)?;
        // Not knowing counts as a password box.
        let password = is(UIA_IsPasswordPropertyId, true).map_err(nothing)?;
        match whole.FindFirst(TreeScope_Descendants, &password) {
            Ok(_) => return Err(Blocked::OffLimits),
            // Finding nothing is a null element, which has no code of its own.
            Err(error) if error.code().is_err() => return Err(Blocked::NothingToUse),
            Err(_) => {}
        }
        let visible = is(UIA_IsOffscreenPropertyId, false).map_err(nothing)?;
        let root = if PAGE_WINDOWS.contains(&class_of(window).as_str()) {
            let document = self.of_type(UIA_DocumentControlTypeId).map_err(nothing)?;
            let document = self
                .automation
                .CreateAndCondition(&document, &visible)
                .map_err(nothing)?;
            whole
                .FindFirst(TreeScope_Descendants, &document)
                .map_err(nothing)?
        } else {
            whole
        };
        let usable = self.usable(&visible).map_err(nothing)?;
        let elements = root
            .FindAllBuildCache(TreeScope_Descendants, &usable, &self.cache)
            .map_err(nothing)?;
        let mut controls = Vec::new();
        let mut dates = Vec::new();
        let mut list: Option<RECT> = None;
        for index in 0..elements.Length().unwrap_or(0) {
            let Ok(element) = elements.GetElement(index) else {
                continue;
            };
            // The arrow and the box inside a list or a slider are parts of it.
            let sides = element.CachedBoundingRectangle().unwrap_or_default();
            if list.is_some_and(|list| holds(list, sides)) {
                continue;
            }
            if let Some(date) = date_of(&element) {
                // The box itself comes just before its parts.
                if controls
                    .last()
                    .is_some_and(|one: &Control| one.role == Role::TextBox && one.name == date)
                {
                    controls.pop();
                    self.found.pop();
                }
                if !dates.contains(&date) {
                    dates.push(date);
                }
                continue;
            }
            let Some(control) = self.describe(&element) else {
                continue;
            };
            // "Show date picker Start date", which comes after the parts.
            let opens = |date: &String| {
                control
                    .name
                    .strip_suffix(date.as_str())
                    .is_some_and(|start| start.ends_with("picker "))
            };
            if control.role == Role::Button && dates.iter().any(opens) {
                continue;
            }
            #[allow(non_upper_case_globals)]
            if matches!(
                element.CachedControlType(),
                Ok(UIA_ComboBoxControlTypeId | UIA_SliderControlTypeId | UIA_SpinnerControlTypeId)
            ) {
                list = Some(sides);
            }
            controls.push(control);
            self.found.push(element);
            if controls.len() == MAX_CONTROLS {
                break;
            }
        }
        self.scrolls = self.scrollable(&root);
        if controls.is_empty() && self.scrolls.is_none() {
            return Err(Blocked::NothingToUse);
        }
        Ok(Seen {
            place: Place {
                program: self.program.clone(),
                title: title_of(window),
            },
            controls,
            dates,
            can_scroll: self.scrolls.is_some(),
        })
    }

    unsafe fn of_type(
        &self,
        control_type: UIA_CONTROLTYPE_ID,
    ) -> windows::core::Result<IUIAutomationCondition> {
        self.automation
            .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(control_type.0))
    }

    /// Enabled and visible controls of the kinds the helper knows.
    unsafe fn usable(
        &self,
        visible: &IUIAutomationCondition,
    ) -> windows::core::Result<IUIAutomationCondition> {
        let mut types = Vec::new();
        for control_type in [
            UIA_ButtonControlTypeId,
            UIA_SplitButtonControlTypeId,
            UIA_HyperlinkControlTypeId,
            UIA_MenuItemControlTypeId,
            UIA_TabItemControlTypeId,
            UIA_ListItemControlTypeId,
            UIA_TreeItemControlTypeId,
            UIA_DataItemControlTypeId,
            UIA_CheckBoxControlTypeId,
            UIA_RadioButtonControlTypeId,
            UIA_ComboBoxControlTypeId,
            UIA_SliderControlTypeId,
            UIA_SpinnerControlTypeId,
            UIA_EditControlTypeId,
            UIA_DocumentControlTypeId,
        ] {
            types.push(Some(self.of_type(control_type)?));
        }
        let types = self.automation.CreateOrConditionFromNativeArray(&types)?;
        let enabled = self
            .automation
            .CreatePropertyCondition(UIA_IsEnabledPropertyId, &VARIANT::from(true))?;
        let here = self.automation.CreateAndCondition(visible, &enabled)?;
        self.automation.CreateAndCondition(&types, &here)
    }

    unsafe fn describe(&self, element: &IUIAutomationElement) -> Option<Control> {
        let yes = |property| {
            element
                .GetCachedPropertyValue(property)
                .ok()
                .and_then(|value| bool::try_from(&value).ok())
                .unwrap_or(false)
        };
        let writable =
            yes(UIA_IsValuePatternAvailablePropertyId) && !yes(UIA_ValueIsReadOnlyPropertyId);
        let toggles = yes(UIA_IsTogglePatternAvailablePropertyId);
        let mut options = Vec::new();
        #[allow(non_upper_case_globals)]
        let role = match element.CachedControlType().ok()? {
            UIA_ButtonControlTypeId | UIA_CheckBoxControlTypeId if toggles => Role::Check,
            UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId => Role::Button,
            UIA_CheckBoxControlTypeId => Role::Check,
            UIA_HyperlinkControlTypeId => Role::Link,
            UIA_MenuItemControlTypeId => Role::MenuItem,
            UIA_TabItemControlTypeId => Role::Tab,
            UIA_RadioButtonControlTypeId => Role::Radio,
            UIA_ComboBoxControlTypeId => {
                options = self.options(element);
                if options.is_empty() && writable && self.has_text_box(element) {
                    Role::TextBox
                } else {
                    Role::List
                }
            }
            UIA_EditControlTypeId | UIA_DocumentControlTypeId | UIA_SpinnerControlTypeId
                if writable =>
            {
                Role::TextBox
            }
            UIA_SliderControlTypeId | UIA_SpinnerControlTypeId => slider(element)?,
            UIA_EditControlTypeId | UIA_DocumentControlTypeId => return None,
            _ => Role::Item,
        };
        let value = match role {
            Role::TextBox | Role::List => {
                pattern::<IUIAutomationValuePattern>(element, UIA_ValuePatternId)
                    .and_then(|value| value.CurrentValue().ok())
                    .map(|value| line(&value.to_string()))
                    .unwrap_or_default()
            }
            Role::Slider { .. } => place(element)?.to_string(),
            _ => String::new(),
        };
        let on = match role {
            Role::Check => element
                .GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId)
                .ok()
                .and_then(|state| i32::try_from(&state).ok())
                .is_some_and(|state| state == ToggleState_On.0),
            Role::Radio => yes(UIA_SelectionItemIsSelectedPropertyId),
            _ => false,
        };
        let name = line(&element.CachedName().ok()?.to_string());
        // Nobody could tell what it does. A box still says what it holds.
        if name.is_empty() && role != Role::TextBox {
            return None;
        }
        Some(Control {
            role,
            name,
            value,
            options,
            on,
            number: role == Role::TextBox
                && element.CachedControlType() == Ok(UIA_SpinnerControlTypeId),
        })
    }

    unsafe fn list_items(&self, list: &IUIAutomationElement) -> Vec<IUIAutomationElement> {
        let found = self
            .of_type(UIA_ListItemControlTypeId)
            .and_then(|items| list.FindAll(TreeScope_Descendants, &items));
        let Ok(found) = found else { return Vec::new() };
        (0..found.Length().unwrap_or(0))
            .filter_map(|index| found.GetElement(index).ok())
            .collect()
    }

    /// One of these can be typed into; another list is only picked from.
    unsafe fn has_text_box(&self, list: &IUIAutomationElement) -> bool {
        self.of_type(UIA_EditControlTypeId)
            .and_then(|boxes| list.FindFirst(TreeScope_Descendants, &boxes))
            .is_ok()
    }

    unsafe fn options(&self, list: &IUIAutomationElement) -> Vec<String> {
        names_of(&self.list_items(list), MAX_OPTIONS)
    }

    /// Opens a list that does not tell its options while it is closed, reads
    /// them all and closes it again. Nothing is picked.
    pub fn open_to_read(&self, index: usize) -> Vec<String> {
        let Some(list) = self.found.get(index) else {
            return Vec::new();
        };
        if self.in_front().is_err() {
            return Vec::new();
        }
        unsafe {
            let (opens, items) = self.opened(list);
            let names = names_of(&items, MAX_READ);
            if let Some(opens) = opens {
                let _ = opens.Collapse();
            }
            names
        }
    }

    /// The options of a list, once it is open. Some only have them then.
    unsafe fn opened(
        &self,
        list: &IUIAutomationElement,
    ) -> (
        Option<IUIAutomationExpandCollapsePattern>,
        Vec<IUIAutomationElement>,
    ) {
        let opens =
            pattern::<IUIAutomationExpandCollapsePattern>(list, UIA_ExpandCollapsePatternId);
        if let Some(opens) = &opens {
            let _ = opens.Expand();
        }
        let started = Instant::now();
        let mut items = self.list_items(list);
        while opens.is_some() && items.is_empty() && started.elapsed() < OPENS_WITHIN {
            std::thread::sleep(Duration::from_millis(50));
            items = self.list_items(list);
        }
        (opens, items)
    }

    /// The biggest part that can scroll further down.
    unsafe fn scrollable(&self, root: &IUIAutomationElement) -> Option<IUIAutomationElement> {
        let scrolls = self
            .automation
            .CreatePropertyCondition(
                UIA_ScrollVerticallyScrollablePropertyId,
                &VARIANT::from(true),
            )
            .ok()?;
        let found = root.FindAll(TreeScope_Subtree, &scrolls).ok()?;
        (0..found.Length().ok()?)
            .filter_map(|index| found.GetElement(index).ok())
            .filter(|element| {
                pattern::<IUIAutomationScrollPattern>(element, UIA_ScrollPatternId)
                    .and_then(|scroll| scroll.CurrentVerticalScrollPercent().ok())
                    .is_some_and(|percent| (0.0..99.0).contains(&percent))
            })
            .max_by_key(|element| {
                element.CurrentBoundingRectangle().map_or(0, |area| {
                    i64::from(area.right - area.left) * i64::from(area.bottom - area.top)
                })
            })
    }

    /// Where the control is on the screen, in physical pixels.
    pub fn area(&self, index: usize) -> Option<Area> {
        area(unsafe { self.found.get(index)?.CachedBoundingRectangle().ok()? })
    }

    /// Whether the text in it was put there by the helper.
    pub fn is_own_text(&self, index: usize) -> bool {
        let Some(element) = self.found.get(index) else {
            return false;
        };
        self.written.iter().any(|written| unsafe {
            self.automation
                .CompareElements(written, element)
                .is_ok_and(|same| same.as_bool())
        })
    }

    pub fn scroll(&self) -> Result<(), String> {
        self.in_front()
            .map_err(|_| "another window came to the front")?;
        unsafe {
            self.scrolls
                .as_ref()
                .and_then(|element| {
                    pattern::<IUIAutomationScrollPattern>(element, UIA_ScrollPatternId)
                })
                .ok_or("nothing scrolls")?
                .Scroll(ScrollAmount_NoAmount, ScrollAmount_LargeIncrement)
                .map_err(code)
        }
    }

    /// Uses the control, if it is still the one that was judged, and tells what
    /// puts it back; nothing does that for a press.
    pub fn act(
        &mut self,
        index: usize,
        control: &Control,
        act: &Act,
    ) -> Result<Option<Act>, String> {
        let element = self.found.get(index).ok_or("no such control")?.clone();
        self.in_front()
            .map_err(|_| "another window came to the front")?;
        unsafe {
            let now = element.BuildUpdatedCache(&self.cache).map_err(code)?;
            let same = self
                .describe(&now)
                .is_some_and(|now| now.role == control.role && now.name == control.name);
            if !same || !element.CurrentIsEnabled().map_err(code)?.as_bool() {
                return Err("it changed meanwhile".into());
            }
            match act {
                Act::Write(text) => {
                    if element.CurrentIsPassword().map_err(code)?.as_bool() {
                        return Err("a password box".into());
                    }
                    let value = pattern::<IUIAutomationValuePattern>(&element, UIA_ValuePatternId)
                        .ok_or("it takes no text")?;
                    // All of it: `control` has only its beginning.
                    let before = value.CurrentValue().map_err(code)?.to_string();
                    value.SetValue(&BSTR::from(text.as_str())).map_err(code)?;
                    let shown = taken(|| {
                        let now = value.CurrentValue();
                        now.is_ok_and(|now| {
                            now == text.as_str() || (now != before.as_str() && !now.is_empty())
                        })
                    });
                    if shown.is_err() {
                        // It may have thrown away what was there.
                        let _ = value.SetValue(&BSTR::from(before.as_str()));
                    }
                    shown?;
                    self.written.push(element);
                    Ok(Some(Act::Write(before)))
                }
                Act::Slide(to) => {
                    let before = place(&element).ok_or("it cannot be moved")?;
                    pattern::<IUIAutomationRangeValuePattern>(&element, UIA_RangeValuePatternId)
                        .ok_or("it cannot be moved")?
                        .SetValue(f64::from(*to))
                        .map_err(code)?;
                    taken(|| place(&element).is_some_and(|now| now != before || now == *to))?;
                    Ok(Some(Act::Slide(before)))
                }
                Act::Pick(option) => {
                    self.pick(&element, option)?;
                    let before = control.value.clone();
                    Ok((!before.is_empty()).then_some(Act::Pick(before)))
                }
                Act::Press => {
                    press(&element, control.role)?;
                    Ok((control.role == Role::Check).then_some(Act::Press))
                }
            }
        }
    }

    unsafe fn pick(&self, list: &IUIAutomationElement, option: &str) -> Result<(), String> {
        let (opens, items) = self.opened(list);
        if items.is_empty() && opens.is_none() {
            return pick_by_name(list, option);
        }
        // Only the words that were judged, never a longer option with them in it.
        // A list without it stays open, so the next look reads its options.
        items
            .iter()
            .find(|item| {
                item.CurrentName()
                    .is_ok_and(|name| same_words(&line(&name.to_string()), option))
            })
            .and_then(|item| {
                pattern::<IUIAutomationSelectionItemPattern>(item, UIA_SelectionItemPatternId)
            })
            .ok_or("no such option")?
            .Select()
            .map_err(code)?;
        if let Some(opens) = &opens {
            let _ = opens.Collapse();
        }
        Ok(())
    }
}

unsafe fn names_of(items: &[IUIAutomationElement], most: usize) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| item.CurrentName().ok())
        .map(|name| line(&name.to_string()))
        .filter(|name| !name.is_empty())
        .take(most)
        .collect()
}

/// Older lists can neither be opened nor tell their options, but take the name of
/// one. One that takes something else gets back what it had.
unsafe fn pick_by_name(list: &IUIAutomationElement, option: &str) -> Result<(), String> {
    let list = pattern::<IUIAutomationValuePattern>(list, UIA_ValuePatternId)
        .ok_or("it cannot be used this way")?;
    let before = list.CurrentValue().map_err(code)?;
    list.SetValue(&BSTR::from(option)).map_err(code)?;
    let now = list.CurrentValue().map_err(code)?;
    if same_words(&now.to_string(), option) {
        return Ok(());
    }
    if now != before {
        let _ = list.SetValue(&before);
    }
    Err("no such option".into())
}

/// Waits until a box or slider shows what it was given: some say yes and stay as
/// they were.
fn taken(shows: impl Fn() -> bool) -> Result<(), String> {
    let until = Instant::now() + TAKEN_WITHIN;
    while !shows() {
        if Instant::now() > until {
            return Err(NOT_TAKEN.into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

/// The parts of a date or time box of a web page, called "Month Start date".
const DATE_PARTS: &[&str] = &[
    "Day", "Week", "Month", "Year", "Hours", "Minutes", "Seconds", "AM/PM",
];

/// The box's name, when this is one of its parts. Browsers say yes to a date
/// for the box or its parts, and change nothing.
unsafe fn date_of(element: &IUIAutomationElement) -> Option<String> {
    if element.CachedControlType() != Ok(UIA_SpinnerControlTypeId) {
        return None;
    }
    let name = element.CachedName().ok()?.to_string();
    let (part, name) = name.split_once(' ')?;
    // A number box called "Day rate" can be moved by a step, a part cannot.
    let range = pattern::<IUIAutomationRangeValuePattern>(element, UIA_RangeValuePatternId)?;
    (DATE_PARTS.contains(&part) && range.CurrentSmallChange() == Ok(0.0)).then(|| line(name))
}

/// Of a slider that can be moved. One from 0 to 1 has no numbers to say.
unsafe fn slider(element: &IUIAutomationElement) -> Option<Role> {
    let range = pattern::<IUIAutomationRangeValuePattern>(element, UIA_RangeValuePatternId)?;
    if range.CurrentIsReadOnly().ok()?.as_bool() {
        return None;
    }
    let low = range.CurrentMinimum().ok()?.round() as i32;
    let high = range.CurrentMaximum().ok()?.round() as i32;
    (high.saturating_sub(low) > 1).then_some(Role::Slider { low, high })
}

/// Where a slider is.
unsafe fn place(element: &IUIAutomationElement) -> Option<i32> {
    let range = pattern::<IUIAutomationRangeValuePattern>(element, UIA_RangeValuePatternId)?;
    Some(range.CurrentValue().ok()?.round() as i32)
}

unsafe fn press(element: &IUIAutomationElement, role: Role) -> Result<(), String> {
    let invoke = || {
        pattern::<IUIAutomationInvokePattern>(element, UIA_InvokePatternId).map(|it| it.Invoke())
    };
    let select = || {
        pattern::<IUIAutomationSelectionItemPattern>(element, UIA_SelectionItemPatternId)
            .map(|it| it.Select())
    };
    let toggle = || {
        pattern::<IUIAutomationTogglePattern>(element, UIA_TogglePatternId).map(|it| it.Toggle())
    };
    let expand = || {
        pattern::<IUIAutomationExpandCollapsePattern>(element, UIA_ExpandCollapsePatternId)
            .map(|it| it.Expand())
    };
    let done = match role {
        Role::Check => toggle(),
        Role::Radio => select(),
        // Never invoked: in a list of files that would open or run one.
        Role::Item => select().or_else(expand),
        Role::Tab => select().or_else(invoke),
        Role::Button | Role::Link | Role::MenuItem => invoke().or_else(expand),
        // Written into and picked from.
        Role::TextBox | Role::List | Role::Slider { .. } => None,
    };
    match done {
        // A button that opens a dialog may answer only when that closes.
        Some(Err(error)) if error.code().0 as u32 == UIA_E_TIMEOUT => Ok(()),
        Some(result) => result.map_err(code),
        None => Err("it cannot be used this way".into()),
    }
}

unsafe fn pattern<T: Interface>(element: &IUIAutomationElement, id: UIA_PATTERN_ID) -> Option<T> {
    element.GetCurrentPatternAs::<T>(id).ok()
}

/// Windows' number only: its text could name something on the screen.
fn code(error: windows::core::Error) -> String {
    format!("{:#010x}", error.code().0)
}

/// One short line without marks that could end a quoted name.
fn line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let text = words.join(" ").replace('"', "'");
    if text.chars().count() <= MAX_CHARS {
        return text;
    }
    text.chars().take(MAX_CHARS - 1).chain(['…']).collect()
}

fn holds(outer: RECT, inner: RECT) -> bool {
    inner.left >= outer.left
        && inner.top >= outer.top
        && inner.right <= outer.right
        && inner.bottom <= outer.bottom
}

fn class_of(window: HWND) -> String {
    let mut text = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut text) }.max(0) as usize;
    String::from_utf16_lossy(&text[..length])
}

fn title_of(window: HWND) -> String {
    let mut text = [0u16; 256];
    let length = unsafe { GetWindowTextW(window, &mut text) }.max(0) as usize;
    line(&String::from_utf16_lossy(&text[..length]))
}

fn program_of(process: u32) -> String {
    let path = unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) else {
            return String::new();
        };
        let mut text = [0u16; 1024];
        let mut length = text.len() as u32;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(text.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        read.map(|()| String::from_utf16_lossy(&text[..length as usize]))
    };
    let path = path.unwrap_or_default();
    std::path::Path::new(&path)
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn place_of(window: TargetWindow) -> Place {
    Place {
        program: program_of(window.process()),
        title: title_of(window.handle()),
    }
}

/// Where the window is on the screen, in physical pixels.
pub fn area_of(window: TargetWindow) -> Option<Area> {
    let mut sides = RECT::default();
    unsafe { GetWindowRect(window.handle(), &mut sides) }.ok()?;
    area(sides)
}

fn area(sides: RECT) -> Option<Area> {
    let (width, height) = (sides.right - sides.left, sides.bottom - sides.top);
    (width > 0 && height > 0).then_some(Area {
        x: sides.left,
        y: sides.top,
        width,
        height,
    })
}
