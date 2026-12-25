//! The signs of the windows, drawn by arithmetic: sharp at every size and without picture files. The shapes are those of the drawings, in a square of 32.
//!
//! Windows has no sign of its own for "done" and "back", and one kind of drawing for all of them looks better than two.

use nomangle_flow::page::Sign;

type Point = (f32, f32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    Done,
    Ask,
    Info,
    Back,
    Warning,
    Arrow,
}

impl Shape {
    /// `None`: no sign, or the one of the program. That one is a picture in the .exe.
    pub fn of(sign: Sign) -> Option<Shape> {
        match sign {
            Sign::None | Sign::Ours => None,
            Sign::Done => Some(Shape::Done),
            Sign::Ask => Some(Shape::Ask),
            Sign::Info => Some(Shape::Info),
            Sign::Back => Some(Shape::Back),
            Sign::Warning => Some(Shape::Warning),
        }
    }

    /// In a window that runs from right to left these two point to the other side. A question mark does not.
    pub fn is_turned_in_arabic(self) -> bool {
        matches!(self, Shape::Back | Shape::Arrow)
    }
}

/// What the ground of a sign is painted with, and what stands on it: 0xRRGGBB.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Paint {
    pub ground: u32,
    pub mark: u32,
}

impl Paint {
    pub fn usual(shape: Shape) -> Paint {
        let (ground, mark) = match shape {
            Shape::Done => (0x0f7b0f, 0xffffff),
            Shape::Warning => (0xffb900, 0x1a1a1a),
            Shape::Ask | Shape::Info | Shape::Back => (0x0078d4, 0xffffff),
            Shape::Arrow => (0x0067c0, 0x0067c0),
        };
        Paint { ground, mark }
    }
}

const RIM: [Point; 2] = [(16.0, 16.0), (16.0, 16.0)]; // every point that is at most 14 away: a circle
const TRIANGLE: [Point; 4] = [(16.0, 5.4), (27.7, 26.3), (4.3, 26.3), (16.0, 5.4)];
const HOOK: [Point; 18] = [
    (11.9, 12.3),
    (12.2, 10.9),
    (12.9, 9.6),
    (14.0, 8.7),
    (15.4, 8.2),
    (16.9, 8.2),
    (18.2, 8.7),
    (19.3, 9.7),
    (20.1, 10.9),
    (20.3, 12.4),
    (20.0, 13.8),
    (19.3, 15.1),
    (18.2, 16.0),
    (17.4, 16.5),
    (16.8, 17.1),
    (16.3, 17.7),
    (16.1, 18.4),
    (16.0, 19.3),
];
const WAY_BACK: [Point; 11] = [
    (10.2, 13.2),
    (18.5, 13.2),
    (20.1, 13.5),
    (21.5, 14.5),
    (22.5, 15.9),
    (22.8, 17.5),
    (22.5, 19.1),
    (21.5, 20.5),
    (20.1, 21.5),
    (18.5, 21.8),
    (13.8, 21.8),
];

/// A line as thick as a brush with this radius draws it, or the whole area inside of it.
struct Stroke<'a> {
    path: &'a [Point],
    radius: f32,
    filled: bool,
    colour: u32,
}

fn strokes(shape: Shape, paint: Paint) -> Vec<Stroke<'static>> {
    let line = |path: &'static [Point], radius| Stroke {
        path,
        radius,
        filled: false,
        colour: paint.mark,
    };
    let circle = Stroke {
        path: &RIM,
        radius: 14.0,
        filled: false,
        colour: paint.ground,
    };
    match shape {
        Shape::Done => vec![
            circle,
            line(&[(9.8, 16.4), (14.0, 20.6), (22.2, 11.8)], 1.3),
        ],
        Shape::Ask => vec![
            circle,
            line(&HOOK, 1.3),
            line(&[(16.0, 23.6), (16.0, 23.6)], 1.7),
        ],
        Shape::Info => vec![
            circle,
            line(&[(16.0, 14.4), (16.0, 22.8)], 1.3),
            line(&[(16.0, 9.6), (16.0, 9.6)], 1.8),
        ],
        Shape::Back => vec![
            circle,
            line(&WAY_BACK, 1.2),
            line(&[(13.4, 9.4), (9.5, 13.2), (13.4, 17.0)], 1.2),
        ],
        Shape::Warning => vec![
            Stroke {
                path: &TRIANGLE,
                radius: 2.2,
                filled: true,
                colour: paint.ground,
            },
            line(&[(16.0, 11.0), (16.0, 19.2)], 1.3),
            line(&[(16.0, 23.6), (16.0, 23.6)], 1.7),
        ],
        Shape::Arrow => vec![
            line(&[(4.0, 16.0), (27.0, 16.0)], 1.7),
            line(&[(18.0, 7.0), (27.0, 16.0), (18.0, 25.0)], 1.7),
        ],
    }
}

/// The picture in a square of `size` pixels, from the upper line down: 0xAARRGGBB, not multiplied, as an icon of Windows wants it.
pub fn picture(shape: Shape, size: usize, paint: Paint) -> Vec<u32> {
    let strokes = strokes(shape, paint);
    let points_per_pixel = 32.0 / size.max(1) as f32;
    let pixel = |at: usize| {
        let middle = |n: usize| (n as f32 + 0.5) * points_per_pixel;
        let point = (middle(at % size), middle(at / size));
        strokes.iter().fold(Mix::default(), |below, stroke| {
            let cover = (0.5 - distance(point, stroke) / points_per_pixel).clamp(0.0, 1.0);
            below.under(stroke.colour, cover)
        })
    };
    (0..size * size).map(|at| pixel(at).packed()).collect()
}

