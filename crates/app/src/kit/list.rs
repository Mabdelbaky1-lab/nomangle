//! The list. Windows holds none of its data and asks for each line that can be seen, so three changes and three hundred thousand are the same to it.
//! Every line is drawn here: the groups, the warning sign, the strong new value and our own grey words are not possible in another way.

use std::borrow::Cow;
use std::cell::{Cell as Slot, RefCell};
use std::rc::Rc;

use nomangle_flow::page::{Column, ColumnKind, Page, Row, RowKind, id};
use nomangle_flow::texts::{isolated, unframed};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PWSTR, Result};

use super::draw::{self, How};
use super::layout::{
    Area, BEHIND_A_WARNING, Font, HEADER, Need, PADDING, ROW, Ruler, UNBOUNDED, WARNING,
    column_widths, font_of_column, in_front_of_a_cell, is_note, needs, together,
};
use super::look::Look;
use super::signs::Shape;
use super::tip::Tip;
use super::win32::{client_area, control, hand_on, listen, send, send_to, window_area};

/// What a person has done in the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Done {
    Selected(usize),
    /// Enter, or a double click.
    Opened(usize),
}

/// The lines of a page, as the control shows them.
pub struct Listing {
    pub handle: HWND,
    look: Rc<Look>,
    page: Rc<Page>,
    of_choices: bool,
    /// What a reader hears before the number of a line that waits for an answer. The sign says it to the eye.
    unclear: String,
    needs: Vec<Need>,
    widths: RefCell<Widths>,
    /// Lines come and go with every letter, and the columns stay where they are.
    is_searched: bool,
    hovered: Slot<Option<(usize, usize)>>,
    tip: Option<Tip>,
    next: Slot<Next>,
    /// What changes now is not the work of the person.
    filling: Slot<bool>,
}

/// The widths of the columns, and how wide the list was when it got them, with its scroll bar.
#[derive(Clone, Default)]
struct Widths {
    list: i32,
    columns: Vec<i32>,
}

/// Which list this is for the person who looks at it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum After {
    AnotherPage,
    /// The person is reading it: the place stays, and with the same lines also what is marked.
    TheSamePage,
    /// The same page, and something stands in the field to search in: the columns stay too.
    ASearch,
}

/// What is still to do when the list has its size.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    Nothing,
    Mark,
    MarkFromTheTop,
}

thread_local! {
    /// A thread has one window, and a window has at most one list.
    static SHOWN: RefCell<Option<Rc<Listing>>> = const { RefCell::new(None) };
}

pub fn shown() -> Option<Rc<Listing>> {
    SHOWN.with(|slot| slot.borrow().clone())
}

pub fn forget() {
    let gone = SHOWN.with(RefCell::take);
    drop(gone);
}

pub fn create(parent: HWND, number: u16, of_choices: bool) -> Result<HWND> {
    let mut style = WS_TABSTOP.0
        | WS_GROUP.0
        | LVS_REPORT
        | LVS_OWNERDATA
        | LVS_SHOWSELALWAYS
        | LVS_NOSORTHEADER;
    if of_choices {
        style |= WS_BORDER.0 | LVS_NOCOLUMNHEADER;
    }
    let list = control(parent, WC_LISTVIEWW, "", style, WINDOW_EX_STYLE(0), number)?;
    let header = header_of(list);
    listen(list, Some(on_list_message), 0);
    listen(header, Some(on_header_message), 0);
    // SAFETY: changes the style of a control of ours
    unsafe {
        let fixed = GetWindowLongPtrW(header, GWL_STYLE) | HDS_NOSIZING as isize; // the columns share the width of the window
        SetWindowLongPtrW(header, GWL_STYLE, fixed);
    }
    let more = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER;
    send(
        list,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        more as usize,
        more as isize,
    );
    Ok(list)
}

/// The list of files in the start window: Enter opens the line, whatever it is.
fn opens_every_line(page: &Page) -> bool {
    page.main == Some(id::OPEN)
}

fn header_of(list: HWND) -> HWND {
    HWND(send(list, LVM_GETHEADER, 0, 0) as *mut _)
}

/// The text of one cell, and how it is drawn.
struct Shown<'a> {
    text: Cow<'a, str>,
    ink: u32,
    font: Font,
    to_the_end: bool,
    with_sign: bool,
}

