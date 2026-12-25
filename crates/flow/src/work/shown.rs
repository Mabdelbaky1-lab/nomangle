//! The page for what the window is in at this moment.

use crate::page::{Page, id};
use crate::pages::{self, Version};
use crate::reasons;
use crate::session::Event;
use crate::texts::Words;
use crate::world::World;

use super::write::SecondFile;
use super::{Above, Again, Below, Work};

impl Work {
    pub fn page<W: World>(&self, world: &W, w: Words) -> Page {
        let page = match &self.above {
            Some(above) => self.page_above(world, w, above),
            None => self.page_below(world, w),
        };
        pages::with_reason(page, &self.why)
    }

    fn page_above<W: World>(&self, world: &W, w: Words, above: &Above) -> Page {
        let file = self.file();
        match above {
            Above::Silent => pages::opening(w, &file, true),
            Above::NotStarted(number) => {
                pages::cannot_open(w, &file, reasons::not_started(w, *number), vec![], true)
            }
            Above::Damage => self.damage(w),
            Above::Ask(place) => {
                let page = self.save().and_then(|save| save.question(*place));
                page.unwrap_or_else(|| self.page_below(world, w))
            }
            Above::Undo { versions, chosen } => {
                let versions: Vec<Version> = versions.iter().map(|(_, it)| it.clone()).collect();
                pages::undo(w, &file, &versions, *chosen, world.now())
            }
            Above::CloseEarly => pages::close_early(w, &file),
            Above::CloseUnwritten => match self.save().map(|save| save.listing().news) {
                Some(news) => pages::close_unwritten(w, &file, &news.parts(w), news.button(w)),
                None => self.page_below(world, w),
            },
        }
    }

    fn page_below<W: World>(&self, world: &W, w: Words) -> Page {
        let (file, now) = (self.file(), world.now());
        match &self.below {
            Below::Waiting => pages::waiting(w, &file, &self.facts),
            Below::List(save) => {
                let always = self.folder.card.always;
                let mut page = save.listing().page(always, &self.list.search);
                if let (Some(list), Some(line)) = (&mut page.list, self.list.selected) {
                    list.selected = Some(line);
                }
                page
            }
            Below::Same { order, .. } => pages::same(w, &file, order.clone()),
            Below::Written {
                did,
                open,
                by_itself,
                in_excel,
            } => {
                let always = by_itself.then_some(self.folder.card.always);
                pages::written(w, &file, did, *open, always, *in_excel)
            }
            Below::Undone { at, in_excel } => pages::undone(w, &file, *at, now, *in_excel),
            Below::Stuck(stuck) => {
                let second = stuck.second.as_ref().map(SecondFile::said);
                let again = stuck.again != Again::No;
                pages::cannot_write(w, &file, stuck.why.clone(), again, second)
            }
            Below::Conflict { at, second, .. } => {
                pages::conflict(w, &file, *at, now, second.said())
            }
            Below::Rescue(what) => pages::rescue(w, &file, *what),
        }
    }

    pub(super) fn damage(&self, w: Words) -> Page {
        pages::damage(w, &self.file(), &self.harm.found, &self.harm.examples)
    }

    /// What the window shows when this event takes long.
    pub fn busy<W: World>(&self, world: &W, w: Words, now: &Page, event: &Event) -> Option<Page> {
        let compares = || Some(pages::comparing(w, &self.file()));
        let writes = || Some(pages::writing(w, &self.file(), now));
        let Event::Press(_, id) = event else {
            let is_compared = match event {
                Event::Saved(_) => !matches!(self.below, Below::Rescue(_)),
                Event::Closed => self.goes_with_excel(),
                _ => false,
            };
            return is_compared.then(compares).flatten();
        };
        match (&self.above, &self.below, *id) {
            (Some(Above::CloseUnwritten | Above::Undo { .. }), _, id::MAIN) => writes(),
            (Some(Above::Ask(_)), _, id::ANSWER..=id::LAST_ANSWER) => compares(),
            (_, _, id::HARMLESS) if self.is_free_to_leave(world) => compares(),
            (Some(_), ..) => None,
            (_, Below::Stuck(stuck), id::MAIN) if stuck.again == Again::Compare => compares(),
            (_, Below::List(_) | Below::Stuck(_) | Below::Rescue(_), id::MAIN) => writes(),
            (_, Below::Stuck(_) | Below::Conflict { .. }, id::ANSWER) => writes(),
            (_, _, id::ORDER) => compares(),
            _ => None,
        }
    }
}
