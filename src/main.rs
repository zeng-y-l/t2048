mod app;
mod block;
mod board;
mod game;
mod geometry;
mod level;
mod render;
mod system;
mod until;

fn main() {
    smol::block_on(app::run());
}
