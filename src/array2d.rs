//! 参见[`Data2D`]

use self::succ::{CoordReducer, IndexReducer, LineReducer, ZipReducer};
use crate::{
    geometry::{Coord, Dir},
    repr::{BoxRepr, MutRepr, RefRepr, ReprMutUsz, ReprRefUsz, ReprUsz},
};
use std::{
    cell::Cell,
    num::NonZeroUsize,
    ops::{Index, IndexMut},
};

/// 非空的二维数组
pub struct Data2D<'a, T: 'a, R: ReprUsz> {
    cols: NonZeroUsize,
    /// 长度必然为列数乘以行数，非空
    ///
    /// ```text
    ///    |- cols=4 -|
    ///  +--0--1--2--3-- x
    /// 0|  0  1  2  3
    /// 1|  4  5  6  7
    /// 2|  8  9 10 11
    ///  y
    /// ```
    data: R::WrapUsz<'a, [T]>,
}

pub type Array2D<T> = Data2D<'static, T, BoxRepr>;
pub type Slice2D<'a, T> = Data2D<'a, T, RefRepr>;
pub type SliceMut2D<'a, T> = Data2D<'a, T, MutRepr>;

impl<T> Array2D<T> {
    /// 如果是空的
    pub fn new(size: Coord, val: T) -> Option<Self>
    where
        T: Clone,
    {
        (size.y != 0).then_some(())?;
        Some(Data2D {
            cols: NonZeroUsize::new(size.x)?,
            data: vec![val; size.x * size.y].into_boxed_slice(),
        })
    }
}

impl<'a, T: 'a, R: ReprUsz> Data2D<'a, T, R> {
    /// 即使返回 `Some`，也可能不存在对应下标
    fn get_index(&self, Coord { x, y }: Coord) -> Option<usize> {
        let cols = self.cols.get();
        (x < cols).then_some(x + y * cols)
    }

    /// 输入有效，输出就有效
    fn rec_index(&self, index: usize) -> Coord {
        let cols = self.cols.get();
        Coord::new(index % cols, index / cols)
    }
}

impl<'a, T: 'a, R: ReprRefUsz> Data2D<'a, T, R> {
    pub fn size(&self) -> Coord {
        let cols = self.cols.get();
        Coord::new(cols, R::borrow_unsized(&self.data).len() / cols)
    }

    pub fn get(&self, index: Coord) -> Option<&T> {
        let index = self.get_index(index)?;
        R::borrow_unsized(&self.data).get(index)
    }

    pub fn borrow(&self) -> Slice2D<T> {
        Data2D {
            cols: self.cols,
            data: R::borrow_unsized(&self.data),
        }
    }

    fn lines<L: LineReducer>(
        &self,
        dir: Dir,
    ) -> impl Iterator<Item = impl Iterator<Item = L::T> + Clone> + Clone {
        let size = self.size();
        let step = move |dir: Dir| move |prev: &_| L::step(size, dir, prev);
        // 每行的开头
        let head = {
            let order = dir.axis().rotate().face(dir.positive());
            let rows = size[order.axis()];
            let begin = if dir.positive() {
                L::init(size)
            } else {
                L::init_rev(size)
            };
            std::iter::successors(Some(begin), step(order)).take(rows)
        };
        let cols = size[dir.axis()];
        head.map(move |head| std::iter::successors(Some(head), step(dir)).take(cols))
    }

    pub fn walk_lines(
        &self,
        dir: Dir,
    ) -> impl Iterator<Item = impl Iterator<Item = Coord> + Clone> + Clone {
        self.lines::<CoordReducer>(dir)
    }

    pub fn iter_lines(
        &self,
        dir: Dir,
    ) -> impl Iterator<Item = impl Iterator<Item = &T> + Clone + '_> + Clone + '_ {
        let data = R::borrow_unsized(&self.data);
        self.lines::<IndexReducer>(dir)
            .map(move |line| line.map(|idx| &data[idx]))
    }

    pub fn enum_lines(
        &self,
        dir: Dir,
    ) -> impl Iterator<Item = impl Iterator<Item = (Coord, &T)> + Clone + '_> + Clone + '_ {
        let data = R::borrow_unsized(&self.data);
        self.lines::<ZipReducer<CoordReducer, IndexReducer>>(dir)
            .map(|line| line.map(|(c, idx)| (c, &data[idx])))
    }
}

impl<'a, T: 'a, R: ReprMutUsz> Data2D<'a, T, R> {
    pub fn get_mut(&mut self, index: Coord) -> Option<&mut T> {
        let index = self.get_index(index)?;
        R::borrow_mut_unsized(&mut self.data).get_mut(index)
    }

    pub fn as_cells(&mut self) -> Slice2D<Cell<T>> {
        Data2D {
            cols: self.cols,
            data: Cell::from_mut(R::borrow_mut_unsized(&mut self.data)).as_slice_of_cells(),
        }
    }

    pub fn borrow_mut(&mut self) -> SliceMut2D<T> {
        Data2D {
            cols: self.cols,
            data: R::borrow_mut_unsized(&mut self.data),
        }
    }
}

