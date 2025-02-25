mod ai;
mod app;
mod array2d;
mod block;
mod board;
mod game;
mod geometry;
mod history;
mod level;
mod moment;
mod render;
mod repr;
mod serde_utils;
mod system;
mod utils;

fn main() {
    smol::block_on(app::run());
}