impl Listing {
    /// Shows the page in the control.
    pub fn show(
        handle: HWND,
        page: Rc<Page>,
        look: Rc<Look>,
        unclear: String,
        tip: Option<Tip>,
        after: After,
    ) {
        let before = shown().filter(|old| old.handle == handle && after != After::AnotherPage);
        let same_lines = |old: &Rc<Listing>| match (&old.page.list, &page.list) {
            (Some(old), Some(new)) => old.rows == new.rows,
            _ => false,
        };
        let next = match &before {
            Some(old) if same_lines(old) => Next::Nothing,
            Some(_) => Next::Mark,
            None => Next::MarkFromTheTop,
        };
        let list = page.list.as_ref();
        let needs = list.map_or(Vec::new(), |list| needs(list, &look.ruler, look.scale));
        let before_the_search =
            before.filter(|old| after == After::ASearch && Rc::ptr_eq(&old.look, &look));
        let is_searched = before_the_search.is_some();
        let (needs, widths) = match before_the_search {
            Some(old) => (together(needs, &old.needs), old.widths.borrow().clone()),
            None => (needs, Widths::default()),
        };
        let listing = Rc::new(Listing {
            handle,
            look,
            needs,
            of_choices: page.list.is_none(),
            page,
            unclear,
            widths: RefCell::new(widths),
            is_searched,
            hovered: Slot::new(None),
            tip,
            next: Slot::new(next),
            filling: Slot::new(false),
        });
        SHOWN.with(|slot| slot.replace(Some(listing.clone())));
        listing.quietly(|| listing.fill());
    }

    /// What the control tells meanwhile is not the work of the person.
    fn quietly(&self, work: impl FnOnce()) {
        let before = self.filling.replace(true);
        work();
        self.filling.set(before);
    }

    fn fill(&self) {
        let ground = draw::colour(self.look.colours.pane).0 as isize;
        send(self.handle, LVM_SETBKCOLOR, 0, ground);
        send(self.handle, LVM_SETTEXTBKCOLOR, 0, ground);
        self.allow_one_line_or_many();
        self.make_columns();
        send(
            self.handle,
            LVM_SETITEMCOUNT,
            self.count(),
            LVSICF_NOSCROLL as isize,
        );
        self.make_rows_high();
    }

    /// Many lines can be marked and copied. A file or an alphabet is one.
    fn allow_one_line_or_many(&self) {
        let only_one = self.of_choices || opens_every_line(&self.page);
        // SAFETY: changes the style of a control of ours
        unsafe {
            let without = GetWindowLongPtrW(self.handle, GWL_STYLE) & !(LVS_SINGLESEL as isize);
            let style = without | if only_one { LVS_SINGLESEL as isize } else { 0 };
            SetWindowLongPtrW(self.handle, GWL_STYLE, style);
        }
    }

    /// After the control has got its place and its size: only now it can say which lines are seen.
    pub fn takes_its_room(&self) {
        self.quietly(|| {
            self.take_the_width();
            let next = self.next.replace(Next::Nothing);
            if next == Next::MarkFromTheTop {
                send(self.handle, LVM_ENSUREVISIBLE, 0, 0);
            }
            if next != Next::Nothing {
                self.mark(self.selected());
            }
        });
    }

    fn selected(&self) -> Option<usize> {
        match &self.page.list {
            Some(list) => list.selected,
            None => Some(self.page.chosen),
        }
    }

    fn mark(&self, line: Option<usize>) {
        let state = LIST_VIEW_ITEM_STATE_FLAGS(LVIS_FOCUSED.0 | LVIS_SELECTED.0);
        self.set_state(usize::MAX, LVIS_SELECTED, false);
        let Some(line) = line else { return };
        self.set_state(line, state, true);
        send(self.handle, LVM_ENSUREVISIBLE, line, 0);
    }

    fn set_state(&self, line: usize, state: LIST_VIEW_ITEM_STATE_FLAGS, on: bool) {
        let mut item = LVITEMW {
            mask: LVIF_STATE,
            state: if on {
                state
            } else {
                LIST_VIEW_ITEM_STATE_FLAGS(0)
            },
            stateMask: state,
            ..Default::default()
        };
        send_to(self.handle, LVM_SETITEMSTATE, line, &mut item);
    }

