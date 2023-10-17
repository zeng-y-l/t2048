use crate::{
    board::Board,
    geometry::{Coord, Dir},
    history::History,
    moment::Moment,
    system::{BlockID, System},
};
use either::{Either, Left, Right};
use rand::{rngs::OsRng, SeedableRng};
use rand_pcg::Pcg64Mcg;
use rand_seeder::Seeder;
use std::{future::Future, pin::Pin};

pub struct Game<'a> {
    board: Board<'a, BlockID>,
    system: System,
    history: History<Board<'a, ()>>,
    rng: Either<Pcg64Mcg, u128>,
}

fn new_rng() -> Pcg64Mcg {
    Pcg64Mcg::from_rng(OsRng).expect("RNG生成失败")
}

impl Game<'_> {
    /// 如果总面积为零，则返回空。
    pub fn new(size: Coord, seed: Option<u128>) -> Option<Self> {
        Some(Self {
            board: Board::new(size)?,
            system: System::new(size),
            history: History::new(),
            rng: seed.map_or_else(|| Left(new_rng()), Right),
        })
    }

    pub fn set_max_history(&mut self, max_history: usize) {
        self.history.set_max(max_history);
    }

    /// 创建之后应当调用，不要多次调用
    pub async fn init(&mut self, stop: Pin<&mut impl Moment>) {
        self.system.show_score(self.board.score(), false);
        self.spawn();
        self.system.run(true, stop).await;
    }

    pub async fn swipe<'a>(&'a mut self, dir: Dir, mut stop: Pin<&'a mut impl Moment>) {
        let prev = self.board.clone_to(&mut ());
        self.board.swipe(dir, &mut self.system);
        if self.system.move_effect() {
            self.history.push(prev);
            self.system.run(false, stop.as_mut()).await;
            if self.system.spawn_effect() {
                self.system.run(true, stop.as_mut()).await;
            }
            self.system.do_remove();
            if self.spawn() {
                self.system.run(true, stop).await;
            }
            self.show_score();
        }
    }

    pub fn undo<'a>(
        &'a mut self,
        stop: Pin<&'a mut impl Moment>,
    ) -> Option<impl Future<Output = ()> + 'a> {
        let prev = self.history.pop()?;
        self.system.clear();
        self.board = prev.clone_to(&mut self.system);
        self.show_score();
        Some(self.system.run(true, stop))
    }

    fn show_score(&mut self) {
        self.system
            .show_score(self.board.score(), !self.board.cont());
    }

    fn spawn(&mut self) -> bool {
        let mut rng;
        let rng = match self.rng {
            Left(ref mut rng) => rng,
            Right(seed) => {
                rng = Seeder::from((seed, &self.board)).make_rng();
                &mut rng
            }
        };
        self.board.spawn(&mut self.system, rng)
    }
}
