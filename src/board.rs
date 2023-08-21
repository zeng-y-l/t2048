//! 参见[`Board`]

use crate::{
    geometry::{Coord, Dir},
    level::Level,
};
use either::{Left, Right};
use itertools::Itertools;
#[cfg(test)]
use proptest::prelude::*;
use rand::prelude::*;
use std::{
    cell::Cell,
    hash::{Hash, Hasher},
    num::NonZeroUsize,
};

/// 盘面的基本操作，如滑动、生成。
/// 不包括逻辑，如判断是否生成、加分。
/// 更不包括动画、渲染、响应用户操作等。
#[derive(Debug)]
pub struct Board<E> {
    score: u64,
    cols: NonZeroUsize,
    /// 长度必然为列数乘以行数，非空
    cells: Box<[Option<(Level, E)>]>,
}

/// 只哈希盘面内容
impl<E> Hash for Board<E> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.cols.hash(state);
        for ele in &*self.cells {
            ele.as_ref().map(|(l, _)| l).hash(state);
        }
    }
}

/// 只判断盘面内容
impl<E> PartialEq for Board<E> {
    fn eq(&self, other: &Self) -> bool {
        self.cols == other.cols && self.iter_cells().eq(other.iter_cells())
    }
}
impl<E> Eq for Board<E> {}

pub trait World {
    type Block: Copy;
    fn spawn(&mut self, pos: Coord, level: Level) -> Self::Block;
    fn swipe(&mut self, block: Self::Block, dst: Coord, eliminate: bool);
}

fn iter_lines(
    size: Coord,
    dir: Dir,
) -> impl Iterator<Item = impl Iterator<Item = Coord> + Clone> + Clone {
    let step = |dir: Dir| move |&coord: &_| coord + dir;
    // 每行的开头
    let head = {
        let order = dir.axis().rotate().face(dir.positive());
        let rows = size[order.axis()];
        let start = if dir.positive() {
            Coord::new(0, 0)
        } else {
            size - Coord::new(1, 1)
        };
        std::iter::successors(Some(start), step(order)).take(rows)
    };
    let cols = size[dir.axis()];
    head.map(move |head| std::iter::successors(Some(head), step(dir)).take(cols))
}

fn get_index(size: Coord, Coord { x, y }: Coord) -> Option<usize> {
    (x < size.x && y < size.y).then_some(x + y * size.x)
}

impl<E: Copy> Board<E> {
    /// 输入其尺寸。如果总面积为零，则返回空。
    pub fn new(Coord { x, y }: Coord) -> Option<Self> {
        (y > 0).then_some(())?;
        Some(Self {
            score: 0,
            cols: x.try_into().ok()?,
            cells: vec![None; x * y].into_boxed_slice(),
        })
    }

    /// 往`dir`方向滑动
    pub fn swipe(&mut self, dir: Dir, world: &mut impl World<Block = E>) {
        // 我不想用`RefCell`。为此，我精心设计了结构，将只依赖大小而不依赖内容的方法提取。
        // 于此，得以在局部使用`Cell`，使用迭代器漂亮地编程，并在全局保持漂亮的可变性，还没有开销。
        let dir = dir.reverse(); // 朝北划则聚于北，坐北而朝南
        let size = self.size();
        let cells = Cell::from_mut(&mut *self.cells).as_slice_of_cells();
        for line in iter_lines(size, dir) {
            let line = line.map(|coord| (coord, &cells[get_index(size, coord).unwrap()]));
            let unwrap = |cell: &Cell<Option<_>>| cell.get().expect("格子为空");
            // 非空部分
            let compact = line.clone().map(|(_, c)| c).filter(|c| c.get().is_some());
            // 合并后
            let merge = compact.map(Left).coalesce(|pre, cur| {
                let pair = pre.left().zip(cur.left());
                pair.and_then(|(pre, cur)| {
                    let (level, _) = unwrap(pre);
                    (level == unwrap(cur).0).then_some(())?;
                    Some(Right((level.upgrade().expect("等级过高"), [pre, cur])))
                })
                .ok_or((pre, cur))
            });
            for (dst, src) in line.zip(merge) {
                match src {
                    Left(src) => {
                        world.swipe(unwrap(src).1, dst.0, false);
                        dst.1.swap(src);
                    }
                    Right((level, src)) => {
                        for src in &src {
                            let (level, block) = unwrap(src);
                            self.score += level.get().expect("分数太高").get();
                            world.swipe(block, dst.0, true);
                            src.set(None);
                        }
                        dst.1.set(Some((level, world.spawn(dst.0, level))));
                    }
                }
            }
        }
    }
}

