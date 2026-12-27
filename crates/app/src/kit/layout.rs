//! Where everything of a page stands: a function of the page and the scale. It asks no screen and no window. So a test can say on every PC that a text does not
//! fit, and a screen with 100 percent can make the pictures for 200.
//!
//! All places are counted from the side where reading begins: from the left in English, from the right in Arabic. Windows mirrors them.

use nomangle_flow::page::{Column, ColumnKind, Form, List, Page, RowKind, Sign, Text, Tone, id};

/// A place inside the window, in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Area {
        Area { x, y, w, h }
    }
    pub fn end(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    fn meets(self, other: Area) -> bool {
        self.x < other.end()
            && other.x < self.end()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// How many pixels an inch has: 96 at 100 percent. The design counts in points, and a point is a pixel at 100 percent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Scale(pub i32);

impl Scale {
    pub fn px(self, points: i32) -> i32 {
        (points * self.0 + 48) / 96
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Font {
    Body,
    Strong,
    Headline, // also the first line of an answer
    Large,    // a line of the person's file among the alphabets: every letter must be seen well
    Code,
}

/// Wider than any screen: the text stays in one line.
pub const UNBOUNDED: i32 = 1 << 20;

/// Measures as the window draws.
pub trait Ruler {
    /// Width and height of a text in which no line is wider than `width`.
    fn measure(&self, font: Font, text: &str, width: i32) -> (i32, i32);
}

/// One control of the window. The number says which of the `lines`, `answers` and so on of the page it shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    Headline,
    Line(usize),
    LineLink(usize),
    Excerpt,
    Choice(usize),
    ChoiceNote(usize),
    Choices, // all of them in one box that scrolls
    Answer(usize),
    Search,
    List,
    Small(usize),
    SmallLink(usize),
    Tick,
    Foot(usize),
    LanguageName,
    Language,
    Button(usize),
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Layout {
    pub size: (i32, i32),
    /// The person cannot make the window smaller than this.
    pub least: (i32, i32),
    pub sign: Option<Area>,
    /// The small signs in front of the sentences that warn.
    pub warnings: Vec<Area>,
    /// In the order in which they are read, and in which Tab goes through them.
    pub parts: Vec<(Part, Area)>,
    /// Where the grey strip at the bottom begins.
    pub strip: Option<i32>,
    /// The thin lines above and below the list.
    pub hairlines: Vec<i32>,
}

/// The line with the titles of the columns, and every line below it.
pub const HEADER: i32 = 24;
pub const ROW: i32 = 21;
/// Inside a cell, in front of its text and behind it.
pub const PADDING: i32 = 7;
const START: i32 = 16;
const LEAST_ROWS: i32 = 5;
const MOST_ROWS: usize = 12;
/// One line of the person's file in the box with the mistake, and the ground around them.
pub const EXCERPT_LINE: i32 = 17;
/// More choices than this stand in a box that scrolls.
const MOST_CHOICES: usize = 8;
/// A line that is exactly as wide as its place may break all the same.
const RESERVE: i32 = 2;
/// The box or the round mark in front of a text, and the gap behind it.
pub const MARK: i32 = 20;
/// The small sign in front of a sentence that warns, also in a line of the list, and the gap behind it.
pub const WARNING: i32 = 14;
pub const BEHIND_A_WARNING: i32 = 5;

/// `given`: the size of the inside, when the person has changed it. Only a window with a list can use more room.
pub fn lay_out(page: &Page, ruler: &dyn Ruler, scale: Scale, given: Option<(i32, i32)>) -> Layout {
    let usual_width = scale.px(page.width.into()) - 2; // the line around the window belongs to its width
    let built = |width, list| Builder::new(page, ruler, scale, width).build(list);
    let Some(list) = &page.list else {
        let layout = built(usual_width, 0);
        let least = layout.size;
        return Layout { least, ..layout };
    };
    let high = |rows: i32| scale.px(HEADER) + rows * scale.px(ROW);
    let few = high(LEAST_ROWS);
    let least = built(usual_width, few).size;
    let layout = match given {
        None => {
            let rows = match list.search {
                Some(_) => MOST_ROWS, // else the window would jump with every letter
                None => (list.rows.len() + 1).clamp(LEAST_ROWS as usize + 1, MOST_ROWS),
            };
            built(usual_width, high(rows as i32))
        }
        Some((width, height)) => {
            let width = width.max(usual_width);
            let all_but_the_list = built(width, few).size.1 - few;
            built(width, (height - all_but_the_list).max(few))
        }
    };
    Layout { least, ..layout }
}

/// The width that a column needs.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Need {
    /// For its title, and for the longest of its numbers. A number that is cut looks like another number.
    pub least: i32,
    /// For everything in it.
    pub whole: i32,
}

pub fn needs(list: &List, ruler: &dyn Ruler, scale: Scale) -> Vec<Need> {
    let wide = |font, text: &str| ruler.measure(font, text, UNBOUNDED).0;
    let lines = || list.rows.iter().filter(|row| row.kind != RowKind::Group);
    let one_is_unclear = lines().any(|row| row.kind == RowKind::Unclear);
    let need = |(at, column): (usize, &Column)| {
        let cells = lines().filter_map(|row| row.cells.get(at));
        let longest = cells.max_by_key(|cell| cell.text.chars().count());
        let words = longest.map_or(0, |cell| wide(font_of_column(column.kind), &cell.text));
        let sign = match one_is_unclear && is_note(&list.columns, at) {
            true => scale.px(WARNING) + scale.px(BEHIND_A_WARNING),
            false => 0,
        };
        let around = scale.px(in_front_of_a_cell(at)) + scale.px(PADDING);
        let title = around + wide(Font::Body, &column.title);
        let whole = title.max(around + sign + words);
        let is_a_number = column.kind == ColumnKind::Number;
        let least = if is_a_number { whole } else { title };
        Need { least, whole }
    };
    list.columns.iter().enumerate().map(need).collect()
}

/// What both lists need: the one that a search has found, and the one that it was before.
pub fn together(found: Vec<Need>, before: &[Need]) -> Vec<Need> {
    if found.len() != before.len() {
        return found;
    }
    let larger = |(one, other): (Need, &Need)| Need {
        least: one.least.max(other.least),
        whole: one.whole.max(other.whole),
    };
    found.into_iter().zip(before).map(larger).collect()
}

pub fn font_of_column(kind: ColumnKind) -> Font {
    match kind {
        ColumnKind::New => Font::Strong,
        ColumnKind::Plain | ColumnKind::Number => Font::Body,
    }
}

/// What stands behind the new value says something about the change.
pub fn is_note(columns: &[Column], at: usize) -> bool {
    let before = columns.iter().take(at);
    before.into_iter().any(|one| one.kind == ColumnKind::New)
}

/// The first column begins below the first letter of the headline.
pub fn in_front_of_a_cell(column: usize) -> i32 {
    if column == 0 { START } else { PADDING }
}

/// The widths of the columns: together exactly as wide as the list.
pub fn column_widths(columns: &[Column], needs: &[Need], width: i32) -> Vec<i32> {
    let mut widths = by_share(columns, width);
    lend(&mut widths, needs.iter().map(|need| need.least).collect());
    lend(&mut widths, needs.iter().map(|need| need.whole).collect());
    widths
}

/// What a narrow column needs comes from those that can spare it. When they cannot spare enough, nothing moves.
fn lend(widths: &mut [i32], needed: Vec<i32>) {
    let sum = |more: fn(i32, i32) -> i32| -> i32 {
        let pairs = widths.iter().zip(&needed);
        pairs
            .map(|(wide, needed)| more(*wide, *needed).max(0))
            .sum()
    };
    let (missing, spare) = (
        sum(|wide, needed| needed - wide),
        sum(|wide, needed| wide - needed),
    );
    if missing == 0 || missing > spare {
        return;
    }
    let (mut seen, mut given) = (0, 0);
    for (wide, needed) in widths.iter_mut().zip(needed) {
        if *wide < needed {
            *wide = needed;
            continue;
        }
        seen += *wide - needed;
        let gives = missing * seen / spare - given;
        given += gives;
        *wide -= gives;
    }
}

fn by_share(columns: &[Column], width: i32) -> Vec<i32> {
    let all: i32 = columns.iter().map(|column| i32::from(column.share)).sum();
    let (mut shares, mut start) = (0, 0);
    let mut next = |column: &Column| {
        shares += i32::from(column.share);
        let end = width * shares / all.max(1);
        let wide = end - start;
        start = end;
        wide
    };
    columns.iter().map(&mut next).collect()
}

/// A sentence without its link, and the words of the link. Two controls show them, because the one for links cannot show two directions.
pub fn parted(text: &Text) -> (String, Option<&str>) {
    let Some((_, place)) = &text.link else {
        return (text.text.clone(), None);
    };
    let before = text.text.get(..place.start).unwrap_or_default().trim_end();
    let behind = text.text.get(place.end..).unwrap_or_default().trim_start();
    let gap = if before.is_empty() || behind.is_empty() {
        ""
    } else {
        " "
    };
    (
        format!("{before}{gap}{behind}"),
        text.text.get(place.clone()),
    )
}

pub fn font_of(tone: Tone) -> Font {
    match tone {
        Tone::Strong => Font::Strong,
        Tone::Plain | Tone::Quiet | Tone::Value | Tone::Warning => Font::Body,
    }
}

/// A choice with a small note at its end is a line of the person's file.
pub fn font_of_choice(note: &str) -> Font {
    if note.is_empty() {
        Font::Body
    } else {
        Font::Large
    }
}

/// The text of a button without the sign for the Alt key.
pub fn without_alt(text: &str) -> String {
    text.replace("&&", "\0").replace('&', "").replace('\0', "&")
}

struct Builder<'a> {
    page: &'a Page,
    ruler: &'a dyn Ruler,
    scale: Scale,
    width: i32,
    /// The column for the next part: where it begins and how wide it is.
    x: i32,
    w: i32,
    /// Everything above this line has its place.
    y: i32,
    layout: Layout,
}

impl<'a> Builder<'a> {
    fn new(page: &'a Page, ruler: &'a dyn Ruler, scale: Scale, width: i32) -> Self {
        let layout = Layout::default();
        Builder {
            page,
            ruler,
            scale,
            width,
            x: 0,
            w: 0,
            y: 0,
            layout,
        }
    }

    fn build(mut self, list_height: i32) -> Layout {
        match self.page.form {
            Form::Window => self.head_of_a_window(),
            Form::Question => self.head_of_a_question(),
        }
        self.sentences();
        self.beside_the_head();
        self.choices();
        if self.page.list.is_none() {
            self.small_lines();
        }
        self.answers();
        self.tick_of_its_own();
        self.end_of_the_white_part();
        if self.page.list.is_some() {
            self.list(list_height);
        }
        self.strip();
        self.layout.size = (self.width, self.y);
        self.layout
    }

    fn px(&self, points: i32) -> i32 {
        self.scale.px(points)
    }
    fn put(&mut self, part: Part, area: Area) {
        self.layout.parts.push((part, area));
    }
    fn is_window(&self) -> bool {
        self.page.form == Form::Window
    }
    fn wide(&self, font: Font, text: &str) -> i32 {
        self.ruler.measure(font, text, UNBOUNDED).0
    }
    /// The place for words that stay in one line.
    fn line(&self, font: Font, text: &str) -> (i32, i32) {
        let (w, h) = self.ruler.measure(font, text, UNBOUNDED);
        (w + RESERVE, h)
    }
    /// The place for words in this column. More than one line gets the whole column and no point more: in another width Windows would break the words elsewhere,
    /// and the height that was measured would be wrong.
    fn place(&self, font: Font, text: &str) -> (i32, i32) {
        let (w, h) = self.ruler.measure(font, text, self.w);
        let is_one_line = h == self.ruler.measure(font, "x", self.w).1;
        (if is_one_line { w + RESERVE } else { self.w }, h)
    }

    // ---- the white part ----

    fn head_of_a_window(&mut self) {
        let side = self.px(16);
        (self.x, self.w, self.y) = (side, self.width - 2 * side, self.px(9));
        self.w -= self.room_beside_the_head();
        match self.page.sign {
            Sign::None => self.headline(),
            Sign::Ours => self.large_sign(),
            _ => {
                self.sign(1);
                self.headline();
            }
        }
    }

    fn head_of_a_question(&mut self) {
        let side = self.px(14);
        (self.x, self.w, self.y) = (side, self.width - 2 * side, self.px(11));
        self.sign(0);
        self.headline();
    }

    /// The sign stands at the start, and everything that follows stands beside it.
    fn sign(&mut self, lower: i32) {
        let (size, gap) = (self.px(32), self.px(if self.is_window() { 12 } else { 10 }));
        let (x, y) = (self.x, self.y + self.px(lower));
        self.layout.sign = Some(Area::new(x, y, size, size));
        self.x += size + gap;
        self.w -= size + gap;
    }

    /// The first window: the headline beside the middle of a larger sign, and everything else below both.
    fn large_sign(&mut self) {
        let (size, gap, y) = (self.px(40), self.px(14), self.y + self.px(5));
        let x = self.x + size + gap;
        let (w, h) = (self.w - size - gap, self.px(21));
        let h = self
            .ruler
            .measure(Font::Headline, &self.page.headline, w)
            .1
            .max(h);
        self.layout.sign = Some(Area::new(self.x, y, size, size));
        let headline = Area::new(x, y + ((size - h) / 2).max(0), w, h);
        self.put(Part::Headline, headline);
        self.y = headline.bottom().max(y + size);
    }

    fn headline(&mut self) {
        let h = self
            .ruler
            .measure(Font::Headline, &self.page.headline, self.w)
            .1;
        self.put(Part::Headline, Area::new(self.x, self.y, self.w, h));
        self.y += h;
    }

    /// The search box, or the choice of the language in a window with a list: at the end of the first lines.
    fn room_beside_the_head(&self) -> i32 {
        let page = self.page;
        match (&page.list, &page.language) {
            (Some(list), _) if list.search.is_some() => self.px(190 + 16),
            (Some(_), Some((name, _))) => self.language_width(name) + self.px(16),
            _ => 0,
        }
    }

    fn beside_the_head(&mut self) {
        let Some(list) = &self.page.list else { return };
        let (end, h) = (self.width - self.px(16), self.px(24));
        if list.search.is_some() {
            let w = self.px(190);
            self.put(Part::Search, Area::new(end - w, self.y - h, w, h));
        } else if let Some((name, _)) = &self.page.language {
            let x = end - self.language_width(name);
            self.language(name, x, self.px(9));
        }
    }

    fn language_width(&self, name: &str) -> i32 {
        self.wide(Font::Body, name) + self.px(8 + 112)
    }

    fn language(&mut self, name: &str, x: i32, y: i32) {
        let (w, h) = self.line(Font::Body, name);
        let row = self.px(24);
        self.put(Part::LanguageName, Area::new(x, y + (row - h) / 2, w, h));
        let box_at = x + self.language_width(name) - self.px(112);
        self.put(Part::Language, Area::new(box_at, y, self.px(112), row));
    }

    fn sentences(&mut self) {
        let page = self.page;
        for (at, line) in page.lines.iter().enumerate() {
            if at + 1 == page.lines.len() {
                self.excerpt();
            }
            self.y += self.px(self.gap_above(at));
            let sign = if line.tone == Tone::Warning {
                self.warning()
            } else {
                0
            };
            (self.x, self.w) = (self.x + sign, self.w - sign);
            self.sentence(line, Part::Line(at), Part::LineLink(at));
            (self.x, self.w) = (self.x - sign, self.w + sign);
        }
        if page.lines.is_empty() {
            self.excerpt();
        }
    }

    fn gap_above(&self, at: usize) -> i32 {
        let is_value = |at: usize| {
            self.page
                .lines
                .get(at)
                .is_some_and(|line| line.tone == Tone::Value)
        };
        match (self.page.form, at) {
            (_, 1..) if is_value(at) && is_value(at - 1) => 3,
            (Form::Window, 0) if self.page.sign == Sign::Ours => 11,
            (Form::Window, 0) => 5,
            (Form::Window, _) => 6,
            (Form::Question, 0) => 8,
            (Form::Question, _) => 9,
        }
    }

    /// The small sign beside the first line of the next sentence. -> how much of its width it takes
    fn warning(&mut self) -> i32 {
        let size = self.px(WARNING);
        let line = self.ruler.measure(Font::Body, "x", self.w).1;
        let sign = Area::new(self.x, self.y + (line - size) / 2, size, size);
        self.layout.warnings.push(sign);
        size + self.px(BEHIND_A_WARNING)
    }

    /// The words, and the link behind the last one. When there is no room for it, it stands below.
    fn sentence(&mut self, text: &Text, words_part: Part, link_part: Part) {
        let (words, link) = parted(text);
        let font = font_of(text.tone);
        let mut behind = 0;
        if !words.is_empty() {
            let (w, h) = self.place(font, &words);
            self.put(words_part, Area::new(self.x, self.y, w, h));
            self.y += h;
            behind = self.last_line(font, &words, h) + self.space(font);
        }
        let Some(link) = link else { return };
        let (w, h) = self.place(font, link);
        if behind > 0 && behind + w <= self.w {
            self.put(link_part, Area::new(self.x + behind, self.y - h, w, h));
        } else {
            self.put(link_part, Area::new(self.x, self.y, w, h));
            self.y += h;
        }
    }

    /// How far the last line of a text reaches that is `high` in all. Windows fills one line after the other, so the last one begins with the word that
    /// makes the text as high as it is.
    fn last_line(&self, font: Font, text: &str, high: i32) -> i32 {
        let mut start = 0;
        if high > self.ruler.measure(font, "x", self.w).1 {
            for (at, _) in text.match_indices(' ') {
                if self.ruler.measure(font, &text[..at], self.w).1 == high {
                    break;
                }
                start = at + 1;
            }
        }
        self.wide(font, &text[start..])
    }

    fn space(&self, font: Font) -> i32 {
        self.wide(font, "n n") - self.wide(font, "nn")
    }

    fn excerpt(&mut self) {
        let lines = self.page.excerpt.len() as i32;
        if lines == 0 {
            return;
        }
        self.y += self.px(9);
        let h = lines * self.px(EXCERPT_LINE) + self.px(2 * 6) + 2;
        self.put(Part::Excerpt, Area::new(self.x, self.y, self.w, h));
        self.y += h;
    }

    fn choices(&mut self) {
        let choices = &self.page.choices;
        if choices.is_empty() {
            return;
        }
        self.y += self.px(12);
        if choices.len() > MOST_CHOICES {
            let h = MOST_CHOICES as i32 * self.px(ROW) + 2;
            self.put(Part::Choices, Area::new(self.x, self.y, self.w, h));
            self.y += h;
            return;
        }
        for (at, choice) in choices.iter().enumerate() {
            self.y += if at > 0 { self.px(9) } else { 0 };
            let (note_width, note_height) = match choice.note.as_str() {
                "" => (0, 0),
                note => self.ruler.measure(Font::Body, note, self.w),
            };
            let gap = if note_width > 0 { self.px(16) } else { 0 };
            let w = self.w - note_width - gap;
            let font = font_of_choice(&choice.note);
            let h = self.ruler.measure(font, &choice.text, w - self.px(MARK)).1;
            self.put(Part::Choice(at), Area::new(self.x, self.y, w, h));
            if note_width > 0 {
                let (x, y) = (self.x + self.w - note_width, self.y + (h - note_height) / 2);
                self.put(
                    Part::ChoiceNote(at),
                    Area::new(x, y, note_width + RESERVE, note_height),
                );
            }
            self.y += h;
        }
    }

    /// Without a list the small lines stand below the choices.
    fn small_lines(&mut self) {
        for (at, line) in self.page.small.iter().enumerate() {
            self.y += self.px(9);
            self.sentence(line, Part::Small(at), Part::SmallLink(at));
        }
    }

    fn answers(&mut self) {
        if self.page.answers.is_empty() {
            return;
        }
        let out = self.px(if self.is_window() { 12 } else { 4 }); // so that the arrows, not the frames, stand below the text
        self.y += self.px(9);
        for (at, answer) in self.page.answers.iter().enumerate() {
            let w = self.w + 2 * out;
            let h = answer_height(&answer.text, &answer.note, w, self.ruler, self.scale);
            self.put(Part::Answer(at), Area::new(self.x - out, self.y, w, h));
            self.y += h;
        }
    }

    /// The box, when the start of the last line belongs to links.
    fn tick_of_its_own(&mut self) {
        if self.page.list.is_some() || self.page.foot.is_empty() || self.page.tick.is_none() {
            return;
        }
        self.y += self.px(if self.is_window() { 13 } else { 12 });
        let (w, h) = self.tick_size(self.w);
        self.put(Part::Tick, Area::new(self.x, self.y, w, h));
        self.y += h;
    }

    fn tick_size(&self, room: i32) -> (i32, i32) {
        let text = self
            .page
            .tick
            .as_ref()
            .map_or(String::new(), |tick| without_alt(&tick.text));
        let (w, h) = self.ruler.measure(Font::Body, &text, room - self.px(MARK));
        (w + self.px(MARK), h)
    }

    fn end_of_the_white_part(&mut self) {
        let below = match (self.page.form, self.page.sign) {
            (Form::Question, _) | (_, Sign::Ours) => 14,
            _ if self.page.list.is_some() => 12,
            _ => 16,
        };
        let sign = self.layout.sign.map_or(0, Area::bottom);
        self.y = self.y.max(sign) + self.px(below);
    }

    // ---- the list ----

    fn list(&mut self, h: i32) {
        let hair = self.px(1);
        self.layout.hairlines.push(self.y);
        self.y += hair;
        self.put(Part::List, Area::new(0, self.y, self.width, h));
        self.y += h;
        self.layout.hairlines.push(self.y);
        self.y += hair + self.px(7);
        self.below_the_list();
        self.y += self.px(8);
    }

    /// At the start the small lines, or the box of the selected line. At the end the link that belongs to the list.
    fn below_the_list(&mut self) {
        let small = &self.page.small;
        let link_at_the_end = small.last().filter(|text| parted(text).0.is_empty());
        let others = small.len() - usize::from(link_at_the_end.is_some());
        let top = self.y;
        let link = link_at_the_end.and_then(|text| parted(text).1);
        let (link_width, link_height) = link.map_or((0, 0), |link| {
            self.ruler.measure(Font::Body, link, self.width)
        });
        self.x = self.px(16);
        self.w = self.width
            - 2 * self.px(16)
            - if link_width > 0 {
                link_width + self.px(16)
            } else {
                0
            };
        if self.page.tick.is_some() && !self.page.foot.is_empty() {
            let (w, h) = self.tick_size(self.w);
            self.put(Part::Tick, Area::new(self.x, self.y, w, h));
            self.y += h;
        }
        for (at, line) in small.iter().take(others).enumerate() {
            self.y += if self.y > top { self.px(3) } else { 0 };
            self.sentence(line, Part::Small(at), Part::SmallLink(at));
        }
        self.y = self.y.max(top + link_height);
        if link_width > 0 {
            let (x, y) = (self.width - self.px(16) - link_width, self.y - link_height);
            self.put(
                Part::SmallLink(others),
                Area::new(x, y, link_width + RESERVE, link_height),
            );
        }
    }

    // ---- the grey strip ----

    fn strip(&mut self) {
        let page = self.page;
        let tick = page.tick.is_some() && page.foot.is_empty();
        let language = page.language.as_ref().filter(|_| page.list.is_none());
        if page.buttons.is_empty() && page.foot.is_empty() && !tick && language.is_none() {
            return;
        }
        self.layout.strip = Some(self.y);
        self.y += self.px(1) + self.px(10);
        let side = self.px(14);
        let at_the_end = self.end_of_the_strip(language.map(|(name, _)| name.as_str()));
        let room = self.width - 2 * side - at_the_end;
        let (wanted, may_break) = match tick {
            true => (self.tick_size(UNBOUNDED).0, room > self.px(160)),
            false => (self.foot_width(), false),
        };
        if wanted > room && !may_break {
            self.start_of_the_strip(tick, self.width - 2 * side, 0);
            self.y += self.px(8);
            self.place_the_end(language.map(|(name, _)| name.as_str()), at_the_end);
        } else {
            let top = self.y;
            self.start_of_the_strip(tick, room, self.px(24));
            let row = self.y - top;
            self.y = top + (row - self.px(24)) / 2;
            self.place_the_end(language.map(|(name, _)| name.as_str()), at_the_end);
            self.y = self.y.max(top + row);
        }
        self.y += self.px(10);
    }

    /// The width of the language and of the buttons, with the gaps in front of them.
    fn end_of_the_strip(&self, language: Option<&str>) -> i32 {
        let gap = self.px(8);
        let buttons: i32 = self
            .page
            .buttons
            .iter()
            .map(|button| self.button_width(&button.text) + gap)
            .sum();
        buttons + language.map_or(0, |name| self.language_width(name) + gap)
    }

    fn place_the_end(&mut self, language: Option<&str>, wide: i32) {
        let gap = self.px(8);
        let mut x = self.width - self.px(14) - wide + gap;
        if let Some(name) = language {
            self.language(name, x, self.y);
            x += self.language_width(name) + gap;
        }
        for (at, button) in self.page.buttons.iter().enumerate() {
            let (w, h) = (self.button_width(&button.text), self.px(24));
            self.put(Part::Button(at), Area::new(x, self.y, w, h));
            x += w + gap;
        }
        self.y += self.px(24);
    }

    fn button_width(&self, text: &str) -> i32 {
        let words = self.wide(Font::Body, &without_alt(text));
        (words + self.px(2 * 13) + 2).max(self.px(80))
    }

    fn foot_item_width(&self, at: usize) -> i32 {
        let Some(button) = self.page.foot.get(at) else {
            return 0;
        };
        match button.id {
            id::SHOW_IN_FOLDER => self.button_width(&button.text),
            _ => self.wide(Font::Body, &without_alt(&button.text)),
        }
    }

    fn foot_width(&self) -> i32 {
        let items = self.page.foot.len();
        let gaps = self.px(22) * (items as i32 - 1).max(0);
        (0..items).map(|at| self.foot_item_width(at)).sum::<i32>() + gaps
    }

    /// The box or the links, in the middle of a line that is at least `row` high.
    fn start_of_the_strip(&mut self, tick: bool, room: i32, row: i32) {
        let mut x = self.px(14);
        let line = self.ruler.measure(Font::Body, "x", room).1;
        let mut high = row.max(line);
        if tick {
            let (w, h) = self.tick_size(room);
            high = high.max(h);
            self.put(Part::Tick, Area::new(x, self.y + (high - h) / 2, w, h));
        }
        for (at, button) in self.page.foot.iter().enumerate() {
            let w = self.foot_item_width(at);
            let (more, h) = match button.id {
                id::SHOW_IN_FOLDER => (0, self.px(24)),
                _ => (RESERVE, line),
            };
            high = high.max(h);
            let area = Area::new(x, self.y + (high - h) / 2, w + more, h);
            self.put(Part::Foot(at), area);
            x += w + self.px(22);
        }
        self.y += high;
    }
}

/// Where the arrow, the text and the note of an answer stand inside it.
pub struct InsideAnswer {
    pub arrow: Area,
    pub text: Area,
    pub note: Area,
}

pub fn inside_answer(
    text: &str,
    note: &str,
    w: i32,
    ruler: &dyn Ruler,
    scale: Scale,
) -> InsideAnswer {
    let (x, y) = (scale.px(1 + 11), scale.px(1 + 7));
    let arrow = Area::new(x, y + scale.px(3), scale.px(16), scale.px(16));
    let start = arrow.end() + scale.px(9);
    let room = w - start - scale.px(11 + 1);
    let high = |font, text: &str| {
        if text.is_empty() {
            0
        } else {
            ruler.measure(font, text, room).1
        }
    };
    let text = Area::new(start, y, room, high(Font::Headline, text));
    let note = Area::new(
        start,
        text.bottom() + scale.px(1),
        room,
        high(Font::Body, note),
    );
    InsideAnswer { arrow, text, note }
}

fn answer_height(text: &str, note: &str, w: i32, ruler: &dyn Ruler, scale: Scale) -> i32 {
    let inside = inside_answer(text, note, w, ruler, scale);
    let end = if note.is_empty() {
        inside.text
    } else {
        inside.note
    };
    end.bottom() + scale.px(8 + 1)
}

/// What a person could not read in this window: a text that is larger than its place, two parts on top of each other, a part outside. An empty line is a mistake
/// too: the words stand in less lines than their place was made for.
pub fn problems(page: &Page, layout: &Layout, ruler: &dyn Ruler, scale: Scale) -> Vec<String> {
    let mut found = Vec::new();
    let inside = Area::new(0, 0, layout.size.0, layout.size.1);
    for (at, (part, area)) in layout.parts.iter().enumerate() {
        if area.x < 0 || area.y < 0 || area.end() > inside.w || area.bottom() > inside.h {
            found.push(format!("{part:?} stands outside: {area:?} in {inside:?}"));
        }
        if let Some((font, text)) = text_of(page, *part) {
            let mark = match part {
                Part::Tick | Part::Choice(_) => scale.px(MARK),
                Part::Button(_) => scale.px(2 * 6),
                _ => 0,
            };
            let (w, h) = ruler.measure(font, &text, area.w - mark);
            let line = ruler.measure(font, "x", area.w).1;
            if area.h >= h + line {
                found.push(format!("{part:?} has an empty line: {text}"));
            }
            if w > area.w - mark || h > area.h {
                found.push(format!(
                    "{part:?} needs {w} x {h} and has {} x {}: {text}",
                    area.w - mark,
                    area.h
                ));
            }
        }
        for (other, there) in &layout.parts[at + 1..] {
            let a_sentence_and_its_link = match (part, other) {
                (Part::Line(words), Part::LineLink(link))
                | (Part::Small(words), Part::SmallLink(link)) => words == link,
                _ => false,
            };
            if area.meets(*there) && !a_sentence_and_its_link {
                found.push(format!("{part:?} and {other:?} meet: {area:?}, {there:?}"));
            }
        }
    }
    found
}

/// The text of a part that has only one, as it is seen.
pub fn text_of(page: &Page, part: Part) -> Option<(Font, String)> {
    let words = |text: Option<&Text>| text.map(|text| (font_of(text.tone), parted(text).0));
    let link = |text: Option<&Text>| {
        text.and_then(|text| Some((font_of(text.tone), parted(text).1?.to_owned())))
    };
    match part {
        Part::Headline => Some((Font::Headline, page.headline.clone())),
        Part::Line(at) => words(page.lines.get(at)),
        Part::LineLink(at) => link(page.lines.get(at)),
        Part::Small(at) => words(page.small.get(at)),
        Part::SmallLink(at) => link(page.small.get(at)),
        Part::Choice(at) => {
            let choice = page.choices.get(at)?;
            Some((font_of_choice(&choice.note), choice.text.clone()))
        }
        Part::ChoiceNote(at) => Some((Font::Body, page.choices.get(at)?.note.clone())),
        Part::Tick => Some((Font::Body, without_alt(&page.tick.as_ref()?.text))),
        Part::Foot(at) => Some((Font::Body, without_alt(&page.foot.get(at)?.text))),
        Part::Button(at) => Some((Font::Body, without_alt(&page.buttons.get(at)?.text))),
        Part::LanguageName => Some((Font::Body, page.language.as_ref()?.0.clone())),
        Part::Answer(_)
        | Part::Excerpt
        | Part::Choices
        | Part::Search
        | Part::List
        | Part::Language => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nomangle_flow::page::{NAMES, Page, id};
    use nomangle_flow::samples;
    use nomangle_flow::world::Lang;

    /// Every letter is half as wide as the line is high. Rough, but the same on every PC.
    struct Rough(Scale);

    impl Ruler for Rough {
        fn measure(&self, font: Font, text: &str, width: i32) -> (i32, i32) {
            let line = self.0.px(match font {
                Font::Body | Font::Strong => 15,
                Font::Headline => 21,
                Font::Large => 20,
                Font::Code => 17,
            });
            in_lines(text, line * 2 / 5, line, width)
        }
    }

    /// Every letter is one point wide, so that a whole word fits into two.
    struct Narrow;

    impl Ruler for Narrow {
        fn measure(&self, _: Font, text: &str, width: i32) -> (i32, i32) {
            in_lines(text, 1, 15, width)
        }
    }

    fn in_lines(text: &str, letter: i32, line: i32, width: i32) -> (i32, i32) {
        let (mut lines, mut used, mut widest) = (1, 0, 0);
        for word in text.split(' ') {
            let word = letter * word.chars().count() as i32;
            if used > 0 && used + letter + word > width {
                lines += 1;
                used = 0;
            }
            used += word + if used > 0 { letter } else { 0 };
            widest = widest.max(used);
        }
        (widest, lines * line)
    }

    fn every_page() -> impl Iterator<Item = (String, Page)> {
        let named = NAMES.into_iter().chain(samples::MORE).flat_map(|name| {
            let page = move |lang| samples::page(name, lang).or_else(|| samples::more(name, lang));
            let page = move |lang| page(lang).expect("a page");
            Lang::ALL.map(|lang| (format!("{name}, {}", lang.name()), page(lang)))
        });
        named.chain(Lang::ALL.map(|lang| (format!("hard, {}", lang.name()), samples::hard(lang))))
    }

    fn laid_out(name: &str, percent: i32) -> Layout {
        let (page, scale) = (
            samples::page(name, Lang::En).expect("a page"),
            Scale(percent * 96 / 100),
        );
        lay_out(&page, &Rough(scale), scale, None)
    }

    fn place(layout: &Layout, part: Part) -> Area {
        let found = layout.parts.iter().find(|(known, _)| *known == part);
        found.unwrap_or_else(|| panic!("{part:?} is missing")).1
    }

    #[test]
    fn half_a_pixel_is_a_whole_one() {
        let at_125_percent = [1, 2, 15].map(|points| Scale(120).px(points));
        assert_eq!(at_125_percent, [1, 3, 19]); // 1.25, 2.5 and 18.75
    }

    #[test]
    fn nothing_is_cut_off_and_nothing_stands_on_top_of_another() {
        for (what, page) in every_page() {
            for percent in [100, 125, 150, 200] {
                let scale = Scale(percent * 96 / 100);
                let layout = lay_out(&page, &Rough(scale), scale, None);
                let found = problems(&page, &layout, &Rough(scale), scale);
                assert!(found.is_empty(), "{what}, {percent} percent: {found:#?}");
            }
        }
    }

    #[test]
    fn a_text_that_is_cut_off_and_parts_that_meet_are_found() {
        let (page, scale) = (
            samples::page("changed-3", Lang::En).expect("a page"),
            Scale(96),
        );
        let broken = |part: Part, change: fn(&mut Area)| {
            let mut layout = lay_out(&page, &Rough(scale), scale, None);
            for (known, area) in &mut layout.parts {
                if *known == part {
                    change(area);
                }
            }
            problems(&page, &layout, &Rough(scale), scale)
        };
        assert!(broken(Part::Headline, |_| ()).is_empty());
        assert_eq!(broken(Part::Headline, |area| area.w = 100).len(), 1);
        assert_eq!(broken(Part::Line(0), |area| area.h -= 1).len(), 1);
        assert_eq!(
            broken(Part::Line(0), |area| (area.y, area.h) = (20, 30)).len(),
            2
        ); // an empty line, and on top of the headline
        assert_eq!(broken(Part::Button(0), |area| area.x += 20).len(), 1); // on top of the next one
        assert_eq!(broken(Part::Button(1), |area| area.x += 20).len(), 1); // outside of the window

        let one_word = Page {
            headline: "x".repeat(200),
            ..page.clone()
        };
        let layout = lay_out(&one_word, &Rough(scale), scale, None);
        let found = problems(&one_word, &layout, &Rough(scale), scale);
        assert_eq!(found.len(), 1, "{found:?}"); // it is not too high, only too wide
    }

    #[test]
    fn everything_that_a_page_says_has_a_place() {
        for (what, page) in every_page() {
            let scale = Scale(96);
            let layout = lay_out(&page, &Rough(scale), scale, None);
            let there = |part: Part| {
                layout
                    .parts
                    .iter()
                    .filter(|(known, _)| *known == part)
                    .count()
            };
            let mut wanted = vec![Part::Headline];
            wanted.extend((0..page.answers.len()).map(Part::Answer));
            wanted.extend((0..page.choices.len()).map(Part::Choice));
            wanted.extend((0..page.foot.len()).map(Part::Foot));
            wanted.extend((0..page.buttons.len()).map(Part::Button));
            wanted.extend(page.tick.iter().map(|_| Part::Tick));
            wanted.extend(page.list.iter().map(|_| Part::List));
            wanted.extend(
                page.language
                    .iter()
                    .flat_map(|_| [Part::LanguageName, Part::Language]),
            );
            for part in wanted {
                assert_eq!(there(part), 1, "{what}: {part:?}");
            }
            let sentences = [(
                &page.lines,
                Part::Line as fn(usize) -> Part,
                Part::LineLink as fn(usize) -> Part,
            )];
            let small = [(
                &page.small,
                Part::Small as fn(usize) -> Part,
                Part::SmallLink as fn(usize) -> Part,
            )];
            for (all, words, link) in sentences.into_iter().chain(small) {
                for (at, text) in all.iter().enumerate() {
                    let (said, linked) = parted(text);
                    assert_eq!(
                        there(words(at)),
                        usize::from(!said.is_empty()),
                        "{what}: {}",
                        text.text
                    );
                    assert_eq!(
                        there(link(at)),
                        usize::from(linked.is_some()),
                        "{what}: {}",
                        text.text
                    );
                }
            }
        }
    }

    #[test]
    fn the_window_with_three_changes_stands_as_in_its_drawing() {
        let layout = laid_out("changed-3", 100);
        assert_eq!(layout.size.0, 658); // 660 with the line around it
        assert_eq!(
            place(&layout, Part::Headline),
            Area {
                x: 16,
                y: 9,
                w: 626,
                h: 21
            }
        );
        assert_eq!(place(&layout, Part::Line(0)).y, 9 + 21 + 5);
        let list = place(&layout, Part::List);
        assert_eq!((list.x, list.y, list.w), (0, 9 + 21 + 5 + 15 + 12 + 1, 658));
        assert_eq!(list.h, 24 + 6 * 21); // three lines and room for three more
        let strip = layout.strip.expect("a strip");
        assert_eq!(strip, list.bottom() + 1 + 7 + 15 + 8);
        assert_eq!(layout.size.1, strip + 1 + 10 + 24 + 10);
        let (write, later) = (
            place(&layout, Part::Button(0)),
            place(&layout, Part::Button(1)),
        );
        assert_eq!((later.end(), later.w, later.h), (658 - 14, 80, 24));
        assert_eq!(write.end() + 8, later.x);
        assert_eq!(place(&layout, Part::Tick).x, 14);
    }

    #[test]
    fn a_sentence_that_warns_has_a_small_sign_and_the_next_one_begins_at_the_edge_again() {
        let mut page = samples::page("waiting", Lang::En).expect("a page");
        page.lines[0].tone = Tone::Warning;
        let layout = lay_out(&page, &Rough(Scale(96)), Scale(96), None);
        let (first, second) = (place(&layout, Part::Line(0)), place(&layout, Part::Line(1)));
        assert_eq!(layout.warnings, [Area::new(second.x, first.y, 14, 14)]);
        assert_eq!(first.x, second.x + 14 + 5);
        assert!(problems(&page, &layout, &Rough(Scale(96)), Scale(96)).is_empty());
    }

    #[test]
    fn a_larger_window_gives_its_room_to_the_list() {
        let usual = laid_out("changed-3", 100);
        let page = samples::page("changed-3", Lang::En).expect("a page");
        let wanted = (usual.size.0 + 100, usual.size.1 + 210);
        let larger = lay_out(&page, &Rough(Scale(96)), Scale(96), Some(wanted));
        let (before, after) = (place(&usual, Part::List), place(&larger, Part::List));
        assert_eq!((after.w - before.w, after.h - before.h), (100, 210));
        assert_eq!(larger.size, wanted);
        let too_small = lay_out(&page, &Rough(Scale(96)), Scale(96), Some((10, 10)));
        assert_eq!(too_small.size, usual.least);
        assert!(place(&too_small, Part::List).h >= 24 + 5 * 21);
    }

    #[test]
    fn a_list_has_room_for_one_line_more_and_never_for_more_than_twelve() {
        let page = samples::page("changed-3", Lang::En).expect("a page");
        for (lines, room) in [(1, 6), (7, 8), (11, 12), (300_000, 12)] {
            let mut page = page.clone();
            let list = page.list.as_mut().expect("a list");
            list.rows = list.rows.iter().cycle().take(lines).cloned().collect();
            let layout = lay_out(&page, &Rough(Scale(96)), Scale(96), None);
            let list = place(&layout, Part::List);
            assert_eq!(list.h, 24 + room * 21, "{lines} lines");
        }
    }

    #[test]
    fn a_question_has_its_sign_at_the_start_and_everything_else_beside_it() {
        let layout = laid_out("ask", 100);
        assert_eq!(
            layout.sign,
            Some(Area {
                x: 14,
                y: 11,
                w: 32,
                h: 32
            })
        );
        for (part, area) in &layout.parts {
            let in_the_strip = layout.strip.is_some_and(|strip| area.y > strip);
            let out = if matches!(part, Part::Answer(_)) {
                4
            } else {
                0
            };
            assert!(
                in_the_strip || area.x == 14 + 32 + 10 - out,
                "{part:?}: {area:?}"
            );
        }
        let (old, new) = (place(&layout, Part::Line(1)), place(&layout, Part::Line(2)));
        assert_eq!(new.y - old.bottom(), 3); // the old value directly above the new one
    }

    #[test]
    fn a_link_follows_the_last_word_and_goes_below_when_there_is_no_room() {
        let scale = Scale(96);
        let mut page = samples::page("changed-3", Lang::En).expect("a page");
        let linked = |words: usize| Text {
            text: format!("{}Show it", "word ".repeat(words)),
            link: Some((id::LINK, words * 5..words * 5 + 7)),
            ..Text::default()
        };
        page.lines = vec![linked(3)];
        let layout = lay_out(&page, &Rough(scale), scale, None);
        let (words, link) = (
            place(&layout, Part::Line(0)),
            place(&layout, Part::LineLink(0)),
        );
        assert_eq!((words.y, link.x), (link.y, words.end() - RESERVE + 6));
        // 626 points: 20 words of 4 letters fill the line to the last point but 7
        page.lines = vec![linked(20)];
        let layout = lay_out(&page, &Rough(scale), scale, None);
        let (words, link) = (
            place(&layout, Part::Line(0)),
            place(&layout, Part::LineLink(0)),
        );
        assert_eq!((link.x, link.y), (words.x, words.bottom()));
        // 25 words: the link stands behind the last of the second line
        page.lines = vec![linked(25)];
        let layout = lay_out(&page, &Rough(scale), scale, None);
        let (words, link) = (
            place(&layout, Part::Line(0)),
            place(&layout, Part::LineLink(0)),
        );
        assert_eq!((words.h, link.bottom()), (30, words.bottom()));
        assert!(link.x > words.x && link.x < words.x + 200, "{link:?}");
    }

    /// A sentence of two lines had got two points more than it was measured for. Then Windows put it into one, and an empty line was left.
    #[test]
    fn a_sentence_has_as_many_lines_as_its_place() {
        let mut page = samples::page("cannot-quote", Lang::En).expect("a page");
        let mut check = |ruler: &dyn Ruler, width, words| {
            page.width = width;
            page.lines = vec![Text {
                text: "a ".repeat(words) + "a",
                ..Text::default()
            }];
            let layout = lay_out(&page, ruler, Scale(96), None);
            let found = problems(&page, &layout, ruler, Scale(96));
            assert!(found.is_empty(), "{width}, {words} words: {found:?}");
        };
        for width in 470..482 {
            (1..100).for_each(|words| check(&Rough(Scale(96)), width, words));
            (180..220).for_each(|words| check(&Narrow, width, words));
        }
    }

    #[test]
    fn a_window_with_few_words_is_as_high_as_its_sign() {
        let mut page = samples::page("written", Lang::En).expect("a page");
        page.lines = vec![];
        let layout = lay_out(&page, &Rough(Scale(96)), Scale(96), None);
        let (sign, strip) = (layout.sign.expect("a sign"), layout.strip.expect("a strip"));
        assert!(place(&layout, Part::Headline).bottom() < sign.bottom());
        assert_eq!(strip, sign.bottom() + 16);
    }

    #[test]
    fn a_link_below_a_list_needs_no_other_words_beside_it() {
        let mut page = samples::page("home", Lang::En).expect("a page");
        page.tick = None;
        let layout = lay_out(&page, &Rough(Scale(96)), Scale(96), None);
        let (list, link) = (
            place(&layout, Part::List),
            place(&layout, Part::SmallLink(0)),
        );
        assert_eq!(link.y, list.bottom() + 1 + 7);
        assert_eq!(layout.strip, Some(link.bottom() + 8));
    }

    #[test]
    fn links_that_find_no_room_beside_the_buttons_stand_above_them() {
        let mut page = samples::page("pc", Lang::En).expect("a page");
        let is_above = |page: &Page| {
            let layout = lay_out(page, &Rough(Scale(96)), Scale(96), None);
            let found = problems(page, &layout, &Rough(Scale(96)), Scale(96));
            assert!(found.is_empty(), "{found:?}");
            place(&layout, Part::Foot(0)).bottom() <= place(&layout, Part::Button(0)).y
        };
        page.foot[0].text = "Remove".into();
        assert!(!is_above(&page));
        page.foot[0].text = "Remove everything that stands in Windows".into();
        assert!(is_above(&page));
    }

    #[test]
    fn a_button_shows_one_sign_for_two() {
        assert_eq!(without_alt("&Save R&&D"), "Save R&D");
        assert_eq!(without_alt("&&&Both"), "&Both");
    }

    #[test]
    fn words_behind_a_link_are_not_lost() {
        let text = Text {
            text: "Before the link and after".into(),
            link: Some((id::LINK, 11..15)),
            ..Text::default()
        };
        assert_eq!(parted(&text), ("Before the and after".into(), Some("link")));
    }

    #[test]
    fn more_than_eight_choices_stand_in_a_box_that_scrolls() {
        let mut page = samples::page("undo", Lang::En).expect("a page");
        page.choices = page.choices.iter().cycle().take(21).cloned().collect();
        let scale = Scale(96);
        let layout = lay_out(&page, &Rough(scale), scale, None);
        assert!(
            layout
                .parts
                .iter()
                .all(|(part, _)| !matches!(part, Part::Choice(_) | Part::ChoiceNote(_)))
        );
        assert_eq!(place(&layout, Part::Choices).h, 8 * 21 + 2);
        assert!(problems(&page, &layout, &Rough(scale), scale).is_empty());
    }

    #[test]
    fn a_very_long_name_makes_the_window_higher_and_not_wider() {
        let scale = Scale(96);
        let mut page = samples::page("written", Lang::En).expect("a page");
        let usual = lay_out(&page, &Rough(scale), scale, None);
        page.headline = format!("{}: 3 cells changed", "a name with many words ".repeat(12));
        let long = lay_out(&page, &Rough(scale), scale, None);
        assert_eq!(long.size.0, usual.size.0);
        assert!(long.size.1 > usual.size.1);
        assert!(problems(&page, &long, &Rough(scale), scale).is_empty());
    }

    #[test]
    fn the_widths_of_the_columns_fill_the_list_to_the_last_point() {
        for page in ["changed-3", "changed-300", "home", "damage"] {
            let list = list_of(page);
            for width in [658, 741, 1519] {
                let widths = column_widths(&list.columns, &[], width);
                assert_eq!(widths.iter().sum::<i32>(), width, "{page}");
                assert!(widths.iter().all(|width| *width > 40), "{page}: {widths:?}");
            }
        }
    }

    #[test]
    fn a_column_is_as_wide_as_its_title_and_as_the_longest_of_its_numbers() {
        let scale = Scale(96);
        let mut list = list_of("changed-3");
        let widths = |list: &List, width| {
            let needs = needs(list, &Rough(scale), scale);
            let widths = column_widths(&list.columns, &needs, width);
            assert_eq!(widths.iter().sum::<i32>(), width);
            for (at, (wide, need)) in widths.iter().zip(&needs).enumerate() {
                assert!(*wide >= need.least, "column {at}: {widths:?}");
            }
            widths
        };
        let usual = widths(&list, 658);
        list.rows[1].cells[0].text = "1048576".into();
        assert_eq!(widths(&list, 658)[0], 16 + 7 * 6 + 7);
        list.columns[0].title = "The number of the row".into();
        assert_eq!(widths(&list, 658)[0], 16 + 21 * 6 + 7);
        assert!(
            usual[0] < 16 + 7 * 6 + 7,
            "this test cannot fail: {usual:?}"
        );
    }

    #[test]
    fn a_column_lends_its_room_to_one_that_would_cut_a_cell() {
        let scale = Scale(96);
        let mut list = list_of("changed-3");
        let widths =
            |list: &List| column_widths(&list.columns, &needs(list, &Rough(scale), scale), 658);
        let by_share = widths(&list);
        assert_eq!(by_share, column_widths(&list.columns, &[], 658));

        let name = "x".repeat(45);
        assert!(by_share[1] < 7 + 45 * 6 + 7, "this test cannot fail");
        list.rows[1].cells[1].text = name;
        let lent = widths(&list);
        assert_eq!(lent[1], 7 + 45 * 6 + 7);
        assert_eq!(lent.iter().sum::<i32>(), 658);
        for (at, (wide, need)) in lent
            .iter()
            .zip(needs(&list, &Rough(scale), scale))
            .enumerate()
        {
            assert!(*wide >= need.whole, "column {at}: {lent:?}");
        }

        list.rows[1].cells[1].text = "x".repeat(200);
        assert_eq!(widths(&list), by_share, "it is cut in any case");
        list.rows[1].cells[0].text = "1048576".into();
        assert_eq!(widths(&list)[0], 16 + 7 * 6 + 7, "and no number ever is");
    }

    #[test]
    fn the_sign_in_front_of_a_note_needs_room_too() {
        let scale = Scale(96);
        let mut list = list_of("unclear");
        let note = list.columns.len() - 1;
        let with_sign = needs(&list, &Rough(scale), scale)[note].whole;
        for row in &mut list.rows {
            row.kind = RowKind::Plain;
        }
        let without = needs(&list, &Rough(scale), scale)[note].whole;
        assert_eq!(with_sign - without, WARNING + BEHIND_A_WARNING);
    }

    fn list_of(page: &str) -> List {
        let page = samples::page(page, Lang::En).expect("a page");
        page.list.expect("a list")
    }

    #[test]
    fn a_search_that_finds_little_moves_neither_the_window_nor_the_columns() {
        let (scale, page) = (
            Scale(96),
            samples::page("changed-300", Lang::En).expect("a page"),
        );
        let mut found = page.clone();
        found.list.as_mut().expect("a list").rows.truncate(1);
        let size = |page: &Page| lay_out(page, &Rough(scale), scale, None).size;
        assert_eq!(size(&found), size(&page));

        let needs = |page: &Page| needs(page.list.as_ref().expect("a list"), &Rough(scale), scale);
        assert_ne!(needs(&found), needs(&page));
        assert_eq!(together(needs(&found), &needs(&page)), needs(&page));
        assert_eq!(together(needs(&page), &needs(&found)), needs(&page));
        let of_another_list = &needs(&page)[1..];
        assert_eq!(together(needs(&found), of_another_list), needs(&found));
    }
}
