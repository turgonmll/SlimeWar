//! Mike 2007: Michael Levin's SlimeWar AI from his 2006-2007 thesis,
//! ported from C to Rust in 2026 with its bugs fixed. The game window runs
//! it: built in on Android, as `mike-engine` (UAI) on Linux and Windows. The
//! 2007 game itself, with its C source, is in original-2007/.
//!
//! The 2007 AI had two searches: compy2 (here `maiid`, up to 64 squares)
//! and compy1 for bigger boards. compy1 was dropped on 2026-12-10, so
//! Mike 2007 plays boards of up to 64 squares; above
//! that the game offers Atlas (claude-ai/src/atlas.rs) instead.
//!
//! SlimeWar an Ataxx Clone. Copyright (C) 2006 Michael Levin.
//! GNU General Public License v2 or later.

pub mod board;
pub mod maiid;
pub mod search;
pub mod uai;
