//! The steps themselves: look at the window, find out what comes next,
//! let the rules judge it, show it and do it, until nothing is left to do.
//! The window, the model and the card are behind [`Desk`]; tests use a
//! stand-in. It never claims that the request is done: it cannot tell.

use super::ask::Plan;
use super::rules::{judge, off_limits, same_words, Act, Control, Place, Role, Verdict};
use serde::Serialize;
use specta::Type;

pub const MAX_STEPS: usize = 15;

/// What is in the window now.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub place: Place,
    pub controls: Vec<Control>,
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
    /// What is written, or the option that is picked.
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
        for (index, act) in plan.fill.into_iter().chain(plan.press) {
            if done.len() == MAX_STEPS {
                return End::AsFarAsIGot;
            }
            let Some(control) = seen.controls.get(index) else {
                return End::NoAnswer;
            };
            let verdict = judge(&seen.place, control, &act, desk.is_own_text(index));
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
                told.push(format!("control {} did not work", index + 1));
                // The rest was planned for a window that is not there any more.
                failed = true;
                break;
            }
            told.push(step.words());
            desk.did(step.clone());
            done.push(step);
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
        stops_at: Option<&'static str>,
        stopped: bool,
        breaks: bool,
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
                can_scroll: false,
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
        fn stopped(&self) -> bool {
            self.stopped
        }
        fn act(&mut self, _: usize, control: &Control, act: &Act) -> Result<(), String> {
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
}
