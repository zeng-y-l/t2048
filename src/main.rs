mod app;
mod block;
mod board;
mod game;
mod geometry;
mod level;
mod render;
mod system;

fn main() {
    smol::block_on(app::run());
}