/// Red, green and blue, each multiplied with the cover while it is mixed.
#[derive(Default)]
struct Mix {
    colour: [f32; 3],
    cover: f32,
}

impl Mix {
    fn under(self, colour: u32, cover: f32) -> Mix {
        let part = |n: usize| (colour >> (16 - 8 * n) & 0xff) as f32;
        Mix {
            colour: std::array::from_fn(|n| part(n) * cover + self.colour[n] * (1.0 - cover)),
            cover: cover + self.cover * (1.0 - cover),
        }
    }
    fn packed(self) -> u32 {
        let cover = (self.cover * 255.0).round() as u32;
        if cover == 0 {
            return 0;
        }
        let parts = self
            .colour
            .iter()
            .map(|part| (part / self.cover).round() as u32);
        parts.fold(cover, |all, part| all << 8 | part.min(0xff))
    }
}

/// How far a point is from the painted area. Below zero: inside.
fn distance(point: Point, stroke: &Stroke) -> f32 {
    let sides = || {
        stroke
            .path
            .windows(2)
            .filter_map(|side| Some((*side.first()?, *side.last()?)))
    };
    let nearest = sides()
        .map(|(from, to)| to_a_line(point, from, to))
        .fold(f32::MAX, f32::min);
    let inside = stroke.filled && sides().all(|(from, to)| is_on_the_right(point, from, to));
    if inside {
        -nearest - stroke.radius
    } else {
        nearest - stroke.radius
    }
}

fn to_a_line(point: Point, from: Point, to: Point) -> f32 {
    let (along, away) = (
        (to.0 - from.0, to.1 - from.1),
        (point.0 - from.0, point.1 - from.1),
    );
    let length = along.0 * along.0 + along.1 * along.1;
    let part = match length > 0.0 {
        true => ((away.0 * along.0 + away.1 * along.1) / length).clamp(0.0, 1.0),
        false => 0.0,
    };
    (away.0 - part * along.0).hypot(away.1 - part * along.1)
}

fn is_on_the_right(point: Point, from: Point, to: Point) -> bool {
    (to.0 - from.0) * (point.1 - from.1) - (to.1 - from.1) * (point.0 - from.0) >= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Shape; 6] = [
        Shape::Done,
        Shape::Ask,
        Shape::Info,
        Shape::Back,
        Shape::Warning,
        Shape::Arrow,
    ];

    fn at(shape: Shape, size: usize, x: usize, y: usize) -> u32 {
        picture(shape, size, Paint::usual(shape))[y * size + x]
    }

    #[test]
    fn the_corners_are_empty_and_the_ground_has_its_colour() {
        for shape in ALL {
            for size in [14, 16, 32, 40, 64] {
                let last = size - 1;
                for (x, y) in [(0, 0), (last, 0)] {
                    assert_eq!(at(shape, size, x, y), 0, "{shape:?} {size}");
                }
            }
        }
        assert_eq!(at(Shape::Done, 32, 16, 27), 0xff0f7b0f);
        assert_eq!(at(Shape::Info, 32, 5, 16), 0xff0078d4);
        assert_eq!(at(Shape::Warning, 32, 10, 25), 0xffffb900);
    }

    #[test]
    fn the_marks_stand_on_the_ground() {
        assert_eq!(at(Shape::Warning, 64, 32, 30), 0xff1a1a1a); // the upper part of the "!"
        assert_eq!(at(Shape::Warning, 64, 32, 42), 0xffffb900); // the gap in it
        assert_eq!(at(Shape::Warning, 64, 32, 47), 0xff1a1a1a); // its point
        assert_eq!(at(Shape::Info, 64, 32, 19), 0xffffffff);
        assert_eq!(at(Shape::Ask, 64, 32, 47), 0xffffffff);
        assert_eq!(at(Shape::Done, 64, 28, 41), 0xffffffff); // where the tick turns
    }

    #[test]
    fn the_edge_is_smooth() {
        for shape in ALL {
            let covers: Vec<u32> = picture(shape, 32, Paint::usual(shape))
                .iter()
                .map(|pixel| pixel >> 24)
                .collect();
            assert!(
                covers.iter().any(|cover| (1..255).contains(cover)),
                "{shape:?} has steps"
            );
        }
    }

    #[test]
    fn the_smooth_edge_keeps_the_colour_of_the_ground() {
        for shape in ALL {
            let paint = Paint::usual(shape);
            for pixel in picture(shape, 20, paint) {
                let cover = pixel >> 24;
                let near =
                    |part: u32| (pixel >> part & 0xff).abs_diff(paint.ground >> part & 0xff) <= 1;
                let same = [16, 8, 0].into_iter().all(near);
                assert!(cover == 0 || cover == 255 || same, "{shape:?}: {pixel:08x}");
            }
        }
    }

    #[test]
    fn only_the_arrows_are_turned() {
        let turned: Vec<Shape> = ALL
            .into_iter()
            .filter(|shape| shape.is_turned_in_arabic())
            .collect();
        assert_eq!(turned, [Shape::Back, Shape::Arrow]);
    }
}
