use crate::{
    board::{Board, RngOpt},
    geometry::{Coord, Dir},
    system::{BlockID, System},
};

pub struct Game {
    board: Board<BlockID>,
    system: System,
    rng_opt: RngOpt,
}

impl Game {
    /// 如果总面积为零，则返回空。
    pub fn new(size: Coord, seed: Option<u128>) -> Option<Self> {
        let mut g = Self {
            board: Board::new(size)?,
            system: System::new(size),
            rng_opt: RngOpt::new(seed),
        };
        g.system.show_score(false);
        g.board.spawn(&mut g.system, &mut g.rng_opt);
        g.system.run(true);
        Some(g)
    }

    pub fn swipe(&mut self, dir: Dir) {
        let board = &mut self.board;
        let system = &mut self.system;
        board.swipe(dir, system);
        if system.move_effect() {
            system.run(false);
            if system.spawn_effect() {
                system.run(true);
            }
            system.do_remove();
            if board.spawn(system, &mut self.rng_opt) {
                system.run(true);
            }
            system.show_score(!board.cont());
        }
    }
}
