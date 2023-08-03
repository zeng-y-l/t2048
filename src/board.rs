//! 参见[`Board`]

use crate::{
    geometry::{Coord, Dir},
    level::Level,
};
use itertools::{
    Either::{Left, Right},
    Itertools,
};
#[cfg(test)]
use proptest::prelude::*;
use rand::{prelude::*, rngs::OsRng};
use rand_pcg::Pcg64Mcg;
use std::{
    cell::Cell,
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    num::NonZeroUsize,
};

#[derive(Debug)]
pub enum RngOpt {
    Rng(Pcg64Mcg),
    Seed(u128),
}

impl RngOpt {
    pub fn new(seed: Option<u128>) -> Self {
        seed.map(Self::Seed).unwrap_or_else(|| Self::rng())
    }
    fn rng() -> Self {
        Self::Rng(Pcg64Mcg::from_rng(OsRng).expect("RNG生成失败"))
    }
}

/// 盘面的基本操作，如滑动、生成。
/// 不包括逻辑，如判断是否生成、加分。
/// 更不包括动画、渲染、响应用户操作等。
#[derive(Debug)]
pub struct Board<E> {
    cols: NonZeroUsize,
    /// 长度必然为列数乘以行数，非空
    cells: Box<[Option<(Level, E)>]>,
}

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
                            world.swipe(unwrap(src).1, dst.0, true);
                            src.set(None);
                        }
                        dst.1.set(Some((level, world.spawn(dst.0, level))));
                    }
                }
            }
        }
    }

    /// 判断能否继续游戏
    pub fn cont(&self) -> bool {
        let size = self.size();
        iter_lines(size, Dir::Down)
            .chain(iter_lines(size, Dir::Right))
            .any(|line| {
                line.map(|coord| self.cells[get_index(size, coord).unwrap()])
                    .map(|block| Some(block?.0))
                    .tuple_windows()
                    .map(|(x, y)| Some(x? == y?))
                    .any(|eq| eq.unwrap_or(true))
            })
    }

    fn gen_rng(&self, seed: u128) -> Pcg64Mcg {
        let state = &mut DefaultHasher::new();

        seed.hash(state);
        self.cols.hash(state);
        for &ele in &*self.cells {
            ele.map(|(l, _)| l).hash(state);
        }

        Pcg64Mcg::seed_from_u64(state.finish())
    }

    pub fn spawn(&mut self, world: &mut impl World<Block = E>, rng_opt: &mut RngOpt) -> bool {
        let mut rng;
        let rng = match rng_opt {
            RngOpt::Seed(seed) => {
                rng = self.gen_rng(*seed);
                &mut rng
            }
            RngOpt::Rng(ref mut rng) => rng,
        };
        self.spawn_with_rng(world, rng)
    }

    fn spawn_with_rng(&mut self, world: &mut impl World<Block = E>, rng: &mut impl Rng) -> bool {
        let size = self.size();
        let coord = iter_lines(size, Dir::Down)
            .flatten()
            .map(|coord| (coord, get_index(size, coord).unwrap()))
            .filter(|&(_, index)| self.cells[index].is_none())
            .choose(rng);
        if let Some((coord, index)) = coord {
            let exp = if rng.gen_bool(0.9) { 1 } else { 2 };
            let level = Level {
                exp: exp.try_into().unwrap(),
            };
            self.cells[index] = Some((level, world.spawn(coord, level)));
        }
        coord.is_some()
    }
}

impl<E> Board<E> {
    fn size(&self) -> Coord {
        let cols = self.cols.get();
        Coord::new(cols, self.cells.len() / cols)
    }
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

    struct WorldI;
    impl World for WorldI {
        type Block = ();
        fn spawn(&mut self, _pos: Coord, _level: Level) -> Self::Block {}
        fn swipe(&mut self, _block: Self::Block, _dst: Coord, _eliminate: bool) {}
    }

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
            cols: 3.try_into().unwrap(),
            cells: [1, 2, 3, 4, 5, 6, 7, 8, 9].map(new).into(),
        };
        let asteq = |dir, res: [[_; 3]; 3]| {
            let size = board.size();
            assert_eq!(
                iter_lines(size, dir)
                    .map(|l| l
                        .map(|coord| board.cells[get_index(size, coord).unwrap()])
                        .collect_vec())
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
        board.swipe(Dir::Right, &mut WorldI);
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
                board.swipe(dir, &mut WorldI);
                prop_assert_eq!(cells, board.cells);
            }
        }

        #[test]
        fn spawn_fuzz(mut board: Board<()>) {
            let blank = board.cells.iter().filter(|x| x.is_none()).count();
            prop_assert_eq!(board.spawn(&mut WorldI, &mut RngOpt::rng()), blank > 0);
            prop_assert_eq!(
                board.cells.iter().filter(|x| x.is_none()).count(),
                blank.saturating_sub(1)
            );
        }
    );
}
