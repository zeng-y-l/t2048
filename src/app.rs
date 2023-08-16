use crate::{
    game::Game,
    geometry::Dir,
    moment::{Moment, Until},
};
use clap::Parser;
use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind};
use smol::{future::zip, prelude::*};
use std::pin::pin;

#[derive(Parser)]
#[command(about = "2048 的 TUI 界面", author = "ZengYL")]
struct Opt {
    /// 格子列数
    #[arg(short = 'W', long, default_value_t = 4)]
    width: usize,
    /// 格子行数
    #[arg(short = 'H', long, default_value_t = 4)]
    height: usize,
    /// 令生成的块只取决于局面与该值
    #[arg(short, long)]
    deterministic: Option<u128>,
}

fn channel() -> (oneshot::Sender<()>, impl Moment) {
    let (s, r) = oneshot::channel();
    let r = Until::new(async { r.await.expect("接收失败") });
    (s, r)
}

fn input() -> impl Stream<Item = Option<Dir>> {
    EventStream::new()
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
        })
}

impl Opt {
    async fn run(self) {
        let (mut stop_s, stop_r) = channel();
        let mut stop_r = pin!(stop_r);

        let mut game =
            Game::new((self.width, self.height).into(), self.deterministic).expect("尺寸错误");

        let mut anim = game.init(stop_r.as_mut()).boxed_local();

        let mut input = input();

        loop {
            let input = async {
                let dir = input.next().await.expect("没有事件");
                stop_s.send(()).expect("发送失败");
                dir
            };
            let dir = match zip(input, anim).await.0 {
                Some(dir) => dir,
                None => break,
            };

            let (s, r) = channel();
            stop_s = s;
            stop_r.set(r);

            anim = game.swipe(dir, stop_r.as_mut()).boxed_local();
        }
    }
}

pub async fn run() {
    Opt::parse().run().await;
}
