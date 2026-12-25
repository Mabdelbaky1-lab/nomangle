//! The elements of one part, one after the other. Chapter 6 of `docs/core.md`.
//!
//! `quick-xml` lets several things pass that are no XML, and behind each of them a value could get lost without a word.
//! Here they are refused, and with them what Excel never writes: comments, raw text and names for texts.

use std::borrow::Cow;
use std::io::{self, BufRead, Read};

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::attributes::Attributes;
use quick_xml::events::{BytesDecl, BytesRef, BytesStart, Event};
use quick_xml::name::{NamespaceResolver, QName, ResolveResult};
use quick_xml::{Reader, XmlVersion};

use crate::xlsx::xml::is_forbidden;
use crate::*;

/// Excel writes less than 100. Every attribute is compared with all others, so there has to be an end.
const MOST_ATTRIBUTES: usize = 250;
/// The shortest attribute is ` a=""`.
const SHORTEST_ATTRIBUTE: usize = 5;
/// Excel writes less than 100 letters. The names of all open elements stay in memory, and so do the namespaces.
const LONGEST_NAME: usize = 1_000;

pub(crate) struct Elements<'a> {
    reader: Reader<Stretch<'a>>,
    prefixes: NamespaceResolver,
    /// What was read last.
    event: Vec<u8>,
    /// The start that was read last, without its brackets, and the length of the name in it.
    start: String,
    name_length: usize,
    /// The text in front of the start or end that was read last.
    text: String,
    most_letters: usize,
    /// The namespace of the root. An element of another one is none of ours, whatever its name is.
    space: String,
    depth: usize,
    state: State,
}

#[derive(PartialEq)]
enum State {
    New,
    /// Something was read, but not the root.
    InFront,
    Inside,
}

enum Tag {
    Start,
    End,
    /// The end of the file.
    Nothing,
}

/// The start of an element. Its children come next.
pub(crate) struct Element<'a> {
    /// Empty when it belongs to another namespace than its part.
    pub(crate) name: &'a str,
    attributes: Vec<(&'a str, Cow<'a, str>)>,
}

impl Element<'_> {
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        attributes
            .find(|(found, _)| *found == name)
            .map(|(_, value)| value.as_ref())
    }

    pub(crate) fn is_true(&self, name: &str) -> bool {
        matches!(self.get(name), Some("1" | "true"))
    }

    /// `r:id`, and every program can call the `r` as it likes.
    pub(crate) fn relation(&self) -> Option<&str> {
        let is_relation = |name: &str| {
            name.split_once(':')
                .is_some_and(|(prefix, name)| prefix != "xmlns" && name == "id")
        };
        let mut attributes = self.attributes.iter();
        attributes
            .find(|(name, _)| is_relation(name))
            .map(|(_, value)| value.as_ref())
    }
}