    fn has_state(&self, line: usize, state: LIST_VIEW_ITEM_STATE_FLAGS) -> bool {
        send(self.handle, LVM_GETITEMSTATE, line, state.0 as isize) & state.0 as isize != 0
    }

    fn next(&self, behind: isize, which: u32) -> Option<usize> {
        usize::try_from(send(
            self.handle,
            LVM_GETNEXTITEM,
            behind as usize,
            which as isize,
        ))
        .ok()
    }

    fn first_marked(&self) -> Option<usize> {
        self.next(-1, LVNI_SELECTED)
    }

    /// The lines that the person has marked, with tabs between the values. `None`: not one.
    pub fn marked_lines(&self) -> Option<String> {
        let first = self.first_marked()?;
        let marked =
            std::iter::successors(Some(first), |line| self.next(*line as isize, LVNI_SELECTED));
        let line = |line: usize| {
            let cells = (0..).map_while(|column| self.text(line, column, true));
            cells.collect::<Vec<_>>().join("\t")
        };
        Some(marked.map(line).collect::<Vec<_>>().join("\r\n"))
    }

    // ---- columns and lines ----

    fn columns(&self) -> Cow<'_, [Column]> {
        match &self.page.list {
            Some(list) => list.columns.as_slice().into(),
            None => {
                let column = |share, kind| Column {
                    title: String::new(),
                    share,
                    kind,
                };
                vec![
                    column(72, ColumnKind::Plain),
                    column(28, ColumnKind::Number),
                ]
                .into()
            }
        }
    }

    fn count(&self) -> usize {
        self.page
            .list
            .as_ref()
            .map_or(self.page.choices.len(), |list| list.rows.len())
    }

    fn row(&self, line: usize) -> Option<&Row> {
        self.page.list.as_ref()?.rows.get(line)
    }

    fn make_columns(&self) {
        let columns = self.columns();
        let known = send(header_of(self.handle), HDM_GETITEMCOUNT, 0, 0) as usize;
        for at in (columns.len()..known).rev() {
            send(self.handle, LVM_DELETECOLUMN, at, 0);
        }
        for (at, column) in columns.iter().enumerate() {
            let title = windows::core::HSTRING::from(&column.title);
            let mut new = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_SUBITEM,
                pszText: PWSTR(title.as_ptr().cast_mut()), // only read, and copied
                iSubItem: at as i32,
                ..Default::default()
            };
            send_to(
                self.handle,
                if at < known {
                    LVM_SETCOLUMNW
                } else {
                    LVM_INSERTCOLUMNW
                },
                at,
                &mut new,
            );
        }
    }

    /// The window has another width, or the scroll bar has come or gone. In a search it goes with the lines, and then no column may jump.
    fn take_the_width(&self) {
        let (list, room) = (window_area(self.handle).w, client_area(self.handle).w);
        let known = self.widths.borrow().clone();
        let still_fit = known.list == list && known.columns.iter().sum::<i32>() <= room;
        if self.is_searched && still_fit {
            return;
        }
        let columns = column_widths(&self.columns(), &self.needs, room);
        if known.columns != columns {
            for (at, width) in columns.iter().enumerate() {
                send(self.handle, LVM_SETCOLUMNWIDTH, at, *width as isize);
            }
        }
        self.widths.replace(Widths { list, columns });
    }

    /// Windows makes a line as high as its picture and says how high that is. So the picture gets the height that is missing.
    fn make_rows_high(&self) {
        let wanted = self.look.scale.px(ROW);
        let mut picture = wanted;
        for _ in 0..3 {
            // SAFETY: a list of pictures without a picture. The control gives back the one it had, and destroys the last one itself
            unsafe {
                let pictures = ImageList_Create(1, picture, ILC_COLOR, 0, 1);
                let old = send(
                    self.handle,
                    LVM_SETIMAGELIST,
                    LVSIL_SMALL as usize,
                    pictures.0,
                );
                let _ = ImageList_Destroy(Some(HIMAGELIST(old)));
            }
            let missing = wanted - self.area_of(0).map_or(wanted, |area| area.h);
            if missing == 0 {
                return;
            }
            picture = (picture + missing).max(1);
        }
    }

    fn area_of(&self, line: usize) -> Option<Area> {
        let mut rect = RECT {
            left: LVIR_BOUNDS as i32,
            ..Default::default()
        };
        let known = send_to(self.handle, LVM_GETITEMRECT, line, &mut rect) != 0;
        known.then(|| draw::area(rect))
    }

    // ---- what stands in a cell ----

    /// Clean, for a reader, for the clipboard and for the search: without the signs that only the eye needs.
    pub fn text(&self, line: usize, column: usize, whole: bool) -> Option<String> {
        let text = match self.row(line) {
            Some(row) => {
                let cell = row.cells.get(column)?;
                cell.whole.as_ref().filter(|_| whole).unwrap_or(&cell.text)
            }
            None => {
                let choice = self.page.choices.get(line)?;
                [&choice.text, &choice.note].get(column).copied()?
            }
        };
        Some(unframed(text))
    }

    fn heard(&self, line: usize, column: usize) -> String {
        let text = self.text(line, column, false).unwrap_or_default();
        match self.row(line) {
            Some(row) if row.kind == RowKind::Unclear && column == 0 => {
                format!("{} {text}", self.unclear)
            }
            _ => text,
        }
    }

    fn shown_text(&self, line: usize, column: usize) -> Option<Shown<'_>> {
        let colours = &self.look.colours;
        let columns = self.columns();
        let kind = columns.get(column)?.kind;
        let to_the_end = kind == ColumnKind::Number;
        let Some(row) = self.row(line) else {
            let choice = self.page.choices.get(line)?;
            let (text, ink) = [(&choice.text, colours.text), (&choice.note, colours.dim)]
                .get(column)
                .copied()?;
            return Some(Shown {
                text: text.into(),
                ink,
                font: Font::Body,
                to_the_end,
                with_sign: false,
            });
        };
        let cell = row.cells.get(column)?;
        let is_a_note = is_note(&columns, column);
        Some(Shown {
            text: match cell.ours {
                true => cell.text.as_str().into(),
                false => isolated(&cell.text).into(),
            },
            ink: if cell.ours && !is_a_note {
                colours.dim
            } else {
                colours.text
            }, // nobody may take "(empty)" for a value
            font: match cell.ours {
                true => Font::Body,
                false => font_of_column(kind),
            },
            to_the_end,
            with_sign: is_a_note && row.kind == RowKind::Unclear,
        })
    }

    /// Where a cell stands and where its text does. `None`: no such column.
    fn areas(&self, row: Area, column: usize) -> Option<(Area, Area)> {
        let widths = &self.widths.borrow().columns;
        let width = *widths.get(column)?;
        let x = row.x + widths.iter().take(column).sum::<i32>();
        let px = |points| self.look.scale.px(points);
        let before = px(in_front_of_a_cell(column));
        let text = Area::new(
            x + before,
            row.y,
            (width - before - px(PADDING)).max(0),
            row.h,
        );
        Some((Area::new(x, row.y, width, row.h), text))
    }

    // ---- drawing ----

    fn draw_line(&self, dc: HDC, line: usize) {
        let Some(area) = self.area_of(line) else {
            return;
        };
        let area = Area::new(
            area.x,
            area.y,
            area.w.max(client_area(self.handle).w),
            area.h,
        );
        let colours = &self.look.colours;
        let selected = self.has_state(line, LVIS_SELECTED);
        draw::fill(
            dc,
            area,
            &self
                .look
                .brush(if selected { colours.row } else { colours.pane }),
        );
        match self.row(line) {
            Some(row) if row.kind == RowKind::Group => self.draw_group(dc, area, row, selected),
            _ => (0..self.columns().len())
                .for_each(|column| self.draw_cell(dc, area, (line, column), selected)),
        }
        if self.has_state(line, LVIS_FOCUSED) && self.shows_the_focus() {
            // SAFETY: draws a line of points into the page that Windows has given us
            let _ = unsafe { DrawFocusRect(dc, &draw::rect(area)) };
        }
    }

    fn draw_cell(&self, dc: HDC, row: Area, at: (usize, usize), selected: bool) {
        let (Some(shown), Some((_, mut place))) =
            (self.shown_text(at.0, at.1), self.areas(row, at.1))
        else {
            return;
        };
        if shown.with_sign {
            let (size, gap) = (
                self.look.scale.px(WARNING),
                self.look.scale.px(BEHIND_A_WARNING),
            );
            if let Some(sign) = self.look.sign(Shape::Warning, size) {
                sign.draw(
                    dc,
                    Area::new(place.x, place.y + (place.h - size) / 2, size, size),
                );
            }
            place.x += size + gap;
            place.w = (place.w - size - gap).max(0);
        }
        let ink = draw::colour(self.look.colours.in_a_row(shown.ink, selected));
        let how = How::Line {
            to_the_end: shown.to_the_end,
        };
        draw::text(
            dc,
            self.look.fonts.get(shown.font),
            ink,
            &shown.text,
            place,
            how,
        );
    }

    /// The words, and a thin line from there to the end.
    fn draw_group(&self, dc: HDC, area: Area, row: &Row, selected: bool) {
        let px = |points| self.look.scale.px(points);
        let title = row.cells.first().map_or("", |cell| cell.text.as_str());
        let colours = &self.look.colours;
        let width = client_area(self.handle).w - 2 * px(8);
        let place = Area::new(area.x + px(8), area.y, width, area.h);
        let ink = draw::colour(colours.in_a_row(colours.group, selected));
        draw::text(
            dc,
            self.look.fonts.get(Font::Body),
            ink,
            title,
            place,
            How::Line { to_the_end: false },
        );
        let start = place.x + self.look.ruler.measure(Font::Body, title, UNBOUNDED).0 + px(9);
        if start < place.end() {
            let line = Area::new(start, area.y + area.h / 2, place.end() - start, px(1));
            draw::fill(dc, line, &self.look.brush(colours.group_line));
        }
    }

    /// The dark theme of Windows draws the lines between the columns down to the end of the list, where there is nothing to part.
    fn clear_below_the_lines(&self, dc: HDC) {
        let Some(last) = self
            .count()
            .checked_sub(1)
            .and_then(|last| self.area_of(last))
        else {
            return;
        };
        let inside = client_area(self.handle);
        let rest = Area::new(0, last.bottom(), inside.w, inside.h - last.bottom());
        if rest.h > 0 {
            draw::fill(dc, rest, &self.look.brush(self.look.colours.pane));
        }
    }

    fn shows_the_focus(&self) -> bool {
        // SAFETY: asks for a handle and compares it
        let has_it = unsafe { GetFocus() } == self.handle;
        has_it && send(self.handle, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize == 0
    }

    fn draw_header(&self, draw: &NMCUSTOMDRAW) -> u32 {
        let area = client_area(draw.hdr.hwndFrom);
        let line = self.look.scale.px(1);
        let colour = self.look.colours.list_line;
        match draw.dwDrawStage {
            CDDS_PREPAINT => {
                draw::fill(draw.hdc, area, &self.look.brush(self.look.colours.pane));
                draw::fill(
                    draw.hdc,
                    Area::new(0, area.h - line, area.w, line),
                    &self.look.brush(colour),
                );
                CDRF_NOTIFYITEMDRAW
            }
            CDDS_ITEMPREPAINT => {
                let columns = self.columns();
                let (Some(column), Some((cell, place))) = (
                    columns.get(draw.dwItemSpec),
                    self.areas(area, draw.dwItemSpec),
                ) else {
                    return CDRF_SKIPDEFAULT;
                };
                let ink = draw::colour(self.look.colours.text);
                let how = How::Line {
                    to_the_end: column.kind == ColumnKind::Number,
                };
                let place = Area {
                    h: area.h - line,
                    ..place
                };
                draw::text(
                    draw.hdc,
                    self.look.fonts.get(Font::Body),
                    ink,
                    &column.title,
                    place,
                    how,
                );
                if draw.dwItemSpec + 1 < columns.len() {
                    let end = Area::new(cell.end() - line, 0, line, area.h);
                    draw::fill(draw.hdc, end, &self.look.brush(colour));
                }
                CDRF_SKIPDEFAULT
            }
            _ => CDRF_DODEFAULT,
        }
    }

    // ---- messages ----

    /// What the list tells its window. -> the answer for Windows, and what the person has done.
    pub fn on_notify(&self, lparam: LPARAM) -> (Option<isize>, Option<Done>) {
        // SAFETY: each of these notices comes with the structure that Microsoft names for its code, and it lives until we answer
        unsafe {
            let head = &*(lparam.0 as *const NMHDR);
            match head.code {
                LVN_GETDISPINFOW => self.tell(&mut (*(lparam.0 as *mut NMLVDISPINFOW)).item),
                NM_CUSTOMDRAW => {
                    let draw = &*(lparam.0 as *const NMCUSTOMDRAW);
                    return (Some(self.on_draw(draw) as isize), None);
                }
                LVN_ODFINDITEMW => return (Some(-1), None), // letters do not jump: they belong to the search box
                LVN_ITEMCHANGED => {
                    return (None, self.on_change(&*(lparam.0 as *const NMLISTVIEW)));
                }
                NM_DBLCLK => {
                    let line = usize::try_from((*(lparam.0 as *const NMITEMACTIVATE)).iItem);
                    return (None, line.ok().map(Done::Opened));
                }
                NM_RETURN => return (None, self.line_to_open().map(Done::Opened)),
                LVN_KEYDOWN => self.on_key(VIRTUAL_KEY((*(lparam.0 as *const NMLVKEYDOWN)).wVKey)),
                _ => {}
            }
        }
        (None, None)
    }

    fn on_draw(&self, draw: &NMCUSTOMDRAW) -> u32 {
        match draw.dwDrawStage {
            CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT,
            CDDS_ITEMPREPAINT => {
                self.draw_line(draw.hdc, draw.dwItemSpec);
                CDRF_SKIPDEFAULT
            }
            CDDS_POSTPAINT => {
                self.clear_below_the_lines(draw.hdc);
                CDRF_DODEFAULT
            }
            _ => CDRF_DODEFAULT,
        }
    }

    fn on_change(&self, change: &NMLISTVIEW) -> Option<Done> {
        let wanted = LVIS_FOCUSED.0 | LVIS_SELECTED.0;
        let is_new = change.uNewState & wanted == wanted && change.uOldState & wanted != wanted;
        let line = usize::try_from(change.iItem).ok()?;
        (is_new && !self.filling.get()).then_some(Done::Selected(line))
    }

    fn on_key(&self, key: VIRTUAL_KEY) {
        // SAFETY: asks for the state of a key
        if key == VK_A && unsafe { GetKeyState(VK_CONTROL.0.into()) } < 0 {
            self.set_state(usize::MAX, LVIS_SELECTED, true);
        }
    }

    /// Enter belongs to the list only on a line that is waiting for an answer, and in the list of files. Everywhere else it presses the main button.
    fn line_to_open(&self) -> Option<usize> {
        let line = self.next(-1, LVNI_FOCUSED).filter(|_| !self.of_choices)?;
        let is_open = self
            .row(line)
            .is_some_and(|row| row.kind == RowKind::Unclear);
        (is_open || opens_every_line(&self.page)).then_some(line)
    }

    fn tell(&self, item: &mut LVITEMW) {
        if item.mask.contains(LVIF_IMAGE) {
            item.iImage = I_IMAGENONE;
        }
        if !item.mask.contains(LVIF_TEXT) || item.pszText.is_null() || item.cchTextMax < 1 {
            return;
        }
        let text = self.heard(item.iItem.max(0) as usize, item.iSubItem.max(0) as usize);
        // SAFETY: Windows says how many letters there is room for
        let room =
            unsafe { std::slice::from_raw_parts_mut(item.pszText.0, item.cchTextMax as usize) };
        copy_into(room, &text);
    }

    /// While the mouse rests on a value that is cut, the whole one is shown.
    fn on_mouse(&self, at: POINT) {
        let mut hit = LVHITTESTINFO {
            pt: at,
            ..Default::default()
        };
        send_to(self.handle, LVM_SUBITEMHITTEST, 0, &mut hit);
        let cell = usize::try_from(hit.iItem)
            .ok()
            .zip(usize::try_from(hit.iSubItem).ok());
        if self.hovered.replace(cell) == cell {
            return;
        }
        let Some(tip) = &self.tip else { return };
        let known = cell.and_then(|(line, column)| {
            let areas = self.areas(self.area_of(line)?, column)?;
            Some((areas.0, self.whole_if_cut(line, column, areas.1.w)?))
        });
        match known {
            Some((area, text)) => tip.moves_to(area, &text),
            None => tip.moves_to(Area::default(), ""),
        }
    }

    fn whole_if_cut(&self, line: usize, column: usize, room: i32) -> Option<String> {
        if self.row(line).is_some_and(|row| row.kind == RowKind::Group) {
            return None;
        }
        let shown = self.shown_text(line, column)?;
        let whole = self
            .row(line)
            .and_then(|row| row.cells.get(column)?.whole.as_deref());
        let is_cut = whole.is_some()
            || self
                .look
                .ruler
                .measure(shown.font, &shown.text, UNBOUNDED)
                .0
                > room;
        is_cut.then(|| whole.map_or(shown.text.into_owned(), isolated))
    }

    fn on_message(&self, message: u32, number: usize, lparam: LPARAM) -> Option<isize> {
        match message {
            WM_NOTIFY => {
                // SAFETY: a notice always comes with this head, and the one for drawing with the larger structure
                let draw = unsafe {
                    let head = &*(lparam.0 as *const NMHDR);
                    let is_ours =
                        head.code == NM_CUSTOMDRAW && head.hwndFrom == header_of(self.handle); // the yellow window sends the same
                    is_ours.then(|| &*(lparam.0 as *const NMCUSTOMDRAW))
                };
                draw.map(|draw| self.draw_header(draw) as isize)
            }
            WM_GETDLGCODE
                if number == usize::from(VK_RETURN.0) && self.line_to_open().is_some() =>
            {
                Some(DLGC_WANTMESSAGE as isize)
            }
            WM_MOUSEMOVE => {
                let part = |shift: u32| i32::from((lparam.0 >> shift) as i16);
                self.on_mouse(POINT {
                    x: part(0),
                    y: part(16),
                });
                None
            }
            _ => None,
        }
    }
}

