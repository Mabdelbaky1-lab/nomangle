//! What the side of the window decides by itself, while the session is at work or for files that are not its own.

use std::path::PathBuf;

use nomangle_flow::page::{Page, id};
use nomangle_flow::session::Event;

use super::Mail;
use crate::command::MOST_WINDOWS;

/// What the window shows at the moment.
#[derive(Clone, Copy, Default, Debug)]
pub struct Front {
    busy: Option<Busy>,
    takes_a_file: bool,
}

/// A page that stands there only as long as the work lasts.
#[derive(Clone, Copy, Debug)]
struct Busy {
    name: &'static str,
    /// What the X says on this page.
    close: u16,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    Tell(Mail),
    Hide,
    /// This program once more, for each of these files.
    StartFor(Vec<PathBuf>),
    /// So many files were dropped on top of what we open, and the person has to know it.
    LeaveOut(usize),
    End(i32),
}

impl Front {
    pub fn shows(&mut self, page: &Page, is_busy: bool) {
        self.busy = is_busy.then_some(Busy {
            name: page.name,
            close: page.close,
        });
        let mut numbers = (page.answers.iter().map(|answer| answer.id))
            .chain(page.buttons.iter().map(|button| button.id));
        self.takes_a_file = !is_busy && numbers.any(|number| number == id::OPEN);
    }

    pub fn hears(&self, event: Event) -> Vec<Step> {
        let (Some(busy), &Event::Press(_, number)) = (self.busy, &event) else {
            return vec![Step::Tell(Mail::Event(event))];
        };
        match busy.name {
            _ if number != busy.close => Vec::new(), // a double click on a line of the list that is still there
            // Nothing is touched yet. And Excel must not come with a workbook that nobody watches
            "opening" => vec![Step::End(2)],
            // The session cannot answer before it is ready, and nobody has to look at the window until then
            "comparing" => vec![Step::Hide, Step::Tell(Mail::Close)],
            // In the seconds of a writing nobody can stop anything
            _ => vec![Step::Tell(Mail::Close)],
        }
    }

    /// The first file opens here when this window has none yet. Each other one gets a window of its own.
    pub fn takes(&mut self, files: Vec<PathBuf>) -> Vec<Step> {
        let left_out = files.len().saturating_sub(MOST_WINDOWS);
        let mut files = files.into_iter().take(MOST_WINDOWS);
        let mut steps = Vec::new();
        if self.takes_a_file
            && let Some(first) = files.next()
        {
            self.takes_a_file = false;
            steps.push(Step::Tell(Mail::Event(Event::Open(first))));
        }
        let others: Vec<PathBuf> = files.collect();
        if !others.is_empty() {
            steps.push(Step::StartFor(others));
        }
        if left_out > 0 {
            steps.push(Step::LeaveOut(left_out));
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use nomangle_flow::pages;
    use nomangle_flow::samples;
    use nomangle_flow::texts::Words;
    use nomangle_flow::world::Lang;

    use super::*;

    const W: Words = Words(Lang::En);

    fn front(page: &Page, is_busy: bool) -> Front {
        let mut front = Front::default();
        front.shows(page, is_busy);
        front
    }

    fn sample(name: &str) -> Page {
        samples::page(name, Lang::En).unwrap()
    }

    #[test]
    fn the_x_never_waits_for_a_page_that_is_only_there_for_a_moment() {
        let x = || Event::Press(7, id::HARMLESS);
        let opening = front(&pages::opening(W, "list.csv", false), true);
        assert_eq!(opening.hears(x()), [Step::End(2)]);
        let comparing = front(&pages::comparing(W, "list.csv"), true);
        assert_eq!(comparing.hears(x()), [Step::Hide, Step::Tell(Mail::Close)]);
        let writing = pages::writing(W, "list.csv", &sample("changed-3"));
        assert_eq!(front(&writing, true).hears(x()), [Step::Tell(Mail::Close)]);
    }

    /// The list stands there while it is written, and a double click on a question in it is a press too. The window must not go away because of that.
    #[test]
    fn a_line_of_a_list_that_is_being_written_is_not_the_x() {
        let writing = pages::writing(W, "list.csv", &sample("unclear"));
        assert_eq!(front(&writing, true).hears(Event::Press(7, id::LIST)), []);
        let opening = front(&pages::opening(W, "list.csv", false), true);
        assert_eq!(opening.hears(Event::Press(7, id::LIST)), []);
    }

    #[test]
    fn everything_else_goes_to_the_session() {
        let x = Event::Press(7, id::HARMLESS);
        // the same page, but the session itself shows it: Excel does not answer, and the X is a question for the person
        let silent = front(&pages::opening(W, "list.csv", true), false);
        assert_eq!(silent.hears(x.clone()), [Step::Tell(Mail::Event(x))]);
        let busy = front(&pages::comparing(W, "list.csv"), true);
        for event in [Event::Look, Event::Language(Lang::Ar)] {
            assert_eq!(busy.hears(event.clone()), [Step::Tell(Mail::Event(event))]);
        }
    }

    #[test]
    fn the_first_of_several_files_opens_here_when_there_is_none_yet() {
        let files = |count: usize| -> Vec<PathBuf> {
            (0..count).map(|n| format!("{n}.csv").into()).collect()
        };
        let open = |name: &str| Step::Tell(Mail::Event(Event::Open(name.into())));
        for name in ["first", "home"] {
            let mut front = front(&sample(name), false);
            assert_eq!(
                front.takes(files(3)),
                [open("0.csv"), Step::StartFor(files(3)[1..].to_vec())]
            );
            assert_eq!(
                front.takes(files(1)),
                [Step::StartFor(files(1))],
                "the first one is being opened"
            );
        }
        let mut asked = front(&sample("first"), false);
        assert_eq!(asked.takes(files(0)), [], "the person has closed the box");
        assert_eq!(asked.takes(files(1)), [open("0.csv")]);
        let mut waiting = front(&sample("waiting"), false);
        assert_eq!(waiting.takes(files(1)), [Step::StartFor(files(1))]);
        assert_eq!(
            waiting.takes(files(12)),
            [Step::StartFor(files(10)), Step::LeaveOut(2)]
        );
        let mut busy = front(&pages::opening(W, "list.csv", false), true);
        assert_eq!(busy.takes(files(1)), [Step::StartFor(files(1))]);
    }
}