/// Opens a part, gives its root to `work`, and reads what is left until the end. `spaces`: the root has to be in one of them.
pub(crate) fn read_elements<T>(
    part: &mut dyn BufRead,
    spaces: Option<&[&str]>,
    limits: &Limits,
    work: impl FnOnce(&mut Elements<'_>) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let mut elements = Elements::new(part, limits);
    elements.read_root()?;
    if spaces.is_some_and(|spaces| !spaces.contains(&elements.space.as_str())) {
        return Err(broken("a part that is no spreadsheet"));
    }
    let result = work(&mut elements)?;
    elements.read_to_the_end()?;
    Ok(result)
}

impl<'a> Elements<'a> {
    fn new(part: &'a mut dyn BufRead, limits: &Limits) -> Elements<'a> {
        // a letter has at most four bytes, and nothing else in a part is as long as its longest text
        let most = 4 * limits.string as u64 + (1 << 16);
        let mut reader = Reader::from_reader(Stretch {
            part,
            taken: 0,
            most,
        });
        reader.config_mut().expand_empty_elements = true;
        Elements {
            reader,
            prefixes: NamespaceResolver::default(),
            event: Vec::new(),
            start: String::new(),
            name_length: 0,
            text: String::new(),
            most_letters: limits.string,
            space: String::new(),
            depth: 0,
            state: State::New,
        }
    }

    fn read_root(&mut self) -> Result<(), Refused> {
        let Tag::Start = self.next()? else {
            return Err(broken("a part without an element"));
        };
        self.state = State::Inside;
        let (space, _) = self.prefixes.resolve_element(QName(self.name()));
        self.space = match space {
            ResolveResult::Bound(space) => space.0.to_owned(),
            _ => String::new(),
        };
        self.element().map(drop)
    }

    fn read_to_the_end(&mut self) -> Result<(), Refused> {
        while self.depth > 0 {
            self.skip()?;
        }
        // it lets nothing but white space pass there
        self.next().map(drop)
    }

    /// The next child of the element that is open, or `None` at its end. Then read what is inside of it, with `child`, `text` or `skip`.
    pub(crate) fn child(&mut self) -> Result<Option<Element<'_>>, Refused> {
        match self.next()? {
            Tag::Start => self.element().map(Some),
            _ => Ok(None),
        }
    }

    /// `child` for an element in which everything counts: something that we do not know could be a value.
    pub(crate) fn child_of(&mut self, names: &[&str]) -> Result<Option<Element<'_>>, Refused> {
        let tag = self.next()?;
        if !is_blank(&self.text) {
            return Err(broken("a text beside the elements"));
        }
        let Tag::Start = tag else {
            return Ok(None);
        };
        let element = self.element()?;
        if !names.contains(&element.name) {
            return Err(broken(format!(
                "an element that is none of {}",
                names.join(", ")
            )));
        }
        Ok(Some(element))
    }

    /// The text of the element that is open. It has no children.
    pub(crate) fn text(&mut self) -> Result<&str, Refused> {
        match self.next()? {
            Tag::End => Ok(&self.text),
            _ => Err(broken("an element in a text")),
        }
    }

    /// Everything until the end of the element that is open.
    pub(crate) fn skip(&mut self) -> Result<(), Refused> {
        let depth = self.depth;
        while self.depth >= depth.max(1) {
            if let Tag::Start = self.next()? {
                self.element()?;
            }
        }
        Ok(())
    }

    fn next(&mut self) -> Result<Tag, Refused> {
        self.text.clear();
        let mut letters = 0;
        loop {
            self.event.clear();
            self.reader.get_mut().taken = 0;
            let event = self
                .reader
                .read_event_into(&mut self.event)
                .map_err(refused)?;
            let is_first = self.state == State::New;
            if is_first {
                self.state = State::InFront;
            }
            let more = match &event {
                Event::Start(start) => {
                    if self.depth == 0 && (self.state == State::Inside || !is_blank(&self.text)) {
                        return Err(broken("something beside the root"));
                    }
                    if has_too_many_attributes(start) {
                        return Err(broken("too many attributes"));
                    }
                    self.prefixes
                        .push(start)
                        .map_err(|_| broken("a wrong prefix"))?;
                    self.start.clear();
                    self.start.push_str(start);
                    self.name_length = start.name().0.len();
                    self.depth += 1;
                    return Ok(Tag::Start);
                }
                Event::End(_) => {
                    self.prefixes.pop();
                    self.depth -= 1;
                    return Ok(Tag::End);
                }
                Event::Eof if self.depth == 0 && is_blank(&self.text) => return Ok(Tag::Nothing),
                Event::Text(text) => plain(text.xml10_content())?,
                Event::GeneralRef(name) => Cow::Owned(sign_of(name)?.to_string()),
                Event::Decl(declaration) if is_first && is_utf8(declaration) => continue,
                _ => return Err(broken("something that Excel does not write")),
            };
            letters += more.chars().count();
            if letters > self.most_letters {
                return Err(Refused::TooLarge(format!(
                    "a text with more than {} letters",
                    self.most_letters
                )));
            }
            self.text.push_str(&more);
        }
    }

    fn name(&self) -> &str {
        self.start.get(..self.name_length).unwrap_or_default()
    }

    /// The start that was read last. A mistake in it is only found here, so also those that nobody needs come here.
    fn element(&self) -> Result<Element<'_>, Refused> {
        let (space, name) = self.prefixes.resolve_element(QName(self.name()));
        let is_ours = match space {
            ResolveResult::Bound(space) => space.0 == self.space,
            ResolveResult::Unbound => self.space.is_empty(),
            ResolveResult::Unknown(_) => return Err(broken("an unknown prefix")),
        };
        if !is_name(self.name()) {
            return Err(broken("a wrong name"));
        }
        let mut attributes = Vec::new();
        for attribute in Attributes::new(&self.start, self.name_length) {
            let attribute = attribute.map_err(|_| broken("a wrong attribute"))?;
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(refused)?;
            if attribute.value.contains('<')
                || value.contains(|sign| sign != '\r' && is_forbidden(sign))
            {
                return Err(broken("a wrong sign in an attribute"));
            }
            self.check_name(attribute.key, &value)?;
            attributes.push((attribute.key.0, value));
        }
        Ok(Element {
            name: if is_ours { name.into_inner() } else { "" },
            attributes,
        })
    }

    fn check_name(&self, name: QName<'_>, value: &str) -> Result<(), Refused> {
        let is_known = match name.0.split_once(':') {
            None => name.0 != "xmlns" || value.len() <= LONGEST_NAME,
            Some(("xmlns", _)) => matches!(value.len(), 1..=LONGEST_NAME),
            Some(_) => matches!(
                self.prefixes.resolve_attribute(name).0,
                ResolveResult::Bound(_)
            ),
        };
        if is_known && is_name(name.0) {
            Ok(())
        } else {
            Err(broken("a wrong name of an attribute"))
        }
    }
}

