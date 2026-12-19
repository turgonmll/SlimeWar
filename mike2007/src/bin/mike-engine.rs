//! mike-engine: Mike 2007 (the 2007 SlimeWar AI) speaking UAI on stdin/stdout.

use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let lines = std::io::stdin().lock().lines().map_while(Result::ok);
    mike2007::uai::run(lines, Arc::new(|line: &str| println!("{line}")));
}
