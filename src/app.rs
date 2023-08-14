use crate::{game::Game, geometry::Dir, until::Until};
use clap::Parser;
use crossterm::event::{poll, read, Event, KeyCode, KeyEventKind};
use smol::prelude::*;
use std::{future::pending, pin::pin, time::Duration};

#[derive(Parser)]
#[command(about = "2048 的 TUI 界面", author = "ZengYL")]
struct Opt {
    /// 格子列数
    #[arg(short = 'W', long, default_value_t = 4)]
    width: usize,
    /// 格子行数
    #[arg(short = 'H', long, default_value_t = 4)]
    height: usize,
    /// 积压其动画中的按键
    #[arg(short, long)]
    queue: bool,
    /// 令生成的块只取决于局面与该值
    #[arg(short, long)]
    deterministic: Option<u128>,
}

impl Opt {
    async fn run(self) {
        let mut stop = pin!(Until::new(pending()));
        let mut game = Game::new(
            (self.width, self.height).into(),
            self.deterministic,
            stop.as_mut(),
        )
        .await
        .expect("尺寸错误");
        loop {
            // 清除此前的事件
            while !self.queue && poll(Duration::ZERO).expect("读取事件错误") {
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
            game.swipe(dir, stop.as_mut()).await;
        }
    }
}

pub async fn run() {
    Opt::parse().run().await;
}
