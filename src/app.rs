use crate::{
    game::Game,
    geometry::Dir,
    moment::{Moment, Until},
};
use clap::Parser;
use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind};
use smol::{
    future::{zip, FutureExt},
    prelude::*,
};
use std::{future::ready, pin::pin};

#[derive(Parser)]
#[command(version, author)]
/// 2048 的 TUI 界面
///
/// 方向键以滑动。Esc 以退出。u 键以撤销。
struct Opt {
    /// 格子列数
    #[arg(short = 'W', long, default_value_t = 4)]
    width: usize,
    /// 格子行数
    #[arg(short = 'H', long, default_value_t = 4)]
    height: usize,
    /// 最多保存多少次操作记录，默认无限
    #[arg(short, long)]
    max_history: Option<usize>,
    /// 令生成的块只取决于局面与该值
    #[arg(short, long)]
    deterministic: Option<u128>,
}

enum Action {
    Swipe(Dir),
    Undo,
    Quit,
}

fn channel() -> (oneshot::Sender<()>, impl Moment) {
    let (s, r) = oneshot::channel();
    let r = Until::new(async { r.await.expect("接收失败") });
    (s, r)
}

fn input() -> impl Stream<Item = Action> {
    EventStream::new()
        .filter_map(|e| match e.expect("读取事件错误") {
            Event::Key(e) => Some(e),
            _ => None,
        })
        .filter(|e| KeyEventKind::Press == e.kind)
        .filter_map(|e| match e.code {
            KeyCode::Up => Some(Action::Swipe(Dir::Up)),
            KeyCode::Down => Some(Action::Swipe(Dir::Down)),
            KeyCode::Left => Some(Action::Swipe(Dir::Left)),
            KeyCode::Right => Some(Action::Swipe(Dir::Right)),
            KeyCode::Char('u') => Some(Action::Undo),
            KeyCode::Esc => Some(Action::Quit),
            _ => None,
        })
}

impl Opt {
    async fn run(self) {
        let mut game =
            Game::new((self.width, self.height).into(), self.deterministic).expect("尺寸错误");
        if let Some(max_history) = self.max_history {
            game.set_max_history(max_history);
        }

        let (mut stop_s, stop_r) = channel();
        let mut stop_r = pin!(stop_r);

        let mut anim = game.init(stop_r.as_mut()).boxed_local();
        let mut input = input();

        loop {
            let input = async {
                let dir = input.next().await.expect("没有事件");
                stop_s.send(()).expect("发送失败");
                dir
            };
            let action = zip(input, anim).await.0;

            let (s, r) = channel();
            stop_s = s;
            stop_r.set(r);
            let stop = stop_r.as_mut();

            anim = match action {
                Action::Swipe(dir) => Some(game.swipe(dir, stop).boxed_local()),
                Action::Undo => game.undo(stop).map(FutureExt::boxed_local),
                Action::Quit => break,
            }
            .unwrap_or_else(|| ready(()).boxed_local());
        }
    }
}

pub async fn run() {
    Opt::parse().run().await;
}