/// Lets only so many bytes pass until the next start or end. No text and no start fills the memory then.
struct Stretch<'a> {
    part: &'a mut dyn BufRead,
    taken: u64,
    most: u64,
}

impl Read for Stretch<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.part.read(buffer)
    }
}

impl BufRead for Stretch<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.taken > self.most {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.part.fill_buf()
    }

    fn consume(&mut self, count: usize) {
        self.taken += count as u64;
        self.part.consume(count);
    }
}

fn refused(error: quick_xml::Error) -> Refused {
    match error {
        quick_xml::Error::Io(error) if error.kind() == io::ErrorKind::FileTooLarge => {
            Refused::TooLarge("unpacked".into())
        }
        _ => broken("no correct XML"),
    }
}

fn has_too_many_attributes(start: &BytesStart<'_>) -> bool {
    if start.attributes_raw().len() <= MOST_ATTRIBUTES * SHORTEST_ATTRIBUTE {
        return false;
    }
    let mut attributes = start.attributes();
    attributes.with_checks(false).count() > MOST_ATTRIBUTES
}

/// Excel writes UTF-8, and `quick-xml` reads nothing else.
fn is_utf8(declaration: &BytesDecl<'_>) -> bool {
    match declaration.encoding() {
        None => true,
        Some(Ok(encoding)) => encoding.eq_ignore_ascii_case("utf-8"),
        Some(Err(_)) => false,
    }
}

/// A text between two tags, with its line ends as XML wants them.
fn plain(text: Cow<'_, str>) -> Result<Cow<'_, str>, Refused> {
    if text.contains("]]>") || text.contains(is_forbidden) {
        return Err(broken("a sign that XML does not allow"));
    }
    Ok(text)
}

/// `&lt;` and `&#60;`. XML knows five names, and here nobody can give others.
fn sign_of(name: &BytesRef<'_>) -> Result<char, Refused> {
    let known = resolve_predefined_entity(name).and_then(|text| text.chars().next());
    known
        .or_else(|| name.resolve_char_ref().ok().flatten())
        .filter(|sign| *sign == '\r' || !is_forbidden(*sign))
        .ok_or_else(|| broken("a sign that XML does not allow"))
}

/// Only these four signs say nothing between two elements.
fn is_blank(text: &str) -> bool {
    text.bytes()
        .all(|sign| matches!(sign, b' ' | b'\t' | b'\r' | b'\n'))
}

/// `c` and `x:c`, but not `1c` and not `x:y:c`.
fn is_name(name: &str) -> bool {
    let is_part = |part: &str| {
        let is_letter = |sign: char| sign.is_alphabetic() || sign == '_';
        part.starts_with(is_letter)
            && part.chars().all(|sign| {
                is_letter(sign)
                    || !sign.is_ascii()
                    || sign.is_ascii_digit()
                    || matches!(sign, '-' | '.')
            })
    };
    name.len() <= LONGEST_NAME
        && match name.split_once(':') {
            Some((prefix, name)) => is_part(prefix) && is_part(name),
            None => is_part(name),
        }
}
