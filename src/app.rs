use crate::{game::Game, geometry::Dir, moment::Until};
use clap::Parser;
use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind};
use smol::prelude::*;
use std::{future::pending, pin::pin};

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
        let mut game =
            Game::new((self.width, self.height).into(), self.deterministic).expect("尺寸错误");
        game.init(stop.as_mut()).await;

        let mut input = EventStream::new()
            .filter_map(|e| match e.expect("读取事件错误") {
                Event::Key(e) => Some(e),
                _ => None,
            })
            .filter(|e| KeyEventKind::Press == e.kind)
            .filter_map(|e| match e.code {
                KeyCode::Up => Some(Some(Dir::Up)),
                KeyCode::Down => Some(Some(Dir::Down)),
                KeyCode::Left => Some(Some(Dir::Left)),
                KeyCode::Right => Some(Some(Dir::Right)),
                KeyCode::Esc => Some(None),
                _ => None,
            });

        loop {
            let dir = match input.next().await.expect("没有事件") {
                Some(dir) => dir,
                None => break,
            };
            game.swipe(dir, stop.as_mut()).await;
        }
    }
}

pub async fn run() {
    Opt::parse().run().await;
}
