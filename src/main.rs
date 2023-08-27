mod app;
mod block;
mod board;
mod game;
mod geometry;
mod history;
mod level;
mod moment;
mod render;
mod system;

fn main() {
    smol::block_on(app::run());
}