impl<E> Board<E> {
    fn size(&self) -> Coord {
        let cols = self.cols.get();
        Coord::new(cols, self.cells.len() / cols)
    }

    pub fn score(&self) -> u64 {
        self.score
    }

    fn get_cell(&self, coord: Coord) -> &Option<(Level, E)> {
        &self.cells[get_index(self.size(), coord).expect("不在范围内")]
    }

    fn get_cell_mut(&mut self, coord: Coord) -> &mut Option<(Level, E)> {
        &mut self.cells[get_index(self.size(), coord).expect("不在范围内")]
    }

    pub fn get(&self, coord: Coord) -> Option<Level> {
        self.get_cell(coord).as_ref().map(|&(l, _)| l)
    }

    fn iter_coords(&self) -> impl Iterator<Item = Coord> {
        iter_lines(self.size(), Dir::Down /* 随意指定的方向 */).flatten()
    }

    fn iter_cells(&self) -> impl Iterator<Item = Option<Level>> + '_ {
        self.cells.iter().map(|c| c.as_ref().map(|&(l, _)| l))
    }

    pub fn spawn(&mut self, world: &mut impl World<Block = E>, rng: &mut impl Rng) -> bool {
        let coord = self
            .iter_coords()
            .filter(|&coord| self.get(coord).is_none())
            .choose(rng);
        if let Some(coord) = coord {
            let exp = if rng.gen_bool(0.9) { 1 } else { 2 };
            let level = Level {
                exp: exp.try_into().unwrap(),
            };
            *self.get_cell_mut(coord) = Some((level, world.spawn(coord, level)));
        }
        coord.is_some()
    }

    /// 判断能否继续游戏
    pub fn cont(&self) -> bool {
        iter_lines(self.size(), Dir::Down)
            .chain(iter_lines(self.size(), Dir::Right))
            .any(|line| {
                line.map(|coord| self.get(coord))
                    .tuple_windows()
                    .map(|(x, y)| Some(x? == y?))
                    .any(|eq| eq.unwrap_or(true))
            })
    }

    pub fn clone_to<W: World>(&self, world: &mut W) -> Board<W::Block> {
        let mut board = Board::new(self.size()).unwrap();
        board.score = self.score;
        self.iter_coords()
            .filter_map(|coord| Some((coord, self.get(coord)?)))
            .for_each(|(coord, level)| {
                *board.get_cell_mut(coord) = Some((level, world.spawn(coord, level)));
            });
        board
    }
}

impl World for () {
    type Block = ();
    fn spawn(&mut self, _pos: Coord, _level: Level) -> Self::Block {}
    fn swipe(&mut self, _block: Self::Block, _dst: Coord, _eliminate: bool) {}
}

#[cfg(test)]
impl<E: std::fmt::Debug + Arbitrary> Arbitrary for Board<E> {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_args: Self::Parameters) -> Self::Strategy {
        ((1..10usize), (1..10usize))
            .prop_map(|(cols, rows)| (cols, cols * rows))
            .prop_flat_map(|(cols, size)| {
                let element = any::<Option<(Level, E)>>();
                (Just(cols), prop::collection::vec(element, size..=size))
            })
            .prop_map(|(cols, cells)| Self {
                score: 0,
                cols: cols.try_into().unwrap(),
                cells: cells.into_boxed_slice(),
            })
            .boxed()
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use itertools::Itertools;

    fn new(exp: u8) -> Option<(Level, ())> {
        Some((
            Level {
                exp: exp.try_into().unwrap(),
            },
            (),
        ))
    }

