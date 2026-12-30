// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! One column of numbers, stored in blocks at the narrowest width each
//! block needs.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::slice::Iter;

use entailkit_core::{Account, Quantity, bytes_of, grow};

use crate::lines::{Reader, line, lines};

/// The values of a full block.
const BLOCK: usize = 4096;
/// The values of a full block as a position.
const STEP: u64 = BLOCK as u64;
/// The bytes the stored form spends on a block besides its values: its
/// width and its count.
const HEADER: u64 = 8;
/// The lines of the widest block. The lines of one block are numbered
/// apart from those of the next by this much.
const SPAN: u64 = lines(STEP * 8);

/// The values of one block at one width.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Block {
    One(Box<[u8]>),
    Two(Box<[u16]>),
    Four(Box<[u32]>),
    Eight(Box<[u64]>),
}

impl Block {
    /// The block of some values at a width that holds the greatest of them.
    fn pack(values: &[u64], width: u64) -> Self {
        match width {
            1 => {
                let narrow = |&value| u8::try_from(value).unwrap_or(u8::MAX);
                Self::One(values.iter().map(narrow).collect())
            }
            2 => {
                let narrow = |&value| u16::try_from(value).unwrap_or(u16::MAX);
                Self::Two(values.iter().map(narrow).collect())
            }
            4 => {
                let narrow = |&value| u32::try_from(value).unwrap_or(u32::MAX);
                Self::Four(values.iter().map(narrow).collect())
            }
            _ => Self::Eight(values.into()),
        }
    }

    /// The number of values and the bytes of one.
    fn shape(&self) -> (u64, u64) {
        match self {
            Self::One(values) => (values.len() as u64, 1),
            Self::Two(values) => (values.len() as u64, 2),
            Self::Four(values) => (values.len() as u64, 4),
            Self::Eight(values) => (values.len() as u64, 8),
        }
    }

    /// The bytes of the values.
    fn bytes(&self) -> u64 {
        let (count, width) = self.shape();
        count * width
    }

    /// The value at an offset and the bytes of one value.
    #[inline]
    fn read(&self, offset: usize) -> Option<(u64, u64)> {
        match self {
            Self::One(values) => values.get(offset).map(|&value| (u64::from(value), 1)),
            Self::Two(values) => values.get(offset).map(|&value| (u64::from(value), 2)),
            Self::Four(values) => values.get(offset).map(|&value| (u64::from(value), 4)),
            Self::Eight(values) => values.get(offset).map(|&value| (value, 8)),
        }
    }

    /// The values from one offset to another, in order.
    fn piece(&self, from: usize, to: usize) -> Piece<'_> {
        match self {
            Self::One(values) => Piece::One(part(values, from, to).iter()),
            Self::Two(values) => Piece::Two(part(values, from, to).iter()),
            Self::Four(values) => Piece::Four(part(values, from, to).iter()),
            Self::Eight(values) => Piece::Eight(part(values, from, to).iter()),
        }
    }
}

/// The bytes of one value at the narrowest width that holds the greatest of
/// some values.
fn width(values: &[u64]) -> u64 {
    let most = values.iter().fold(0, |most, &value| most.max(value));
    if u8::try_from(most).is_ok() {
        1
    } else if u16::try_from(most).is_ok() {
        2
    } else if u32::try_from(most).is_ok() {
        4
    } else {
        8
    }
}

/// The values of a block from one offset to another, or to its end.
fn part<T>(values: &[T], from: usize, to: usize) -> &[T] {
    values.get(from..to.min(values.len())).unwrap_or(&[])
}

/// Some values of one block, in order.
#[derive(Debug, Clone)]
enum Piece<'a> {
    One(Iter<'a, u8>),
    Two(Iter<'a, u16>),
    Four(Iter<'a, u32>),
    Eight(Iter<'a, u64>),
}

impl Iterator for Piece<'_> {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        match self {
            Self::One(values) => values.next().map(|&value| u64::from(value)),
            Self::Two(values) => values.next().map(|&value| u64::from(value)),
            Self::Four(values) => values.next().map(|&value| u64::from(value)),
            Self::Eight(values) => values.next().copied(),
        }
    }
}

/// The block that holds a position and the offset of the position in it.
#[inline]
fn place(at: u64) -> Option<(usize, usize)> {
    let block = usize::try_from(at / STEP).ok()?;
    let offset = usize::try_from(at % STEP).ok()?;
    Some((block, offset))
}

/// The line of memory that holds the value at an offset of a block of
/// values of one width.
#[inline]
fn spot(block: usize, offset: usize, width: u64) -> u64 {
    (block as u64) * SPAN + line(offset as u64, width)
}

/// A column of numbers.
///
/// The stored form is a list of blocks of at most 4096 values. Each block
/// holds its values in one, two, four or eight bytes each, the narrowest
/// width that holds its greatest value. Counts and positions are 64-bit
/// and the form does not depend on the target.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Column {
    blocks: Vec<Block>,
    /// The bytes that the values of the blocks take.
    packed: u64,
    len: u64,
}

impl Column {
    /// The bytes of the stored form.
    pub(crate) fn bytes(&self) -> u64 {
        let blocks = self.blocks.iter();
        blocks.fold(0, |sum, block| sum + HEADER + block.bytes())
    }

    /// The bytes the column requests besides itself. It reads no block.
    pub(crate) const fn memory(&self) -> u64 {
        bytes_of::<Block>(self.blocks.capacity()).saturating_add(self.packed)
    }

    /// The steps of a pass in order over every value.
    pub(crate) fn lines(&self) -> u64 {
        let blocks = self.blocks.iter();
        blocks.fold(0, |sum, block| sum + lines(block.bytes()))
    }

