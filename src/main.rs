use crossterm::event::{poll, read, Event, KeyCode, KeyEventKind};
use game::Game;
use geometry::Dir;
use std::time::Duration;

mod block;
mod board;
mod game;
mod geometry;
mod level;
mod render;
mod system;

fn main() {
    let mut game = Game::new((4, 4).into()).unwrap();
    loop {
        // 清除此前的事件
        while poll(Duration::ZERO).expect("读取事件错误") {
            read().expect("读取事件错误");
        }
        let code = match read().expect("读取事件错误") {
            Event::Key(e) if KeyEventKind::Press == e.kind => e.code,
            _ => continue,
        };
        let dir = match code {
            KeyCode::Up => Dir::Up,
            KeyCode::Down => Dir::Down,
            KeyCode::Left => Dir::Left,
            KeyCode::Right => Dir::Right,
            KeyCode::Esc => break,
            _ => continue,
        };
        game.swipe(dir);
    }
}
