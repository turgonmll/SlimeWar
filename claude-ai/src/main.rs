//! claude-engine: Claude's Ataxx engine, speaking UAI on stdin/stdout.
//! The commands are listed in uai.rs.

use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let lines = std::io::stdin().lock().lines().map_while(Result::ok);
    claude_ataxx::uai::run(lines, Arc::new(|line: &str| println!("{line}")));
}
