//! The steps themselves: look at the window, find out what comes next,
//! let the rules judge it, show it and do it, until nothing is left to do.
//! The window, the model and the card are behind [`Desk`]; tests use a
//! stand-in. It never claims that the request is done: it cannot tell.

use super::ask::Plan;
use super::rules::{judge, off_limits, plain, same_words, Act, Control, Place, Role, Verdict};
use serde::Serialize;
use specta::Type;

pub const MAX_STEPS: usize = 15;

/// What is in the window now.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub place: Place,
    pub controls: Vec<Control>,
    /// Names of date and time boxes, which take nothing.
    pub dates: Vec<String>,
    pub can_scroll: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// Another program came to the front.
    OtherWindow,
    /// It has a password box, runs as administrator or is this app's own.
    OffLimits,
    /// Windows tells nothing about what is in it.
    NothingToUse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum StepKind {
    Write,
    Pick,
    Slide,
    On,
    Off,
    Press,
    Scroll,
}

/// One step as the card shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct Step {
    pub kind: StepKind,
    /// The control's.
    pub name: String,
    /// What is written, the option that is picked or where a slider goes.
    pub text: String,
    /// What a box held before.
    pub over: String,
    /// Done only after the user's yes.
    pub asked: bool,
}

impl Step {
    fn of(control: &Control, act: &Act, asked: bool) -> Self {
        let (kind, text) = match act {
            Act::Write(text) => (StepKind::Write, text.clone()),
            Act::Pick(option) => (StepKind::Pick, option.clone()),
            Act::Slide(place) => (StepKind::Slide, place.to_string()),
            Act::Press if control.role == Role::Check && control.on => {
                (StepKind::Off, String::new())
            }
            Act::Press if control.role == Role::Check => (StepKind::On, String::new()),
            Act::Press => (StepKind::Press, String::new()),
        };
        let over = match kind {
            StepKind::Write => control.value.clone(),
            _ => String::new(),
        };
        Self {
            kind,
            name: control.name.clone(),
            text,
            over,
            asked,
        }
    }

    fn scroll() -> Self {
        Self {
            kind: StepKind::Scroll,
            name: String::new(),
            text: String::new(),
            over: String::new(),
            asked: false,
        }
    }

    /// For the model, as the lab's comparison told it.
    fn words(&self) -> String {
        let Self { name, text, .. } = self;
        match self.kind {
            StepKind::Write => format!("typed \"{text}\" into '{name}'"),
            StepKind::Pick => format!("chose '{text}' in '{name}'"),
            StepKind::Slide => format!("moved '{name}' to {text}"),
            StepKind::On => format!("switched '{name}' on"),
            StepKind::Off => format!("switched '{name}' off"),
            StepKind::Press => format!("pressed '{name}'"),
            StepKind::Scroll => "scrolled down".into(),
        }
    }

    /// The control still is as this step left it.
    fn holds(&self, control: &Control) -> bool {
        self.name == control.name
            && match self.kind {
                StepKind::Pick => {
                    control.role == Role::List && same_words(&control.value, &self.text)
                }
                StepKind::Slide => {
                    matches!(control.role, Role::Slider { .. }) && control.value == self.text
                }
                StepKind::On => control.role == Role::Check && control.on,
                StepKind::Off => control.role == Role::Check && !control.on,
                _ => false,
            }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "kebab-case")]
#[specta(rename = "StepHelperEnd")]
pub enum End {
    /// Never "done".
    AsFarAsIGot,
    /// Nothing in the window leads to it, and nothing was changed.
    NothingFound,
    /// What was asked for was so before.
    AlreadySo,
    Stopped,
    OffLimits,
    OtherWindow,
    NothingToUse,
    NoAnswer,
    /// It was not said in a way that needs no model, and there is none.
    NeedsModel,
    NothingHeard,
    NoMicrophone,
    /// A box or slider stayed as it was, so nothing was pressed after it.
    NotTaken,
    /// The request names a date or time box of a web page.
    DateBox,
    /// What it had changed.
    PutBack,
    /// Some of that is gone, or was changed again since.
    NotAllPutBack,
}

