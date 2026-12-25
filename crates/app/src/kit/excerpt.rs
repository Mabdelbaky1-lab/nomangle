//! Some lines of the person's file, exact, in letters of equal width, with the mistake marked. They always run from left to right, also in an Arabic window: so
//! the comma in the picture is the comma in the file.

use std::ops::Range;

use nomangle_flow::page::Excerpt;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Gdi::*;

use super::draw::{self, How};
use super::layout::{Area, EXCERPT_LINE, Font, Ruler, UNBOUNDED};
use super::look::Look;

pub fn draw(look: &Look, dc: HDC, area: Area, lines: &[Excerpt]) {
    let px = |points| look.scale.px(points);
    let (colours, hair) = (&look.colours, px(1));
    draw::fill(dc, area, &look.brush(colours.list_line));
    let inner = Area::new(
        area.x + hair,
        area.y + hair,
        area.w - 2 * hair,
        area.h - 2 * hair,
    );
    draw::fill(dc, inner, &look.brush(colours.code));
    let row = |at: usize| {
        let y = inner.y + px(6) + at as i32 * px(EXCERPT_LINE);
        Area::new(inner.x + px(9), y, inner.w - 2 * px(9), px(EXCERPT_LINE))
    };
    for (at, line) in lines.iter().enumerate() {
        draw_line(look, dc, row(at), line);
    }
}

fn draw_line(look: &Look, dc: HDC, row: Area, line: &Excerpt) {
    let (font, colours) = (look.fonts.get(Font::Code), &look.colours);
    let number = format!("{}  ", line.line);
    let how = How::Line { to_the_end: false };
    draw::text(dc, font, draw::colour(colours.dim), &number, row, how);
    let start = look.ruler.measure(Font::Code, &number, UNBOUNDED).0;
    let place = Area::new(row.x + start, row.y, row.w - start, row.h);
    draw::text(dc, font, draw::colour(colours.text), &line.text, place, how);
    let Some(mark) = &line.mark else { return };
    for (from, to) in places_of(dc, font, &line.text, mark) {
        let from = place.x + from;
        let mark = Area::new(from, row.y, (place.x + to).min(place.end()) - from, row.h);
        if mark.w > 0 {
            draw_marked(look, dc, place, mark, &line.text);
        }
    }
}

/// The same line once more, in other colours and only where the mark is: so every letter stays where it is.
fn draw_marked(look: &Look, dc: HDC, place: Area, mark: Area, text: &str) {
    let colours = &look.colours;
    let ink = draw::colour(colours.code_mark_text);
    let how = How::Line { to_the_end: false };
    // SAFETY: what is changed on the page here, it gets back at the end
    unsafe {
        let known = SaveDC(dc);
        IntersectClipRect(dc, mark.x, mark.y, mark.end(), mark.bottom());
        draw::fill(dc, mark, &look.brush(colours.code_mark));
        draw::text(dc, look.fonts.get(Font::Code), ink, text, place, how);
        let _ = RestoreDC(dc, known);
    }
}

/// Where these bytes stand in the line, in pixels from its start. An Arabic word in the line runs the other way, so Windows is asked for each letter.
fn places_of(dc: HDC, font: HFONT, text: &str, mark: &Range<usize>) -> Vec<(i32, i32)> {
    let letters: Vec<u16> = text.encode_utf16().collect();
    let count = |end: usize| {
        text.get(..end)
            .map_or(0, |part| part.encode_utf16().count())
    };
    let (from, to) = (count(mark.start), count(mark.end));
    let mut found = Vec::new();
    // SAFETY: the letters live until the end of the block, the numbers of the letters are smaller than their count, and what Windows makes is given back
    unsafe {
        let before = SelectObject(dc, font.into());
        let mut line = std::ptr::null_mut();
        let known = ScriptStringAnalyse(
            dc,
            letters.as_ptr().cast(),
            letters.len() as i32,
            (letters.len() * 3 / 2 + 16) as i32, // the room for its pictures of letters that Microsoft recommends
            -1,                                  // these are letters of Unicode
            SSA_GLYPHS | SSA_FALLBACK | SSA_LINK,
            0,
            None,
            None,
            None,
            None,
            std::ptr::null(),
            &mut line,
        );
        if known.is_ok() {
            for at in from..to {
                let one = |trailing| ScriptStringCPtoX(line, at as i32, trailing).unwrap_or(0);
                let (start, end) = (one(false), one(true));
                found.push((start.min(end), start.max(end)));
            }
            let _ = ScriptStringFree(&mut line);
        }
        SelectObject(dc, before);
    }
    found
}
