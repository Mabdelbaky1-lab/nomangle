//! The two lists of rows, and what is the same in them.

use std::collections::HashMap;

use super::{Key, List, Pair, key_column};

pub(super) const EMPTY: u32 = 0;
/// The numbers of errors are odd, those of all other values are even.
const ERROR: u32 = 1;

/// Rows with numbers in the place of the values: two cells of one column are equal when their
/// numbers are. To compare texts again and again would take minutes.
pub(super) struct Grid {
    pub width: usize,
    cells: Vec<u32>,
    /// The number of filled cells of every row.
    pub filled: Vec<usize>,
    /// Equal numbers, equal rows.
    pub whole: Vec<u32>,
}

impl Grid {
    pub fn len(&self) -> usize {
        self.whole.len()
    }

    pub fn row(&self, row: usize) -> &[u32] {
        &self.cells[row * self.width..][..self.width]
    }

    /// What it costs when this row goes, or comes.
    pub fn weight(&self, row: usize) -> usize {
        self.filled[row].max(1)
    }
}

pub(super) struct Lists {
    pub old: Grid,
    pub new: Grid,
    /// The first old row below the titles.
    pub first: usize,
    /// The column that names every old row.
    pub name: Option<usize>,
}

/// How much somebody must have typed when a result is true.
pub(super) struct Price {
    /// The different cells of all pairs, and the filled cells of the rows that went or came.
    pub cells: usize,
    /// A whole column can get new values in one step, all prices plus ten percent. So here the
    /// column with the most different cells counts for three of them at the most.
    pub in_one_step: usize,
    /// It was this one column: two of three different cells stand there. When a column names the
    /// rows, it must be that one, because else the names tell which row is which.
    pub one_column: bool,
}

impl Lists {
    pub fn new(old: &impl List, new: &impl List, first: usize) -> Lists {
        let width = old.width().max(new.width()).max(1);
        let [old_cells, new_cells] = number_cells(old, new, width);
        let [old_whole, new_whole] = number_rows([&old_cells, &new_cells], width);
        let grid = |cells: Vec<u32>, whole| Grid {
            width,
            filled: cells.chunks_exact(width).map(count_filled).collect(),
            cells,
            whole,
        };
        Lists {
            old: grid(old_cells, old_whole),
            new: grid(new_cells, new_whole),
            first,
            name: key_column(old, first),
        }
    }

    pub fn equal(&self, old: usize, new: usize) -> bool {
        self.old.whole[old] == self.new.whole[new]
    }

    fn cells(&self, old: usize, new: usize) -> impl Iterator<Item = (u32, u32)> {
        let (old, new) = (self.old.row(old), self.new.row(new));
        old.iter().copied().zip(new.iter().copied())
    }

    pub fn equal_cells(&self, old: usize, new: usize) -> usize {
        let cells = self.cells(old, new);
        cells.filter(|(o, n)| *o != EMPTY && o == n).count()
    }

    pub fn different_cells(&self, old: usize, new: usize) -> usize {
        self.cells(old, new).filter(|(o, n)| o != n).count()
    }

    /// At least half of the cells that were filled, and that are no errors now, are equal.
    pub fn half(&self, old: usize, new: usize) -> bool {
        let (mut count, mut equal) = (0, 0);
        for (o, n) in self.cells(old, new).filter(|(o, _)| *o != EMPTY) {
            count += usize::from(n & ERROR == 0);
            equal += usize::from(o == n);
        }
        equal * 2 >= count.max(1)
    }

    /// There is too little to compare: a list with one column, or a row that was emptied.
    pub fn hardly_filled(&self, old: usize, new: usize) -> bool {
        match self.new.filled[new] {
            0 => true,
            1 => self.old.filled[old] <= 1,
            _ => false,
        }
    }

    pub fn fits(&self, old: usize, new: usize) -> bool {
        self.hardly_filled(old, new) || self.half(old, new)
    }

    pub fn same_name(&self, old: usize, new: usize) -> bool {
        self.name.is_some_and(|name| {
            let old = self.old.row(old)[name];
            old != EMPTY && old == self.new.row(new)[name]
        })
    }

    pub fn every_row_in_its_place(&self) -> Vec<Option<Pair>> {
        let pair = |row| Pair {
            old: row,
            sure: self.fits(row, row),
        };
        (0..self.new.len())
            .map(|row| (row < self.old.len()).then(|| pair(row)))
            .collect()
    }

    pub fn price(&self, pairs: &[Option<Pair>]) -> Price {
        let mut stays = vec![false; self.old.len()];
        let mut different = vec![0; self.old.width];
        let mut came = 0;
        for (new, pair) in pairs.iter().enumerate() {
            let Some(Pair { old, .. }) = *pair else {
                came += self.new.weight(new);
                continue;
            };
            stays[old] = true;
            if !self.equal(old, new) {
                for (count, (o, n)) in different.iter_mut().zip(self.cells(old, new)) {
                    *count += usize::from(o != n);
                }
            }
        }
        let went = (0..self.old.len()).filter(|&old| !stays[old]);
        let went: usize = went.map(|old| self.old.weight(old)).sum();
        let typed: usize = different.iter().sum();
        let most = different.iter().copied().max().unwrap_or(0);
        let cells = typed + came.max(went);
        Price {
            cells,
            in_one_step: cells - most.saturating_sub(3),
            one_column: most > 3
                && most * 3 >= typed * 2
                && self.name.is_none_or(|name| different[name] == most),
        }
    }
}

fn count_filled(row: &[u32]) -> usize {
    row.iter().filter(|cell| **cell != EMPTY).count()
}

/// Column by column, so that only the values of one column are remembered at a time.
fn number_cells(old: &impl List, new: &impl List, width: usize) -> [Vec<u32>; 2] {
    let mut cells = [old.height(), new.height()].map(|rows| vec![EMPTY; rows * width]);
    let [old_cells, new_cells] = &mut cells;
    let mut numbers: HashMap<Key, u32> = HashMap::new();
    for column in 0..width {
        numbers.clear();
        number_column(old, column, old_cells.chunks_exact_mut(width), &mut numbers);
        number_column(new, column, new_cells.chunks_exact_mut(width), &mut numbers);
    }
    cells
}

fn number_column<'a, 'b>(
    list: &'a impl List,
    column: usize,
    rows: impl Iterator<Item = &'b mut [u32]>,
    numbers: &mut HashMap<Key<'a>, u32>,
) {
    for (row, cells) in rows.enumerate() {
        let next = (numbers.len() as u32 + 1) * 2;
        cells[column] = match list.key(row, column) {
            Key::Empty => EMPTY,
            key @ Key::Error(_) => *numbers.entry(key).or_insert(next | ERROR),
            key => *numbers.entry(key).or_insert(next),
        };
    }
}

fn number_rows(cells: [&[u32]; 2], width: usize) -> [Vec<u32>; 2] {
    let mut numbers: HashMap<&[u32], u32> = HashMap::new();
    cells.map(|cells| {
        let mut number = |row| {
            let next = numbers.len() as u32;
            *numbers.entry(row).or_insert(next)
        };
        cells.chunks_exact(width).map(&mut number).collect()
    })
}