impl From<Blocked> for End {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::OtherWindow => Self::OtherWindow,
            Blocked::OffLimits => Self::OffLimits,
            Blocked::NothingToUse => Self::NothingToUse,
        }
    }
}

/// `Desk::act`'s error for a box that says yes and stays as it was.
pub const NOT_TAKEN: &str = "it did not take it";

/// Something the helper changed, which can be put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// As it was before.
    control: Control,
    act: Act,
    back: Act,
}

impl Change {
    /// The control still is as the helper left it.
    fn holds(&self, now: &Control) -> bool {
        let same = now.role == self.control.role && now.name == self.control.name;
        same && match &self.act {
            Act::Write(text) => {
                // Long text is cut short when it is read.
                let shown = plain(now.value.trim_end_matches('…'));
                plain(text).starts_with(&shown) && shown.is_empty() == plain(text).is_empty()
            }
            Act::Pick(option) => same_words(&now.value, option),
            Act::Slide(place) => now.value == place.to_string(),
            Act::Press => now.on != self.control.on,
        }
    }
}

/// Keeps what puts the last act back. `back`: none when nothing does, as after
/// a button; what came before that may be saved or sent by now.
pub fn remember(changes: &mut Vec<Change>, control: &Control, act: &Act, back: Option<Act>) {
    let Some(back) = back else {
        changes.clear();
        return;
    };
    let same = |one: &Change| one.control.role == control.role && one.control.name == control.name;
    match changes.iter().position(same) {
        // Switched there and back.
        Some(index) if *act == Act::Press => {
            changes.remove(index);
        }
        Some(index) => changes[index].act = act.clone(),
        None => changes.push(Change {
            control: control.clone(),
            act: act.clone(),
            back,
        }),
    }
}

/// Puts back what the helper changed, the last one first. The user asked for
/// it, so it does not ask again; what changed since stays as it is.
pub fn put_back(desk: &mut impl Desk, changes: &[Change]) -> End {
    let seen = match desk.look() {
        Ok(seen) => seen,
        Err(blocked) => return blocked.into(),
    };
    if off_limits(&seen.place, &seen.controls) {
        return End::OffLimits;
    }
    let mut all = true;
    for change in changes.iter().rev() {
        let mut same = seen.controls.iter().enumerate();
        let mut same = same.by_ref().filter(|(_, control)| change.holds(control));
        let found = same.next().filter(|_| same.next().is_none());
        let Some((index, control)) = found.filter(|(index, control)| {
            judge(&seen.place, control, &change.back, desk.is_own_text(*index)) != Verdict::Never
        }) else {
            all = false;
            continue;
        };
        let step = Step::of(control, &change.back, false);
        desk.show(Some(index), &step);
        if desk.stopped() {
            return End::Stopped;
        }
        match desk.act(index, control, &change.back) {
            Ok(()) => desk.did(step),
            Err(_) => all = false,
        }
    }
    if all {
        End::PutBack
    } else {
        End::NotAllPutBack
    }
}

/// How many names the card has room for.
const MOST_NAMES: usize = 6;

/// Names of what can be used in the window, for when nothing fitted: what can
/// be filled in or switched goes first.
pub fn names(seen: &Seen) -> Vec<String> {
    let last = |control: &Control| {
        matches!(
            control.role,
            Role::Button | Role::MenuItem | Role::Tab | Role::Radio
        )
    };
    let usable = |control: &&Control| {
        !matches!(control.role, Role::Item | Role::Link)
            && !plain(&control.name).is_empty()
            && judge(&seen.place, control, &Act::Press, false) != Verdict::Never
    };
    let mut controls: Vec<&Control> = seen.controls.iter().filter(usable).collect();
    controls.sort_by_key(|control| last(control));
    let mut names: Vec<String> = Vec::new();
    for control in controls {
        let name = control.name.trim_end_matches([':', ' ', '*']);
        if !names.iter().any(|known| same_words(known, name)) {
            names.push(name.into());
        }
    }
    names.truncate(MOST_NAMES);
    names
}

