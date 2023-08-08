use crate::{
    board::Board,
    geometry::{Coord, Dir},
    system::{BlockID, System},
};
use itertools::Either::{self, Left, Right};
use rand::{rngs::OsRng, SeedableRng};
use rand_pcg::Pcg64Mcg;
use rand_seeder::Seeder;

pub struct Game {
    board: Board<BlockID>,
    system: System,
    rng: Either<Pcg64Mcg, u128>,
}

fn new_rng() -> Pcg64Mcg {
    Pcg64Mcg::from_rng(OsRng).expect("RNG生成失败")
}

impl Game {
    /// 如果总面积为零，则返回空。
    pub async fn new(size: Coord, seed: Option<u128>) -> Option<Self> {
        let mut g = Self {
            board: Board::new(size)?,
            system: System::new(size),
            rng: seed.map_or_else(|| Left(new_rng()), Right),
        };
        g.system.show_score(false);
        g.spawn();
        g.system.run(true).await;
        Some(g)
    }

    pub async fn swipe(&mut self, dir: Dir) {
        self.board.swipe(dir, &mut self.system);
        if self.system.move_effect() {
            self.system.run(false).await;
            if self.system.spawn_effect() {
                self.system.run(true).await;
            }
            self.system.do_remove();
            if self.spawn() {
                self.system.run(true).await;
            }
            self.system.show_score(!self.board.cont());
        }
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
