// No console window next to the game on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

//! SlimeWar game window. The AI is a separate program that this window
//! talks to over the UAI protocol: mike-engine (Mike 2007, Michael Levin's
//! 2007 AI in Rust) or claude-engine (Claude Net and Sprout, 2026), chosen
//! per player.

use slimewar::{app, engine, sprites};
use std::path::PathBuf;

const USAGE: &str = "Usage: slimewar [options]
  --engine PATH         program for Mike 2007, both players (default: mike-engine next to this program, else on the PATH)
  --engine1 PATH        the same for player 1 (Crono) only
  --engine2 PATH        the same for player 2 (Magus) only
  --claude-engine PATH  program for Claude Net and Sprout (default: claude-engine next to this program, else on the PATH)
  --skin NAME      the slimes' look (jelly, ink, retro)
Logs and wonlog.txt are written to ~/.local/state/slimewar/ (Windows: %LOCALAPPDATA%\\SlimeWar).";

fn main() -> eframe::Result {
    let mike = engine::default_path(app::ENGINE_NAMES[0]);
    let claude = engine::default_path(app::ENGINE_NAMES[1]);
    let mut engines = [[mike.clone(), claude.clone()], [mike, claude]];
    let mut skin = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || {
            args.next().unwrap_or_else(|| {
                eprintln!("{a} needs a value\n{USAGE}");
                std::process::exit(1)
            })
        };
        match a.as_str() {
            "--engine" => {
                let p = PathBuf::from(value());
                engines[0][0] = p.clone();
                engines[1][0] = p;
            }
            "--engine1" => engines[0][0] = PathBuf::from(value()),
            "--engine2" => engines[1][0] = PathBuf::from(value()),
            "--claude-engine" => {
                let p = PathBuf::from(value());
                engines[0][1] = p.clone();
                engines[1][1] = p;
            }
            "--skin" => {
                let s = value();
                if !sprites::has_skin(&s) {
                    let names: Vec<&str> = sprites::skins().iter().map(|(id, _)| *id).collect();
                    eprintln!("unknown skin {s}: this copy has {}", names.join(", "));
                    std::process::exit(1);
                }
                skin = Some(s);
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => {
                eprintln!("unknown option {a}\n{USAGE}");
                std::process::exit(1);
            }
        }
    }

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("SlimeWar")
        .with_app_id("slimewar")
        .with_inner_size([900.0, 680.0])
        .with_min_inner_size([520.0, 400.0]);
    if let Some(icon) = sprites::icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("slimewar", options, Box::new(|cc| Ok(Box::new(app::App::new(cc, engines, skin)))))
}