    /// The value at a position.
    pub(crate) fn get(&self, at: u64) -> Option<u64> {
        let (block, offset) = place(at)?;
        let (value, _) = self.blocks.get(block)?.read(offset)?;
        Some(value)
    }

    /// The line of memory that holds the value at a position.
    fn line(&self, at: u64) -> Option<u64> {
        let (block, offset) = place(at)?;
        let (count, width) = self.blocks.get(block)?.shape();
        ((offset as u64) < count).then(|| spot(block, offset, width))
    }

    /// The value at a position, once its line is paid for.
    #[inline]
    pub(crate) fn probe<A: Account + ?Sized>(
        &self,
        at: u64,
        reader: &mut Reader,
        account: &mut A,
    ) -> Result<Option<u64>, A::Stop> {
        let held = place(at).and_then(|(block, offset)| {
            let (value, width) = self.blocks.get(block)?.read(offset)?;
            Some((value, spot(block, offset, width)))
        });
        let Some((value, line)) = held else {
            return Ok(None);
        };
        reader.touch(line, account)?;
        Ok(Some(value))
    }

    /// The steps a reader takes to read the values from one position to
    /// another in order.
    pub(crate) fn pass(&self, low: u64, high: u64, reader: &mut Reader) -> u64 {
        let (mut steps, mut at) = (0, low);
        while at < high {
            let end = high.min((at / STEP + 1) * STEP);
            let (Some(first), Some(last)) = (self.line(at), self.line(end - 1)) else {
                break;
            };
            steps += reader.pass(first, last);
            at = end;
        }
        steps
    }

    /// The values from one position to another, in order.
    pub(crate) fn values(&self, low: u64, high: u64) -> Values<'_> {
        let high = high.min(self.len);
        let (block, offset) = place(low).unwrap_or((usize::MAX, 0));
        let first = self.blocks.get(block);
        let rest = self.blocks.get(block.saturating_add(1)..).unwrap_or(&[]);
        let none: &[u64] = &[];
        Values {
            piece: first.map_or(Piece::Eight(none.iter()), |held| held.piece(offset, BLOCK)),
            blocks: rest.iter(),
            left: high.saturating_sub(low),
        }
    }

    /// Appends the values from one position to another to a list. `wide`
    /// converts a value that a block holds in eight bytes.
    pub(crate) fn copy<T>(&self, low: u64, high: u64, out: &mut Vec<T>, wide: fn(u64) -> T)
    where
        T: From<u8> + From<u16> + From<u32>,
    {
        let mut at = low;
        while at < high.min(self.len) {
            let end = high.min((at / STEP + 1) * STEP);
            let Some((block, from)) = place(at) else {
                break;
            };
            let to = from + usize::try_from(end - at).unwrap_or(0);
            match self.blocks.get(block) {
                Some(Block::One(values)) => {
                    out.extend(part(values, from, to).iter().map(|&value| T::from(value)));
                }
                Some(Block::Two(values)) => {
                    out.extend(part(values, from, to).iter().map(|&value| T::from(value)));
                }
                Some(Block::Four(values)) => {
                    out.extend(part(values, from, to).iter().map(|&value| T::from(value)));
                }
                Some(Block::Eight(values)) => {
                    out.extend(part(values, from, to).iter().map(|&value| wide(value)));
                }
                None => break,
            }
            at = end;
        }
    }
}

/// Values of a column in order.
#[derive(Debug, Clone)]
pub(crate) struct Values<'a> {
    piece: Piece<'a>,
    blocks: Iter<'a, Block>,
    left: u64,
}

impl Iterator for Values<'_> {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        if self.left == 0 {
            return None;
        }
        loop {
            if let Some(value) = self.piece.next() {
                self.left -= 1;
                return Some(value);
            }
            self.piece = self.blocks.next()?.piece(0, BLOCK);
        }
    }
}

/// A column under construction.
#[derive(Debug, Default)]
pub(crate) struct Builder {
    blocks: Vec<Block>,
    pending: Vec<u64>,
    len: u64,
    /// The bytes that the values of those blocks take.
    packed: u64,
}

impl Builder {
    /// Appends a value. A block that fills is stored, and storing it
    /// spends the lines of its values. The values that wait and the stored
    /// blocks are held as memory before they are.
    pub(crate) fn push<A: Account + ?Sized>(
        &mut self,
        value: u64,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        grow(&mut self.pending, 1, account)?;
        self.pending.push(value);
        if self.pending.len() == BLOCK {
            self.seal(account)?;
        }
        Ok(())
    }

    /// Stores the values that wait for a block.
    fn seal<A: Account + ?Sized>(&mut self, account: &mut A) -> Result<(), A::Stop> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let width = width(&self.pending);
        let bytes = width * self.pending.len() as u64;
        account.spend(lines(bytes))?;
        account.hold(Quantity::Memory, bytes)?;
        grow(&mut self.blocks, 1, account)?;
        self.len += self.pending.len() as u64;
        let block = Block::pack(&self.pending, width);
        self.packed += block.bytes();
        self.blocks.push(block);
        self.pending.clear();
        Ok(())
    }

    /// The column of the values appended. It stays held as memory at
    /// [`Column::memory`].
    pub(crate) fn finish<A: Account + ?Sized>(
        mut self,
        account: &mut A,
    ) -> Result<Column, A::Stop> {
        self.seal(account)?;
        let waited = bytes_of::<u64>(self.pending.capacity());
        account.release(Quantity::Memory, waited);
        Ok(Column {
            blocks: self.blocks,
            packed: self.packed,
            len: self.len,
        })
    }
}
