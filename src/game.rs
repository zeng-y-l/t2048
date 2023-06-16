use crate::{
    board::Board,
    geometry::{Coord, Dir},
    system::{BlockID, System},
};

pub struct Game {
    board: Board<BlockID>,
    system: System,
}

impl Game {
    /// 输入其尺寸。如果总面积为零，则返回空。
    pub fn new(size: Coord) -> Option<Self> {
        let mut board = Board::new(size)?;
        let mut system = System::new(size);
        system.show_score(false);
        board.spawn(&mut system);
        system.run(true);
        Some(Self { board, system })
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
            if board.spawn(system) {
                system.run(true);
            }
            system.show_score(!board.cont());
        }
    }
}
