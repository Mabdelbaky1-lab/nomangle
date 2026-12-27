//! When the window may go. It never goes in silence while something in the workbook does not stand in the CSV.

use crate::folder::Old;
use crate::listing::News;
use crate::session::Act;
use crate::texts::Words;
use crate::world::World;

use super::compare::NotCompared;
use super::{Above, Below, Excel, Step, Work};

impl Work {
    /// "Not now", "Close", "Decide later", Esc and the X.
    pub(super) fn close<W: World>(&mut self, world: &W, w: Words) -> Step {
        let in_excel = self.is_in_excel(world);
        match &self.below {
            Below::List(_) if !in_excel => self.ask(Above::CloseUnwritten),
            Below::List(_) | Below::Stuck(_) | Below::Conflict { .. } if in_excel => {
                self.facts.unwritten = self.unwritten();
                self.below = Below::Waiting;
                self.look_at_the_csv(world); // what was in the way stands in this window too
                Step::Show(vec![Act::BackToExcel])
            }
            Below::Stuck(_) | Below::Conflict { .. } | Below::Undone { .. } if !in_excel => {
                self.end(world, 4)
            }
            Below::Rescue(_) => self.end(world, 3),
            _ if in_excel => self.ask(Above::CloseEarly),
            _ => self.leave(world, w),
        }
    }

    /// What is not in the CSV yet. The window goes on saying it while she works in Excel, or a wrong price among 300 would be out of sight and out of mind.
    fn unwritten(&self) -> Option<News> {
        let save = match &self.below {
            Below::List(save) | Below::Conflict { save, .. } => save,
            Below::Stuck(stuck) if !stuck.is_there => stuck.save.as_ref()?,
            _ => return None,
        };
        Some(save.listing().news)
    }

    /// Nobody holds the workbook for three seconds.
    pub(super) fn closed<W: World>(&mut self, world: &W, w: Words) -> Step {
        self.excel = Excel::Closed;
        if !self.goes_with_excel() {
            return Step::Show(vec![]); // when she is done with what she has before her, this is asked again
        }
        self.above = None;
        match self.leave(world, w) {
            // she has opened it again at once, so there is nothing to ask
            Step::Show(acts) if self.excel == Excel::Open => Step::Show(acts),
            Step::Show(mut acts) => {
                acts.push(Act::Appear);
                Step::Show(acts)
            }
            step => step,
        }
    }

    /// Nothing in the window outlives Excel: a question about Excel itself is settled when that is closed.
    pub(super) fn goes_with_excel(&self) -> bool {
        let is_settled = matches!(
            self.above,
            None | Some(Above::CloseEarly | Above::Silent | Above::NotStarted(_))
        );
        is_settled && !self.waits_for_her()
    }

    /// Nothing holds the window, so a click that closes it looks at the workbook once more.
    pub(super) fn is_free_to_leave<W: World>(&self, world: &W) -> bool {
        !self.waits_for_her() && !self.is_in_excel(world)
    }

    /// There is something that only the person can decide.
    pub(super) fn waits_for_her(&self) -> bool {
        matches!(
            self.below,
            Below::List(_) | Below::Stuck(_) | Below::Conflict { .. } | Below::Rescue(_)
        )
    }

    /// People save and close in one go. So the workbook is looked at once more, and only when everything in it stands in the CSV, the window goes.
    pub(super) fn leave<W: World>(&mut self, world: &W, w: Words) -> Step {
        let workbook = match self.folder.old_workbook(world) {
            Ok(Old::NothingNew) => return self.end(world, 0),
            Ok(Old::Perhaps(workbook)) => workbook,
            Ok(Old::InExcel) => {
                self.excel = Excel::Open;
                return Step::Show(vec![]);
            }
            Err(why) => {
                self.not_compared(world, w, NotCompared::own(w, &why));
                return Step::Show(vec![]);
            }
        };
        self.compare(world, w, &workbook);
        match &self.below {
            Below::Waiting | Below::Same { .. } => self.end(world, 0),
            // the whole list and not only its numbers: she has perhaps never seen it
            _ => Step::Show(vec![]),
        }
    }

    pub(super) fn is_all_written<W: World>(&self, world: &W) -> bool {
        if !world.there(&self.workbook) {
            return true;
        }
        let workbook = world.read(&self.workbook);
        workbook.is_ok_and(|workbook| self.folder.has_nothing_new(&workbook))
    }

    pub(super) fn end<W: World>(&mut self, world: &W, code: i32) -> Step {
        self.folder.close(world);
        world.release(&self.folder.card.csv);
        Step::End(code)
    }
}