    #[test]
    fn lines() {
        let board = Board {
            score: 0,
            cols: 3.try_into().unwrap(),
            cells: [1, 2, 3, 4, 5, 6, 7, 8, 9].map(new).into(),
        };
        let asteq = |dir, res: [[_; 3]; 3]| {
            assert_eq!(
                iter_lines(board.size(), dir)
                    .map(|l| l.map(|coord| *board.get_cell(coord)).collect_vec())
                    .collect_vec(),
                res.map(|l| l.map(new))
            );
        };
        asteq(Dir::Left, [[9, 8, 7], [6, 5, 4], [3, 2, 1]]);
        asteq(Dir::Right, [[1, 2, 3], [4, 5, 6], [7, 8, 9]]);
        asteq(Dir::Up, [[9, 6, 3], [8, 5, 2], [7, 4, 1]]);
        asteq(Dir::Down, [[1, 4, 7], [2, 5, 8], [3, 6, 9]]);
    }

    #[test]
    fn swipe() {
        let mut board = Board {
            score: 0,
            cols: 3.try_into().unwrap(),
            cells: [
                new(1),
                None,
                new(1),
                new(2),
                new(2),
                new(2),
                new(3),
                new(3),
                None,
                new(3),
                new(4),
                new(3),
            ]
            .into(),
        };
        board.swipe(Dir::Right, &mut ());
        assert_eq!(
            *board.cells,
            [
                None,
                None,
                new(2),
                None,
                new(2),
                new(3),
                None,
                None,
                new(4),
                new(3),
                new(4),
                new(3),
            ]
        );
    }

    #[test]
    fn cont() {
        let cont = |cells: [_; 4]| {
            Board {
                score: 0,
                cols: 2.try_into().unwrap(),
                cells: cells.into(),
            }
            .cont()
        };
        assert!(cont([new(1), None, new(2), new(3)]));
        assert!(cont([new(1), new(1), new(2), new(3)]));
        assert!(cont([new(1), new(2), new(3), new(2)]));
        assert!(!cont([new(1), new(2), new(2), new(1)]));
        assert!(!cont([new(1), new(2), new(3), new(4)]));
    }

    proptest!(
        #[test]
        fn lines_fuzz(board: Board<i32>, dir: Dir) {
            let size = board.size();
            let l = iter_lines(size, dir)
                .map(Itertools::collect_vec)
                .collect_vec();
            prop_assert!(l.iter().flatten().all_unique());
            prop_assert_eq!(l.len(), size[dir.axis().rotate()]);
            for l in l {
                assert_eq!(l.len(), size[dir.axis()]);
                for (&n, &p) in l.iter().skip(1).zip(&l) {
                    prop_assert_eq!(p + dir, Some(n));
                }
                for e in l {
                    prop_assert!(board.cells.len() > get_index(size, e).unwrap());
                }
            }
        }

        #[test]
        fn swipe_fuzz(board: Board<Level>, dir: Dir) {
            let size = board.size();
            let l = iter_lines(size, dir)
                .map(Itertools::collect_vec)
                .collect_vec();
            prop_assert!(l.iter().flatten().all_unique());
            prop_assert_eq!(l.len(), size[dir.axis().rotate()]);
            for l in l {
                assert_eq!(l.len(), size[dir.axis()]);
                for (&n, &p) in l.iter().skip(1).zip(&l) {
                    prop_assert_eq!(p + dir, Some(n));
                }
                for e in l {
                    prop_assert!(board.cells.len() > get_index(size, e).unwrap());
                }
            }
        }

        #[test]
        fn cont_fuzz(mut board: Board<()>, dir: Dir) {
            let cells = board.cells.clone();
            if !board.cont() {
                board.swipe(dir, &mut ());
                prop_assert_eq!(cells, board.cells);
            }
        }

        #[test]
        fn spawn_fuzz(mut board: Board<()>) {
            let blank = board.cells.iter().filter(|x| x.is_none()).count();
            prop_assert_eq!(board.spawn(&mut (), &mut thread_rng()), blank > 0);
            prop_assert_eq!(
                board.cells.iter().filter(|x| x.is_none()).count(),
                blank.saturating_sub(1)
            );
        }

        #[test]
        fn clone_fuzz(board: Board<()>) {
            prop_assert_eq!(board.clone_to(&mut ()), board);
        }
    );
}