impl<'a, T, R: ReprUsz> Clone for Data2D<'a, T, R>
where
    R::WrapUsz<'a, [T]>: Clone,
{
    fn clone(&self) -> Self {
        Data2D {
            cols: self.cols,
            data: self.data.clone(),
        }
    }
}

impl<'a, T: 'a, R: ReprRefUsz> Index<Coord> for Data2D<'a, T, R> {
    type Output = T;
    fn index(&self, index: Coord) -> &Self::Output {
        self.get(index).expect("下标不存在")
    }
}
impl<'a, T: 'a, R: ReprMutUsz> IndexMut<Coord> for Data2D<'a, T, R> {
    fn index_mut(&mut self, index: Coord) -> &mut Self::Output {
        self.get_mut(index).expect("下标不存在")
    }
}

mod succ {
    use crate::geometry::{Coord, Dir};
    use std::marker::PhantomData;

    pub trait LineReducer {
        type T: Clone;
        fn init(size: Coord) -> Self::T;
        fn init_rev(size: Coord) -> Self::T;
        fn step(size: Coord, dir: Dir, prev: &Self::T) -> Option<Self::T>;
    }

    pub struct CoordReducer {}
    impl LineReducer for CoordReducer {
        type T = Coord;
        fn init(_: Coord) -> Self::T {
            Coord::new(0, 0)
        }
        fn init_rev(size: Coord) -> Self::T {
            size - Coord::new(1, 1)
        }
        fn step(_: Coord, dir: Dir, &prev: &Self::T) -> Option<Self::T> {
            prev + dir
        }
    }

    pub struct IndexReducer {}
    impl LineReducer for IndexReducer {
        type T = usize;
        fn init(_: Coord) -> Self::T {
            0
        }
        fn init_rev(Coord { x, y }: Coord) -> Self::T {
            x * y - 1
        }
        fn step(size: Coord, dir: Dir, &prev: &Self::T) -> Option<Self::T> {
            let cols = size.x as isize;
            let offset = match dir {
                Dir::Down => cols,
                Dir::Left => -1,
                Dir::Right => 1,
                Dir::Up => -cols,
            };
            prev.checked_add_signed(offset)
        }
    }

    pub struct ZipReducer<T1: LineReducer, T2: LineReducer> {
        _marker: PhantomData<(T1, T2)>,
    }
    impl<T1: LineReducer, T2: LineReducer> LineReducer for ZipReducer<T1, T2> {
        type T = (T1::T, T2::T);
        fn init(size: Coord) -> Self::T {
            (T1::init(size), T2::init(size))
        }
        fn init_rev(size: Coord) -> Self::T {
            (T1::init_rev(size), T2::init_rev(size))
        }
        fn step(size: Coord, dir: Dir, prev: &Self::T) -> Option<Self::T> {
            T1::step(size, dir, &prev.0).zip(T2::step(size, dir, &prev.1))
        }
    }
}

#[cfg(test)]
mod test {
    use super::Array2D;
    use crate::geometry::{Coord, Dir};
    use std::fmt::Debug;

    #[test]
    fn test() {
        let mut arr = Array2D::new(Coord::new(3, 2), 0).unwrap();
        arr[(0, 0).into()] = 1;
        arr[(1, 0).into()] = 4;
        arr[(2, 0).into()] = 5;
        arr[(0, 1).into()] = 9;
        arr[(1, 1).into()] = 8;

        fn asteq<T: PartialEq + Debug>(
            i: impl IntoIterator<Item = impl IntoIterator<Item = T>>,
            c: impl IntoIterator<Item = impl IntoIterator<Item = T>>,
        ) {
            for (i, c) in i.into_iter().zip(c.into_iter()) {
                for (i, c) in i.into_iter().zip(c.into_iter()) {
                    debug_assert_eq!(i, c);
                }
            }
        }

        asteq(arr.iter_lines(Dir::Left), &[[0, 8, 9], [5, 4, 1]]);
        asteq(arr.iter_lines(Dir::Down), &[[1, 9], [4, 8], [5, 0]]);
        asteq(
            arr.walk_lines(Dir::Right),
            [
                [(0, 0).into(), (1, 0).into(), (2, 0).into()],
                [(0, 1).into(), (1, 1).into(), (2, 1).into()],
            ],
        );
        asteq(
            arr.enum_lines(Dir::Up),
            [
                [((2, 1).into(), &0), ((2, 0).into(), &5)],
                [((1, 1).into(), &8), ((1, 0).into(), &4)],
                [((0, 1).into(), &9), ((0, 0).into(), &1)],
            ],
        );
    }
}