/// As much of the text as there is room for, never half a letter, and a zero at the end.
fn copy_into(room: &mut [u16], text: &str) {
    let mut used = 0;
    for letter in text.chars() {
        if used + letter.len_utf16() >= room.len() {
            break;
        }
        for (place, unit) in room[used..]
            .iter_mut()
            .zip(letter.encode_utf16(&mut [0; 2]))
        {
            *place = *unit;
        }
        used += letter.len_utf16();
    }
    if let Some(end) = room.get_mut(used) {
        *end = 0;
    }
}

extern "system" fn on_list_message(
    handle: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let list = shown().filter(|list| list.handle == handle);
    match list.and_then(|list| list.on_message(message, wparam.0, lparam)) {
        Some(answer) => LRESULT(answer),
        // SAFETY: the message as it came
        None => unsafe { hand_on(handle, Some(on_list_message), message, wparam, lparam) },
    }
}

extern "system" fn on_header_message(
    handle: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: the message as it came
    let answer = unsafe { hand_on(handle, Some(on_header_message), message, wparam, lparam) };
    if message == HDM_LAYOUT
        && let Some(list) = shown()
    {
        let high = list.look.scale.px(HEADER);
        // SAFETY: this message comes with this structure, and Windows has just filled the two that it points to
        unsafe {
            let layout = &*(lparam.0 as *const HDLAYOUT);
            if let (Some(place), Some(rest)) = (layout.pwpos.as_mut(), layout.prc.as_mut()) {
                place.cy = high;
                rest.top = high;
            }
        }
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::copy_into;

    #[test]
    fn a_text_that_is_too_long_ends_with_a_whole_letter() {
        let copied = |size: usize, text: &str| {
            let mut room = vec![7; size];
            copy_into(&mut room, text);
            room
        };
        assert_eq!(copied(4, "ab"), [97, 98, 0, 7]);
        assert_eq!(copied(3, "abc"), [97, 98, 0]);
        assert_eq!(copied(3, "a\u{1f600}"), [97, 0, 7]); // half of the last sign would be another one
        assert_eq!(copied(1, "a"), [0]);
    }
}