pub trait Desk {
    fn look(&mut self) -> Result<Seen, Blocked>;
    /// Whether the text in this box was put there by the helper.
    fn is_own_text(&self, index: usize) -> bool;
    /// `settled`: the controls that are as an earlier step left them.
    fn think(&mut self, seen: &Seen, settled: &[bool], done: &[String]) -> Result<Plan, End>;
    /// Shows the step for a moment.
    fn show(&mut self, index: Option<usize>, step: &Step);
    /// Shows it and waits for the user's yes.
    fn may(&mut self, index: usize, step: &Step) -> bool;
    fn stopped(&self) -> bool;
    /// The request may not be what was said: every step asks first.
    fn is_unsure(&self) -> bool {
        false
    }
    /// Does nothing when the control is no longer the same.
    fn act(&mut self, index: usize, control: &Control, act: &Act) -> Result<(), String>;
    fn scroll(&mut self) -> Result<(), String>;
    /// For the list at the end.
    fn did(&mut self, step: Step);
}

pub fn run(desk: &mut impl Desk) -> End {
    let mut done: Vec<Step> = Vec::new();
    // What the model is told, with what did not work.
    let mut told: Vec<String> = Vec::new();
    let mut all_read = false;
    for _ in 0..MAX_STEPS {
        if desk.stopped() {
            return End::Stopped;
        }
        let seen = match desk.look() {
            Ok(seen) => seen,
            Err(blocked) => return blocked.into(),
        };
        // Before anything in it reaches the model.
        if off_limits(&seen.place, &seen.controls) {
            return End::OffLimits;
        }
        let settled: Vec<bool> = seen
            .controls
            .iter()
            .enumerate()
            .map(|(index, control)| {
                (control.role == Role::TextBox && desk.is_own_text(index))
                    || done.iter().any(|step| step.holds(control))
            })
            .collect();
        let plan = desk.think(&seen, &settled, &told);
        if desk.stopped() {
            return End::Stopped;
        }
        let plan = match plan {
            Ok(plan) => plan,
            Err(end) => return end,
        };
        let nothing_next = plan.last || (plan.press.is_none() && !plan.scroll);
        let mut failed = false;
        let mut not_taken = false;
        let fills = plan.fill.len();
        for (nth, (index, act)) in plan.fill.into_iter().chain(plan.press).enumerate() {
            if not_taken && nth == fills {
                break;
            }
            if done.len() == MAX_STEPS {
                return End::AsFarAsIGot;
            }
            let Some(control) = seen.controls.get(index) else {
                return End::NoAnswer;
            };
            let verdict = match judge(&seen.place, control, &act, desk.is_own_text(index)) {
                Verdict::Go if desk.is_unsure() => Verdict::Ask,
                verdict => verdict,
            };
            let step = Step::of(control, &act, verdict == Verdict::Ask);
            match verdict {
                Verdict::Never => return End::OffLimits,
                Verdict::Ask if !desk.may(index, &step) => return End::Stopped,
                Verdict::Ask => {}
                Verdict::Go => desk.show(Some(index), &step),
            }
            if desk.stopped() {
                return End::Stopped;
            }
            if let Err(error) = desk.act(index, control, &act) {
                log::info!("Step helper: a step did not work ({error})");
                if error == NOT_TAKEN {
                    not_taken = true;
                    continue;
                }
                told.push(format!("control {} did not work", index + 1));
                // The rest was planned for a window that is not there any more.
                failed = true;
                break;
            }
            told.push(step.words());
            desk.did(step.clone());
            done.push(step);
        }
        if not_taken {
            return End::NotTaken;
        }
        if !failed && plan.scroll {
            let step = Step::scroll();
            desk.show(None, &step);
            if desk.stopped() {
                return End::Stopped;
            }
            told.push(match desk.scroll() {
                Ok(()) => step.words(),
                Err(_) => "there is nothing further down".into(),
            });
        }
        let stuck = matches!(told.as_slice(), [.., a, b, c] if a == b && b == c);
        if stuck || (nothing_next && !failed) {
            all_read = plan.last;
            break;
        }
    }
    if done.is_empty() && all_read {
        End::AlreadySo
    } else if done.is_empty() {
        End::NothingFound
    } else {
        End::AsFarAsIGot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(role: Role, name: &str) -> Control {
        Control {
            role,
            name: name.into(),
            value: String::new(),
            options: Vec::new(),
            on: false,
            number: false,
        }
    }

    /// A calendar whose "New event" opens a form, and a made-up model.
    #[derive(Default)]
    struct StandIn {
        program: &'static str,
        plans: Vec<Plan>,
        form: bool,
        title: String,
        says_yes: bool,
        unsure: bool,
        stops_at: Option<&'static str>,
        stopped: bool,
        breaks: bool,
        refuses: bool,
        log: Vec<String>,
        told: Vec<String>,
        settled: Vec<bool>,
    }

    impl Desk for StandIn {
        fn look(&mut self) -> Result<Seen, Blocked> {
            let mut title = control(Role::TextBox, "Title");
            title.value = self.title.clone();
            Ok(Seen {
                place: Place {
                    program: self.program.into(),
                    title: "Calendar".into(),
                },
                controls: if self.form {
                    vec![title, control(Role::Button, "Save")]
                } else {
                    vec![
                        control(Role::Button, "New event"),
                        control(Role::Button, "Sign in"),
                    ]
                },
                ..Seen::default()
            })
        }
        fn is_own_text(&self, index: usize) -> bool {
            self.form && index == 0 && !self.title.is_empty()
        }
        fn think(&mut self, _: &Seen, settled: &[bool], done: &[String]) -> Result<Plan, End> {
            self.told = done.to_vec();
            self.settled = settled.to_vec();
            if self.plans.is_empty() {
                Err(End::NoAnswer)
            } else {
                Ok(self.plans.remove(0))
            }
        }
        fn show(&mut self, _: Option<usize>, step: &Step) {
            self.log.push(format!("show {}", step.words()));
            self.stopped |= self.stops_at == Some(step.name.as_str());
        }
        fn may(&mut self, _: usize, step: &Step) -> bool {
            self.log.push(format!("ask {}", step.words()));
            self.says_yes
        }
        fn is_unsure(&self) -> bool {
            self.unsure
        }
        fn stopped(&self) -> bool {
            self.stopped
        }
        fn act(&mut self, _: usize, control: &Control, act: &Act) -> Result<(), String> {
            if self.refuses && matches!(act, Act::Write(_)) {
                return Err(NOT_TAKEN.into());
            }
            if self.breaks {
                return Err("it changed meanwhile".into());
            }
            self.log.push(format!("do {}", control.name));
            match act {
                Act::Write(text) => self.title = text.clone(),
                _ => self.form = !self.form,
            }
            Ok(())
        }
        fn scroll(&mut self) -> Result<(), String> {
            Err("nothing scrolls".into())
        }
        fn did(&mut self, step: Step) {
            self.log.push(format!("did {}", step.words()));
        }
    }

    fn press(index: usize) -> Plan {
        Plan {
            press: Some((index, Act::Press)),
            ..Plan::default()
        }
    }

    fn lunch() -> StandIn {
        StandIn {
            program: "calendar",
            says_yes: true,
            plans: vec![
                press(0),
                Plan {
                    fill: vec![(0, Act::Write("lunch".into()))],
                    press: Some((1, Act::Press)),
                    ..Plan::default()
                },
                Plan::default(),
            ],
            ..StandIn::default()
        }
    }

    #[test]
    fn it_fills_in_a_form_and_asks_before_it_saves() {
        let mut desk = lunch();
        assert_eq!(run(&mut desk), End::AsFarAsIGot);
        assert_eq!(
            desk.log,
            [
                "show pressed 'New event'",
                "do New event",
                "did pressed 'New event'",
                "show typed \"lunch\" into 'Title'",
                "do Title",
                "did typed \"lunch\" into 'Title'",
                "ask pressed 'Save'",
                "do Save",
                "did pressed 'Save'",
            ]
        );
        assert_eq!(
            desk.told,
            [
                "pressed 'New event'",
                "typed \"lunch\" into 'Title'",
                "pressed 'Save'",
            ]
        );
    }

    #[test]
    fn a_no_ends_it_before_anything_is_saved() {
        let mut desk = StandIn {
            says_yes: false,
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::Stopped);
        assert!(!desk.log.iter().any(|line| line == "do Save"));
    }

    #[test]
    fn what_was_heard_over_other_sound_asks_at_every_step() {
        let mut desk = StandIn {
            unsure: true,
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::AsFarAsIGot);
        let asked = desk.log.iter().filter(|line| line.starts_with("ask "));
        assert_eq!(asked.count(), 3);
        assert!(!desk.log.iter().any(|line| line.starts_with("show ")));
    }

    #[test]
    fn a_stop_while_a_step_shows_keeps_it_from_happening() {
        let mut desk = StandIn {
            stops_at: Some("Title"),
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::Stopped);
        assert!(!desk.log.iter().any(|line| line == "do Title"));
    }

    #[test]
    fn it_never_presses_a_sign_in_and_stays_out_of_a_terminal() {
        let mut desk = StandIn {
            plans: vec![press(1)],
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::OffLimits);
        assert!(desk.log.is_empty());
        let mut desk = StandIn {
            program: "cmd",
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::OffLimits);
        assert_eq!(desk.plans.len(), 3, "the model never saw it");
    }

    #[test]
    fn it_gives_up_when_nothing_works_or_nothing_is_left() {
        let mut desk = StandIn {
            breaks: true,
            plans: (0..9).map(|_| press(0)).collect(),
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::NothingFound);
        assert_eq!(desk.plans.len(), 6, "three tries");
        let mut desk = StandIn {
            plans: vec![Plan::default()],
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::NothingFound);
        let mut desk = StandIn {
            plans: Vec::new(),
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::NoAnswer);
    }

    #[test]
    fn it_ends_after_the_last_step_and_says_when_nothing_was_left_to_do() {
        let mut desk = lunch();
        desk.plans[0].last = true;
        assert_eq!(run(&mut desk), End::AsFarAsIGot);
        assert_eq!(desk.plans.len(), 2);
        let mut so = StandIn {
            plans: vec![Plan {
                last: true,
                ..Plan::default()
            }],
            ..StandIn::default()
        };
        assert_eq!(run(&mut so), End::AlreadySo);
    }

    #[test]
    fn a_model_that_goes_in_circles_is_stopped() {
        // New event, Save, New event, …
        let mut desk = StandIn {
            plans: (0..99).map(|step| press(step % 2)).collect(),
            ..lunch()
        };
        assert_eq!(run(&mut desk), End::AsFarAsIGot);
        let done = desk
            .log
            .iter()
            .filter(|line| line.starts_with("do "))
            .count();
        assert_eq!(done, MAX_STEPS);
    }

    #[test]
    fn what_a_step_changed_is_not_changed_again() {
        let mut desk = lunch();
        desk.plans[1].press = None;
        desk.plans[1].scroll = true;
        assert_eq!(run(&mut desk), End::AsFarAsIGot);
        assert_eq!(desk.settled, [true, false]);

        let mut dark = control(Role::Check, "Dark mode");
        let step = Step::of(&dark, &Act::Press, false);
        assert_eq!(step.kind, StepKind::On);
        assert!(!step.holds(&dark));
        dark.on = true;
        assert!(step.holds(&dark));
    }

    #[test]
    fn nothing_is_saved_after_a_box_that_stayed_as_it_was() {
        let mut desk = StandIn {
            form: true,
            refuses: true,
            says_yes: true,
            plans: vec![Plan {
                fill: vec![(0, Act::Write("January 5".into()))],
                press: Some((1, Act::Press)),
                ..Plan::default()
            }],
            ..StandIn::default()
        };
        assert_eq!(run(&mut desk), End::NotTaken);
        assert!(!desk.log.iter().any(|line| line.starts_with("do ")));
    }

    /// Boxes, a switch and a slider that take what they are given.
    struct Form(Vec<Control>, Vec<Step>);

    impl Desk for Form {
        fn look(&mut self) -> Result<Seen, Blocked> {
            Ok(Seen {
                controls: self.0.clone(),
                ..Seen::default()
            })
        }
        fn is_own_text(&self, _: usize) -> bool {
            true
        }
        fn think(&mut self, _: &Seen, _: &[bool], _: &[String]) -> Result<Plan, End> {
            Err(End::NoAnswer)
        }
        fn show(&mut self, _: Option<usize>, _: &Step) {}
        fn may(&mut self, _: usize, _: &Step) -> bool {
            false
        }
        fn stopped(&self) -> bool {
            false
        }
        fn act(&mut self, index: usize, _: &Control, act: &Act) -> Result<(), String> {
            let control = &mut self.0[index];
            match act {
                Act::Write(text) | Act::Pick(text) => control.value = text.clone(),
                Act::Slide(place) => control.value = place.to_string(),
                Act::Press => control.on = !control.on,
            }
            Ok(())
        }
        fn scroll(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn did(&mut self, step: Step) {
            self.1.push(step);
        }
    }

    #[test]
    fn what_it_changed_is_put_back() {
        let mut place = control(Role::TextBox, "Place");
        place.value = "Office".into();
        let mut size = control(Role::Slider { low: 0, high: 100 }, "Size");
        size.value = "70".into();
        let before = vec![place, size, control(Role::Check, "All day")];
        let mut desk = Form(before.clone(), Vec::new());
        let mut changes = Vec::new();
        for (index, act, back) in [
            (0, Act::Write("Cafe".into()), Act::Write("Office".into())),
            (1, Act::Slide(40), Act::Slide(70)),
            (2, Act::Press, Act::Press),
            // Twice: it goes back to what was there first.
            (0, Act::Write("Park".into()), Act::Write("Cafe".into())),
        ] {
            let control = desk.0[index].clone();
            desk.act(index, &control, &act).unwrap();
            remember(&mut changes, &control, &act, Some(back));
        }
        let changed = desk.0.clone();
        assert_eq!(put_back(&mut desk, &changes), End::PutBack);
        assert_eq!(desk.0, before);
        assert_eq!(desk.1.len(), 3);
        assert_eq!(desk.1[0].kind, StepKind::Off);

        // The user wrote something else there since.
        let mut desk = Form(changed, Vec::new());
        desk.0[0].value = "Home".into();
        assert_eq!(put_back(&mut desk, &changes), End::NotAllPutBack);
        assert_eq!(desk.0[0].value, "Home");
        assert_eq!(desk.0[1].value, "70");

        // Nothing puts a press back, nor what it may have saved.
        remember(
            &mut changes,
            &control(Role::Button, "Save"),
            &Act::Press,
            None,
        );
        assert!(changes.is_empty());
    }

    #[test]
    fn it_names_what_can_be_filled_in_first() {
        let seen = Seen {
            controls: vec![
                control(Role::Button, "Save"),
                control(Role::Button, "Sign in"),
                control(Role::Link, "Privacy"),
                control(Role::TextBox, "Title:"),
                control(Role::TextBox, ""),
                control(Role::Check, "All day"),
                control(Role::Button, "Save"),
            ],
            ..Seen::default()
        };
        assert_eq!(names(&seen), ["Title", "All day", "Save"]);
    }
}
