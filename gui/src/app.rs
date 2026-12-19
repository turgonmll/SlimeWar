//! The game window.

use crate::anim::{self, Anim, Gait};
use crate::engine::{self, Engine, Event};
use crate::game::{Game, Outcome, Record};
use crate::logs::{self, GameLog};
use crate::rules::{Board, MAX_SIZE, MIN_SIZE, Move, Side, Sq, distance, other};
use crate::sprites::{self, Skin, Sprite};
use crate::widgets;
use eframe::egui::{
    self, Align2, Color32, FontId, Key, Modifiers, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const SLIME_NAMES: [&str; 2] = ["Player 1", "Player 2"];

/// A phone or tablet: tap controls instead of keys, only the built-in AI.
const TOUCH: bool = cfg!(target_os = "android");

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Ai {
    /// Michael Levin's 2007 AI, the Rust port (mike-engine). Until
    /// 2026-12-10 the window offered the 2007 C engine's automatic, compy1
    /// and compy2 modes; players saved with them get Mike 2007.
    #[serde(alias = "Auto", alias = "Compy1", alias = "Compy2")]
    Mike2007,
    /// Claude's 2026 AI (claude-engine). Claude Alpha and Claude Basic were
    /// dropped from the menu on 2026-12-10 (Net beats both); players saved
    /// with them get Net.
    #[serde(alias = "ClaudeAlpha", alias = "ClaudeBasic")]
    ClaudeNet,
    /// Atlas, Claude's AI for boards over 64 squares (inside claude-engine),
    /// where Mike 2007 and Claude Net cannot play
    Atlas,
    /// Sprout, the easy opponent in three levels, any board size (inside
    /// claude-engine, not a Claude Net level)
    Sprout,
    SproutMedium,
    SproutHard,
    /// Sprout with its habits set by hand (PlayerCfg::sprout)
    SproutCustom,
}

/// Which program plays: 0 = mike-engine (Mike 2007), 1 = claude-engine.
pub const ENGINE_NAMES: [&str; 2] = ["mike-engine", "claude-engine"];

impl Ai {
    const ALL: [Ai; 7] =
        [Ai::Mike2007, Ai::ClaudeNet, Ai::Atlas, Ai::Sprout, Ai::SproutMedium, Ai::SproutHard, Ai::SproutCustom];
    fn program(self) -> usize {
        match self {
            Ai::Mike2007 => 0,
            Ai::ClaudeNet | Ai::Atlas | Ai::Sprout | Ai::SproutMedium | Ai::SproutHard | Ai::SproutCustom => 1,
        }
    }
    /// Whether this AI plays a board of `squares` squares: Mike 2007 and
    /// Claude Net up to 64, Atlas and Sprout on every size.
    fn plays(self, squares: usize) -> bool {
        match self {
            Ai::Mike2007 | Ai::ClaudeNet => squares <= 64,
            // made for big boards, but offered on small ones too (testing)
            Ai::Atlas | Ai::Sprout | Ai::SproutMedium | Ai::SproutHard | Ai::SproutCustom => true,
        }
    }
    fn is_sprout(self) -> bool {
        matches!(self, Ai::Sprout | Ai::SproutMedium | Ai::SproutHard | Ai::SproutCustom)
    }
    /// This AI, or the one that takes its place on a board of `squares`.
    fn for_size(self, squares: usize) -> Ai {
        match self {
            ai if ai.plays(squares) => ai,
            _ => Ai::Atlas,
        }
    }
    /// The setoption line choosing this AI inside its program, if any.
    fn option(self) -> Option<&'static str> {
        match self {
            Ai::Mike2007 => None,
            Ai::ClaudeNet => Some("setoption name Variant value net"),
            Ai::Atlas => Some("setoption name Variant value atlas"),
            Ai::Sprout => Some("setoption name Variant value sprout"),
            Ai::SproutMedium => Some("setoption name Variant value sprout-medium"),
            Ai::SproutHard => Some("setoption name Variant value sprout-hard"),
            // its habits are sent first, see start_search
            Ai::SproutCustom => Some("setoption name Variant value sprout-custom"),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Ai::Mike2007 => "Mike 2007",
            // the version of claude-ai/ this window was built with (build.rs)
            Ai::ClaudeNet => concat!("Claude Net ", env!("CLAUDE_NET_VERSION"), " (2026)"),
            Ai::Atlas => "Atlas (for big boards)",
            Ai::Sprout => "Sprout easy",
            Ai::SproutMedium => "Sprout medium",
            Ai::SproutHard => "Sprout hard",
            Ai::SproutCustom => "Sprout custom",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct PlayerCfg {
    pub computer: bool,
    /// Max time per move in centiseconds (the 2007 menu's "Max Time").
    pub time_cs: u32,
    /// Most moves ahead the AI looks; 0: no limit (the time decides).
    pub depth: u32,
    pub ai: Ai,
    /// "Custom" in the New Game dialog: any AI with its time and depth.
    /// Otherwise a computer player is Easy, Medium or Hard (the Sprout levels).
    pub custom: bool,
    /// Sprout waits SPROUT_PAUSE before its move appears (off: at once).
    pub pause: bool,
    /// Sprout custom's habits: notice %, reply %, moves read ahead, lines
    /// followed, misjudgement in hundredths of a slime (claude-engine's
    /// Sprout* options)
    pub sprout: [i32; 5],
}

/// Sprout custom starts like Medium.
const SPROUT_DEFAULT: [i32; 5] = [70, 0, 3, 3, 80];

impl Default for PlayerCfg {
    fn default() -> Self {
        let ai = Ai::Mike2007;
        PlayerCfg { computer: false, time_cs: 50, depth: 5, ai, custom: true, pause: true, sprout: SPROUT_DEFAULT }
    }
}

/// The choice at the top of each player's card in the New Game dialog.
#[derive(Clone, Copy, PartialEq)]
enum Opponent {
    Human,
    Easy,
    Medium,
    Hard,
    Custom,
}

impl PlayerCfg {
    fn opponent(&self) -> Opponent {
        match (self.computer, self.custom, self.ai) {
            (false, _, _) => Opponent::Human,
            (true, false, Ai::Sprout) => Opponent::Easy,
            (true, false, Ai::SproutMedium) => Opponent::Medium,
            (true, false, Ai::SproutHard) => Opponent::Hard,
            _ => Opponent::Custom,
        }
    }

    fn set_opponent(&mut self, o: Opponent, squares: usize) {
        self.computer = o != Opponent::Human;
        match o {
            Opponent::Human => {}
            Opponent::Easy => (self.ai, self.custom) = (Ai::Sprout, false),
            Opponent::Medium => (self.ai, self.custom) = (Ai::SproutMedium, false),
            Opponent::Hard => (self.ai, self.custom) = (Ai::SproutHard, false),
            Opponent::Custom => {
                // from a Sprout level, Custom starts with the strongest AI
                if !self.custom && self.ai.is_sprout() {
                    self.ai = Ai::ClaudeNet.for_size(squares);
                    self.depth = 0; // let the time decide
                }
                self.custom = true;
            }
        }
    }

    /// Who plays, for the side panel: "Human", "Medium", or the AI with its
    /// limits.
    fn describe(&self) -> String {
        match self.opponent() {
            Opponent::Human => "Human".into(),
            Opponent::Easy => "Easy".into(),
            Opponent::Medium => "Medium".into(),
            Opponent::Hard => "Hard".into(),
            Opponent::Custom if self.ai.is_sprout() => self.ai.label().into(),
            Opponent::Custom if self.depth == 0 => format!("{}, {}", self.ai.label(), format_time(self.time_cs)),
            Opponent::Custom => format!("{}, {}, depth {}", self.ai.label(), format_time(self.time_cs), self.depth),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Theme {
    System,
    Dark,
    Light,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub players: [PlayerCfg; 2],
    pub width: usize,
    pub height: usize,
    /// 0 off, 1 conversions only, 2 full (the 2007 "Animate" setting).
    pub animation: u8,
    /// Which slimes are shown (sprites::skins). Saved under a new name since
    /// the jelly slimes came (2026-12-17), so everyone starts with those once.
    #[serde(rename = "look")]
    pub skin: String,
    pub theme: Theme,
    pub show_moves: bool,
    /// The AI's memory pool in MB (the engine's Memory option).
    pub memory_mb: u32,
}

impl Default for Settings {
    fn default() -> Self {
        // player 1 the computer (Medium), player 2 human, as the 2007 menu
        // had it with its own AI
        Settings {
            players: [
                PlayerCfg { computer: true, ai: Ai::SproutMedium, custom: false, ..PlayerCfg::default() },
                PlayerCfg::default(),
            ],
            width: 7,
            height: 7,
            animation: 2,
            skin: sprites::default_skin().into(),
            theme: Theme::System,
            show_moves: true,
            memory_mb: if TOUCH { 64 } else { 256 },
        }
    }
}

/// A search the engine is running for us.
struct Search {
    side: Side,
    started: Instant,
    limit_cs: u32,
    depth: Option<u32>,
    score: Option<i32>,
    /// Sprout's move, held back until SPROUT_PAUSE has passed (it answers
    /// at once, which feels abrupt from a human-like opponent)
    held: Option<String>,
}

/// The least time Sprout seems to think before its move appears.
const SPROUT_PAUSE: Duration = Duration::from_millis(700);

struct EngineSlot {
    /// mike-engine and claude-engine (see `Ai::program`)
    paths: [PathBuf; 2],
    /// which of the two `engine` is running
    program: usize,
    engine: Option<Engine>,
    /// Answers to searches we called off, still to come.
    ignore: u32,
    memory_sent: Option<u32>,
    /// Last score this side's computer gave (shown as "eval").
    eval: Option<i32>,
}

pub struct App {
    settings: Settings,
    /// What the New Game dialog shows; becomes `settings` on Start/Resume.
    draft: Settings,
    setup_open: bool,
    /// show the New Game dialog from its top next time (phones scroll it)
    setup_from_top: bool,
    game: Game,
    started: bool,
    /// After Undo: the game waits (2007 "undo mode") until a move or D.
    review: bool,
    selected: Option<Sq>,
    turn_start: Option<Instant>,
    search: Option<Search>,
    engines: [EngineSlot; 2],
    anim: Option<Anim>,
    log: GameLog,
    error: Option<String>,
    quit_now: bool,
    show_rules: bool,
    show_about: bool,
    skin: Option<Skin>,
    /// Android: the window's edges covered by the status and navigation
    /// bars, in pixels (left, top, right, bottom)
    insets: Option<Box<dyn Fn() -> [i32; 4]>>,
}

const STORAGE_KEY: &str = "settings";

impl App {
    /// `engine_paths[player]` = [mike-engine, claude-engine]
    pub fn new(cc: &eframe::CreationContext<'_>, engine_paths: [[PathBuf; 2]; 2], skin: Option<String>) -> App {
        let mut settings: Settings = cc.storage.and_then(|s| eframe::get_value(s, STORAGE_KEY)).unwrap_or_default();
        if let Some(skin) = skin {
            settings.skin = skin;
        }
        // e.g. a look this copy no longer has
        if !sprites::has_skin(&settings.skin) {
            settings.skin = sprites::default_skin().into();
        }
        settings.width = settings.width.clamp(MIN_SIZE, MAX_SIZE);
        settings.height = settings.height.clamp(MIN_SIZE, MAX_SIZE);
        let squares = settings.width * settings.height;
        for p in &mut settings.players {
            p.ai = p.ai.for_size(squares);
            // settings from before Easy/Medium/Hard: only Sprout can be a level
            p.custom |= !p.ai.is_sprout();
        }
        apply_theme(&cc.egui_ctx, settings.theme);
        widgets::install_fonts(&cc.egui_ctx, TOUCH);
        if TOUCH {
            // finger-sized controls
            cc.egui_ctx.all_styles_mut(|s| {
                s.spacing.interact_size.y = 34.0;
                s.spacing.button_padding = vec2(12.0, 6.0);
                s.spacing.item_spacing = vec2(10.0, 8.0);
                s.spacing.slider_width = 150.0;
            });
        }
        let slot = |paths| EngineSlot { paths, program: 0, engine: None, ignore: 0, memory_sent: None, eval: None };
        let [p1, p2] = engine_paths;
        App {
            draft: settings.clone(),
            game: Game::new(settings.width, settings.height),
            settings,
            setup_open: true,
            setup_from_top: true,
            started: false,
            review: false,
            selected: None,
            turn_start: None,
            search: None,
            engines: [slot(p1), slot(p2)],
            anim: None,
            log: GameLog::default(),
            error: None,
            quit_now: false,
            show_rules: false,
            show_about: false,
            skin: None,
            insets: None,
        }
    }

    /// Keep clear of the system bars that `insets` reports (Android).
    pub fn with_insets(mut self, insets: impl Fn() -> [i32; 4] + 'static) -> App {
        self.insets = Some(Box::new(insets));
        self
    }

    /// Empty strips where the system bars cover the window.
    fn inset_panels(&self, ui: &mut egui::Ui) {
        let Some(insets) = &self.insets else { return };
        let ppp = ui.ctx().pixels_per_point();
        let [l, t, r, b] = insets().map(|v| v.max(0) as f32 / ppp);
        let frame = egui::Frame::new().fill(ui.visuals().panel_fill);
        let strip = |p: egui::Panel, size: f32, ui: &mut egui::Ui| {
            if size > 0.5 {
                p.exact_size(size).resizable(false).show_separator_line(false).frame(frame).show(ui, |_| {});
            }
        };
        strip(egui::Panel::top("inset top"), t, ui);
        strip(egui::Panel::bottom("inset bottom"), b, ui);
        strip(egui::Panel::left("inset left"), l, ui);
        strip(egui::Panel::right("inset right"), r, ui);
    }

    fn player(&self, side: Side) -> &PlayerCfg {
        &self.settings.players[side as usize - 1]
    }

    fn player_label(&self, side: Side) -> String {
        format!("{} ({})", SLIME_NAMES[side as usize - 1], self.player(side).describe())
    }

    /// Is the game running (not finished, not waiting for the user)?
    fn running(&self) -> bool {
        self.started
            && self.game.outcome().is_none()
            && !self.review
            && !self.setup_open
            && self.error.is_none()
            && self.anim.is_none()
    }

    fn human_to_move(&self) -> bool {
        self.started
            && self.game.outcome().is_none()
            && !self.player(self.game.to_move()).computer
            && self.anim.is_none()
            && !self.setup_open
            && self.error.is_none()
    }

    // ---------------------------------------------------------------- game

    fn new_game(&mut self) {
        self.cancel_search();
        self.game = Game::new(self.settings.width, self.settings.height);
        self.started = true;
        self.review = false;
        self.selected = None;
        self.anim = None;
        self.turn_start = None;
        for e in &mut self.engines {
            e.eval = None;
        }
        self.log = GameLog::start();
        self.log.line(&format!(
            "New game {}x{}: {} vs {}",
            self.game.w,
            self.game.h,
            self.player_label(1),
            self.player_label(2)
        ));
    }

    /// A move by the side to move (human click or engine answer).
    fn play(&mut self, mv: Move, depth: Option<u32>, eval: Option<i32>) {
        let side = self.game.to_move();
        let time_cs = match &self.search {
            Some(s) => (s.started.elapsed().as_millis() / 10) as u32,
            None => self.turn_start.map_or(0, |t| (t.elapsed().as_millis() / 10) as u32),
        };
        let before = self.game.board().clone();
        let converted = self.game.play(Record { side, mv, time_cs, depth, eval });
        self.log.line(&format!(
            "{} plays {}{}",
            SLIME_NAMES[side as usize - 1],
            before.move_name(&mv),
            if converted.is_empty() { String::new() } else { format!(", converting {}", converted.len()) }
        ));
        if self.settings.animation > 0 {
            self.anim = Some(Anim::new(side, mv, converted, before, self.settings.animation == 2));
        }
        self.search = None;
        self.selected = None;
        self.turn_start = None;
        self.review = false;
        if let Some(outcome) = self.game.outcome() {
            self.report(outcome);
        }
    }

    /// The 2007 printwhowon(): game log and wonlog.txt.
    fn report(&mut self, outcome: Outcome) {
        let b = self.game.board();
        let (x, o) = (b.count(1), b.count(2));
        // the 2007 code calls the side with more slimes the winner, else 2
        let won: Side = if x > o { 1 } else { 2 };
        let lost = other(won);
        let name = |s: Side| {
            // one word, as the 2007 log had it: Player1Computer
            let who = SLIME_NAMES[s as usize - 1].replace(' ', "");
            format!("{who}{}", if self.player(s).computer { "Computer" } else { "Human" })
        };
        let verb = match outcome {
            Outcome::Winner(_) => " beat ",
            Outcome::Tie => " Tied ",
            Outcome::Repetition => " Drew by Repetition! ",
        };
        let t = |s| self.game.time_cs(s);
        let depth = |s| self.game.last_depth(s).unwrap_or(0);
        // exactly the 2007 format, so old and new wonlogs can be compared;
        // that includes "%d.%d" for times, so 1.05 s is written "1.5"
        let line = format!(
            "Date {}{}{verb}{} Time {}.{} vs {}.{} Slimes {} vs {} Turns {} depth {} vs {} ",
            logs::now(),
            name(won),
            name(lost),
            t(won) / 100,
            t(won) % 100,
            t(lost) / 100,
            t(lost) % 100,
            b.count(won),
            b.count(lost),
            self.game.moves_played(),
            depth(won),
            depth(lost),
        );
        logs::wonlog(&line);
        self.log.line(&line);
    }

    fn undo(&mut self) {
        self.cancel_search();
        self.anim = None;
        if self.game.undo() {
            self.review = true;
            self.selected = None;
            self.turn_start = None;
        }
    }

    fn redo(&mut self) {
        self.cancel_search();
        self.anim = None;
        if self.game.redo().is_some() {
            self.review = true;
            self.selected = None;
        }
    }

    /// A new game with the same players, or with them swapped (the one who
    /// moved second moves first).
    fn play_again(&mut self, swap: bool) {
        if swap {
            self.settings.players.swap(0, 1);
        }
        self.new_game();
    }

    /// D: play on from here (undone moves are forgotten).
    fn resume_play(&mut self) {
        if self.review {
            self.game.drop_redo();
            self.review = false;
            self.turn_start = None;
        }
    }

    /// F: the computer moves now with what it has found.
    fn force(&mut self) {
        let held = self.search.as_mut().and_then(|s| Some((s.side as usize - 1, s.held.take()?)));
        if let Some((i, mv)) = held {
            return self.use_bestmove(i, &mv);
        }
        if let Some(s) = &self.search
            && let Some(e) = self.engines[s.side as usize - 1].engine.as_mut()
        {
            e.send("stop");
        }
    }

    // -------------------------------------------------------------- engine

    fn engine(&mut self, side: Side, ai: Ai, ctx: &egui::Context) -> Option<&mut Engine> {
        let slot = &mut self.engines[side as usize - 1];
        if slot.engine.is_some() && slot.program != ai.program() {
            slot.engine = None; // the other program plays now; Drop ends this one
        }
        let started = slot.engine.is_none();
        if started {
            let ctx = ctx.clone();
            let path = &slot.paths[ai.program()];
            match Engine::start(path, move || ctx.request_repaint()) {
                Ok(e) => {
                    slot.engine = Some(e);
                    slot.program = ai.program();
                    slot.ignore = 0;
                    slot.memory_sent = None;
                    self.log.line(&format!("engine for player {side} started: {}", path.display()));
                }
                Err(msg) => {
                    self.error = Some(format!(
                        "{msg}\n\nThe engine is looked for next to this program. You can name another one with --engine PATH \
                         (Mike 2007) or --claude-engine PATH (Claude Net, Sprout)."
                    ));
                    return None;
                }
            }
        }
        let memory = self.settings.memory_mb;
        let slot = &mut self.engines[side as usize - 1];
        let e = slot.engine.as_mut()?;
        if slot.memory_sent != Some(memory) {
            let option = if slot.program == 0 { "Memory" } else { "Hash" };
            e.send(&format!("setoption name {option} value {memory}"));
            slot.memory_sent = Some(memory);
        }
        if started {
            // UAI, like chess's UCI: options first, then "isready" before the
            // first position. Some engines (Autaxx) wait for it and ignore
            // everything else until then; the readyok answer is not needed.
            e.send("isready");
        }
        Some(e)
    }

    fn start_search(&mut self, ctx: &egui::Context) {
        let side = self.game.to_move();
        let cfg = self.player(side).clone();
        let fen = self.game.board().fen(side);
        // the position before the opponent's last move, and that move, so
        // the engine knows what was just played (Sprout looks there first)
        let position = match self.game.before_last() {
            Some((prev, last)) if last.side != side => {
                format!("position fen {} moves {}", prev.fen(last.side), prev.move_name(&last.mv))
            }
            _ => format!("position fen {fen}"),
        };
        let Some(e) = self.engine(side, cfg.ai, ctx) else { return };
        if cfg.ai == Ai::SproutCustom {
            for (name, v) in ["Notice", "Reply", "Depth", "Lines", "Noise"].iter().zip(cfg.sprout) {
                e.send(&format!("setoption name Sprout{name} value {v}"));
            }
        }
        if let Some(line) = cfg.ai.option() {
            e.send(line);
        }
        e.send(&position);
        // the 2007 GUI's limits: depth and time in centiseconds
        e.send(&match cfg.depth {
            0 => format!("go movetime {}", cfg.time_cs * 10),
            d => format!("go depth {d} movetime {}", cfg.time_cs * 10),
        });
        self.search =
            Some(Search { side, started: Instant::now(), limit_cs: cfg.time_cs, depth: None, score: None, held: None });
    }

    /// Stop a search whose answer we no longer want (undo, menu, new game).
    fn cancel_search(&mut self) {
        if let Some(s) = self.search.take() {
            let slot = &mut self.engines[s.side as usize - 1];
            // a held move: the engine has already answered
            if s.held.is_some() {
                return;
            }
            if let Some(e) = slot.engine.as_mut() {
                e.send("stop");
                slot.ignore += 1;
            }
        }
    }

    fn poll_engines(&mut self) {
        for i in 0..2 {
            let side = i as Side + 1;
            while let Some(ev) = self.engines[i].engine.as_mut().and_then(Engine::poll) {
                match ev {
                    Event::Exited => {
                        self.engines[i].engine = None;
                        if self.search.as_ref().is_some_and(|s| s.side == side) {
                            self.search = None;
                        }
                        self.error = Some(format!("The AI engine for player {side} stopped unexpectedly."));
                        break;
                    }
                    Event::Line(line) => self.engine_line(i, &line),
                }
            }
        }
    }

    fn engine_line(&mut self, i: usize, line: &str) {
        let side = i as Side + 1;
        let ours = self.search.as_ref().is_some_and(|s| s.side == side) && self.engines[i].ignore == 0;
        if let Some(text) = line.strip_prefix("info string ") {
            self.log.line(text);
        } else if let Some(name) = line.strip_prefix("id name ") {
            self.log.line(&format!("player {side}: {name}"));
        } else if line.starts_with("info ") {
            if ours {
                let info = engine::parse_info(line);
                let s = self.search.as_mut().unwrap();
                s.depth = info.depth.or(s.depth);
                s.score = info.score.or(s.score);
            }
        } else if let Some(text) = line.strip_prefix("bestmove ") {
            if self.engines[i].ignore > 0 {
                self.engines[i].ignore -= 1;
                return;
            }
            if !ours {
                return;
            }
            let mv = text.split_whitespace().next().unwrap_or("").to_string();
            let s = self.search.as_mut().unwrap();
            let p = &self.settings.players[i];
            let pause = p.pause && p.ai.is_sprout();
            if pause && s.started.elapsed() < SPROUT_PAUSE {
                s.held = Some(mv);
                return;
            }
            self.use_bestmove(i, &mv);
        }
    }

    /// Play the move the engine for player `i + 1` chose.
    fn use_bestmove(&mut self, i: usize, mv: &str) {
        let side = i as Side + 1;
        let Some(s) = self.search.as_ref() else { return };
        let (depth, score) = (s.depth, s.score);
        match self.game.board().parse_move(side, mv) {
            Ok(Some(m)) => {
                if score.is_some() {
                    self.engines[i].eval = score;
                }
                self.play(m, depth, score);
            }
            Ok(None) | Err(_) => {
                self.search = None;
                let why = self.game.board().parse_move(side, mv).err().unwrap_or_default();
                self.log.line(&format!("engine sent an unusable move: {mv} ({why})"));
                self.error = Some(format!(
                    "The AI engine for player {side} answered \"{mv}\", which is not a legal move here ({why}).\n\
                     The game is paused; undo or start a new game."
                ));
            }
        }
    }

    /// Advance the game: finish animations, start the computer's search.
    fn step(&mut self, ctx: &egui::Context) {
        self.poll_engines();
        // Sprout's held move, once its pause is over
        if let Some(s) = self.search.as_mut()
            && s.held.is_some()
        {
            let wait = SPROUT_PAUSE.saturating_sub(s.started.elapsed());
            if wait.is_zero() {
                let (i, mv) = (s.side as usize - 1, s.held.take().unwrap());
                self.use_bestmove(i, &mv);
            } else {
                ctx.request_repaint_after(wait);
            }
        }
        if self.anim.as_ref().is_some_and(Anim::finished) {
            self.anim = None;
        }
        if self.anim.is_some() {
            ctx.request_repaint();
        }
        if !self.running() {
            return;
        }
        let side = self.game.to_move();
        if self.player(side).computer {
            if self.search.is_none() {
                self.start_search(ctx);
            }
            // keep the countdown in the side panel moving
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.turn_start.is_none() {
            self.turn_start = Some(Instant::now());
        }
    }

    // ------------------------------------------------------------------ ui

    fn keys(&mut self, ctx: &egui::Context) {
        if self.setup_open || self.error.is_some() || self.quit_now {
            return;
        }
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        let key = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let cmd = |k| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if key(Key::Escape) || cmd(Key::N) {
            self.open_setup();
        }
        if key(Key::U) || cmd(Key::Z) {
            self.undo();
        }
        if key(Key::R) || cmd(Key::Y) {
            self.redo();
        }
        if key(Key::D) {
            self.resume_play();
        }
        if key(Key::F) {
            self.force();
        }
        if cmd(Key::Q) {
            self.quit_now = true;
        }
        if key(Key::F1) {
            self.show_rules = true;
        }
    }

    /// Android's back button: close what is open, else open the menu.
    fn back(&mut self) {
        if self.show_rules {
            self.show_rules = false;
        } else if self.show_about {
            self.show_about = false;
        } else if self.error.is_some() {
            self.error = None;
            self.review = self.started;
        } else if self.setup_open {
            if self.can_resume() {
                self.setup_open = false;
            }
        } else {
            self.open_setup();
        }
    }

    fn can_resume(&self) -> bool {
        self.started && self.draft.width == self.game.w && self.draft.height == self.game.h
    }

    fn open_setup(&mut self) {
        // the computer stops thinking while the menu is open (2007 behaviour);
        // it starts again with its full time afterwards
        self.cancel_search();
        self.draft = self.settings.clone();
        self.setup_open = true;
        self.setup_from_top = true;
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Game", |ui| {
                if ui.add(egui::Button::new("New Game…").shortcut_text(if TOUCH { "" } else { "Esc" })).clicked() {
                    self.open_setup();
                }
                // on Android the app is left with the home button
                if !TOUCH {
                    ui.separator();
                    let shortcut = ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::Q));
                    if ui.add(egui::Button::new("Quit").shortcut_text(shortcut)).clicked() {
                        self.quit_now = true;
                    }
                }
            });
            ui.menu_button("Moves", |ui| {
                let busy = self.started;
                if ui
                    .add_enabled(busy && self.game.can_undo(), egui::Button::new("Undo").shortcut_text(key_hint("U")))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(busy && self.game.can_redo(), egui::Button::new("Redo").shortcut_text(key_hint("R")))
                    .clicked()
                {
                    self.redo();
                }
                if ui
                    .add_enabled(self.review, egui::Button::new("Continue from here").shortcut_text(key_hint("D")))
                    .clicked()
                {
                    self.resume_play();
                }
                ui.separator();
                if ui
                    .add_enabled(self.search.is_some(), egui::Button::new("Move now").shortcut_text(key_hint("F")))
                    .clicked()
                {
                    self.force();
                }
            });
            ui.menu_button("View", |ui| {
                ui.label("Animation");
                ui.radio_value(&mut self.settings.animation, 0, "Off");
                ui.radio_value(&mut self.settings.animation, 1, "Conversions only");
                ui.radio_value(&mut self.settings.animation, 2, "Full");
                ui.separator();
                ui.label("Slimes");
                for (id, label) in sprites::skins() {
                    if ui.radio(self.settings.skin == id, label).clicked() {
                        self.settings.skin = id.to_string();
                    }
                }
                ui.separator();
                ui.checkbox(&mut self.settings.show_moves, "Show possible moves");
                ui.separator();
                ui.label("Theme");
                let before = self.settings.theme;
                ui.radio_value(&mut self.settings.theme, Theme::System, "Same as system");
                ui.radio_value(&mut self.settings.theme, Theme::Dark, "Dark");
                ui.radio_value(&mut self.settings.theme, Theme::Light, "Light");
                if before != self.settings.theme {
                    apply_theme(ui.ctx(), self.settings.theme);
                }
                ui.separator();
                egui::gui_zoom::zoom_menu_buttons(ui);
            });
            ui.menu_button("Help", |ui| {
                if ui.add(egui::Button::new("How to Play").shortcut_text("F1")).clicked() {
                    self.show_rules = true;
                }
                if ui.button("About SlimeWar").clicked() {
                    self.show_about = true;
                }
            });
        });
    }

    /// Android: the keys as buttons along the bottom.
    fn touch_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let can_undo = self.started && self.game.can_undo();
        let can_redo = self.started && self.game.can_redo();
        let over = self.started && self.game.outcome().is_some() && !self.review;
        let (last, last_ok) = match () {
            _ if over => ("Play again", true),
            _ if self.review => ("Continue", true),
            _ => ("Move now", self.search.is_some()),
        };
        let buttons = [("Menu", true), ("Undo", can_undo), ("Redo", can_redo), (last, last_ok)];
        let gap = 8.0;
        let w = (ui.available_width() - gap * 3.0) / 4.0;
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, (text, enabled)) in buttons.into_iter().enumerate() {
                let primary = i == 3 && (self.review || over);
                if widgets::wide_button(ui, text, vec2(w, 46.0), enabled, primary).clicked() {
                    clicked = Some(i);
                }
            }
        });
        match clicked {
            Some(0) => self.open_setup(),
            Some(1) => self.undo(),
            Some(2) => self.redo(),
            Some(3) if over => self.play_again(false),
            Some(3) if self.review => self.resume_play(),
            Some(3) => self.force(),
            _ => {}
        }
        ui.add_space(6.0);
    }

    /// One line on the game's state, for the narrow layout.
    fn state_line(&self) -> RichText {
        let name = |s: Side| SLIME_NAMES[s as usize - 1];
        if !self.started {
            return RichText::new("Tap Menu to start a game.");
        }
        if let Some(outcome) = self.game.outcome() {
            let b = self.game.board();
            let (x, o) = (b.count(1), b.count(2));
            let (hi, lo) = if o > x { (o, x) } else { (x, o) };
            let text = match outcome {
                Outcome::Winner(s) => format!("Game over: {} won {hi} to {lo}", name(s)),
                Outcome::Tie => format!("Game over: tie, {hi} to {lo}"),
                Outcome::Repetition => "Game over: draw by repetition".into(),
            };
            return RichText::new(text).strong();
        }
        if self.review {
            return RichText::new(format!(
                "Reviewing moves: {} to move. Tap Continue to play on.",
                name(self.game.to_move())
            ));
        }
        let mut text = format!("Move {}: {}'s turn", self.game.move_number(), name(self.game.to_move()));
        if let Some(last) = self.game.last()
            && last.side == self.game.to_move()
        {
            text += &format!(" ({} passes)", name(other(last.side)));
        }
        RichText::new(text).strong()
    }

    /// The narrow (phone) layout's top: both players side by side.
    fn compact_header(&self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.columns(2, |cols| {
            for (i, ui) in cols.iter_mut().enumerate() {
                self.mini_card(ui, i as Side + 1);
            }
        });
        ui.vertical_centered(|ui| ui.label(self.state_line()));
        ui.add_space(2.0);
    }

    fn mini_card(&self, ui: &mut egui::Ui, side: Side) {
        let active = self.started && self.game.outcome().is_none() && self.game.to_move() == side;
        let visuals = ui.visuals();
        let frame = egui::Frame::group(ui.style())
            .fill(if active { visuals.selection.bg_fill.gamma_multiply(0.35) } else { visuals.faint_bg_color })
            .stroke(if active { visuals.selection.stroke } else { visuals.widgets.noninteractive.bg_stroke });
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let count = match &self.anim {
                Some(a) => a.frame(Gait::Walk).0.count(side),
                None => self.game.board().count(side),
            };
            ui.horizontal(|ui| {
                if let Some(sprite) = self.skin.as_ref().and_then(|s| s.icon[side as usize - 1].as_ref()) {
                    ui.add(sprite.icon(30.0));
                }
                ui.vertical(|ui| {
                    ui.label(widgets::title(ui, SLIME_NAMES[side as usize - 1], 16.0));
                    ui.label(self.player(side).describe());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(widgets::title(ui, count.to_string(), 24.0));
                });
            });
            let think = self.search.as_ref().filter(|s| s.side == side);
            let text = match think {
                Some(s) => match s.depth {
                    Some(d) => format!("Thinking, depth {d}"),
                    None => "Thinking…".into(),
                },
                None => match self.game.last_eval(side).or(self.engines[side as usize - 1].eval) {
                    Some(e) if self.player(side).computer => {
                        format!("{}  eval {e:+}", format_cs(self.game.time_cs(side)))
                    }
                    _ => format_cs(self.game.time_cs(side)),
                },
            };
            ui.small(text);
            let used =
                think.map_or(0.0, |s| (s.started.elapsed().as_secs_f32() / (s.limit_cs as f32 / 100.0)).min(1.0));
            ui.add(egui::ProgressBar::new(used).desired_height(4.0).desired_width(ui.available_width()));
        });
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let hint = |ui: &mut egui::Ui, key: &str, what: &str| {
                ui.label(RichText::new(key).strong());
                ui.label(what);
                ui.add_space(12.0);
            };
            hint(ui, "Esc", "Menu");
            if self.review {
                hint(ui, "U", "Undo");
                hint(ui, "R", "Redo");
                hint(ui, "D", "Continue playing");
            } else if self.search.is_some() {
                hint(ui, "F", "Move now");
                hint(ui, "U", "Undo");
            } else if self.started {
                hint(ui, "U", "Undo");
                if self.human_to_move() {
                    ui.label("Click a slime, then a square up to two steps away.");
                }
            } else {
                ui.label("Start a game from the menu.");
            }
        });
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        for side in [1, 2] {
            self.player_card(ui, side);
            ui.add_space(8.0);
        }
        ui.separator();
        ui.label(format!("Move {}", self.game.move_number()));
        ui.add_space(4.0);
        if !self.started {
            ui.label("No game in progress.");
        } else if let Some(outcome) = self.game.outcome() {
            let b = self.game.board();
            let (x, o) = (b.count(1), b.count(2));
            ui.label(RichText::new("Game Over").heading().strong());
            let text = match outcome {
                Outcome::Winner(s) => format!("{} won", self.player_label(s)),
                Outcome::Tie => "Tie!".into(),
                Outcome::Repetition => "Draw by repetition!".into(),
            };
            ui.label(RichText::new(text).strong());
            let (a, b) = if o > x { (o, x) } else { (x, o) };
            ui.label(format!("{a} vs {b}"));
            ui.label(format!("in {} moves", self.game.moves_by(1).max(self.game.moves_by(2))));
            ui.add_space(8.0);
            let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            let (mut again, mut swap) = (false, false);
            ui.horizontal(|ui| {
                again = widgets::wide_button(ui, "Play again", vec2(w, 34.0), true, true).clicked();
                swap = widgets::wide_button(ui, "Swap sides", vec2(w, 34.0), true, false).clicked();
            });
            if again || swap {
                self.play_again(swap);
            }
        } else if self.review {
            ui.label(RichText::new("Reviewing moves").strong());
            ui.label(format!(
                "{} to move. {} to continue from here.",
                SLIME_NAMES[self.game.to_move() as usize - 1],
                if TOUCH { "Tap Continue" } else { "Press D" }
            ));
        } else {
            ui.label(RichText::new(format!("{}'s turn", SLIME_NAMES[self.game.to_move() as usize - 1])).strong());
            if let Some(last) = self.game.last()
                && last.side == self.game.to_move()
            {
                ui.label(format!("{} has no move and passes.", SLIME_NAMES[other(last.side) as usize - 1]));
            }
        }
    }

    fn player_card(&self, ui: &mut egui::Ui, side: Side) {
        let active = self.started && self.game.outcome().is_none() && self.game.to_move() == side;
        let visuals = ui.visuals();
        let frame = egui::Frame::group(ui.style())
            .fill(if active { visuals.selection.bg_fill.gamma_multiply(0.35) } else { visuals.faint_bg_color })
            .stroke(if active { visuals.selection.stroke } else { visuals.widgets.noninteractive.bg_stroke });
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(sprite) = self.skin.as_ref().and_then(|s| s.icon[side as usize - 1].as_ref()) {
                    ui.add(sprite.icon(32.0));
                }
                ui.vertical(|ui| {
                    ui.label(widgets::title(ui, SLIME_NAMES[side as usize - 1], 16.0));
                    ui.label(self.player(side).describe());
                });
            });
            egui::Grid::new(("stats", side)).num_columns(2).spacing([12.0, 2.0]).show(ui, |ui| {
                ui.label("Slimes");
                // during an animation, count what is on screen (2007 updated
                // the panel after the animation)
                let count = match &self.anim {
                    Some(a) => a.frame(Gait::Walk).0.count(side),
                    None => self.game.board().count(side),
                };
                ui.label(count.to_string());
                ui.end_row();
                ui.label("Time");
                ui.label(format_cs(self.game.time_cs(side)));
                ui.end_row();
                if self.player(side).computer && !self.player(side).ai.is_sprout() {
                    ui.label("Depth");
                    ui.label(self.game.last_depth(side).map_or("–".into(), |d| d.to_string()));
                    ui.end_row();
                    ui.label("Eval");
                    let eval = self.game.last_eval(side).or(self.engines[side as usize - 1].eval);
                    ui.label(eval.map_or("–".into(), |e| format!("{e:+}")));
                    ui.end_row();
                }
            });
            if let Some(s) = self.search.as_ref().filter(|s| s.side == side) {
                if self.player(side).ai.is_sprout() {
                    // no time limit or depth to show
                    ui.label("Thinking…");
                    return;
                }
                let used = s.started.elapsed().as_secs_f32();
                let limit = s.limit_cs as f32 / 100.0;
                ui.add(
                    egui::ProgressBar::new((used / limit).min(1.0))
                        .desired_height(6.0)
                        .desired_width(ui.available_width()),
                );
                ui.label(format!(
                    "Thinking: {:.2} s left, depth {}",
                    (limit - used).max(0.0),
                    s.depth.map_or("–".into(), |d| d.to_string())
                ));
            }
        });
    }

    fn board_view(&mut self, ui: &mut egui::Ui) {
        if self.skin.as_ref().is_none_or(|s| s.name != self.settings.skin) {
            self.skin = Some(Skin::load(ui.ctx(), &self.settings.skin));
        }
        let (w, h) = (self.game.w as f32, self.game.h as f32);
        let avail = ui.available_size();
        let cell = (avail.x / w).min(avail.y / h).floor().max(4.0);
        let (resp, painter) = ui.allocate_painter(avail, Sense::click());
        let origin = resp.rect.center() - vec2(cell * w, cell * h) / 2.0;
        let origin = pos2(origin.x.round(), origin.y.round());
        let cell_rect =
            |s: Sq| Rect::from_min_size(origin + vec2(s.0 as f32 * cell, s.1 as f32 * cell), Vec2::splat(cell));
        let skin = self.skin.as_ref().unwrap();

        let (board, walkers) = match &self.anim {
            Some(a) => a.frame(skin.gait),
            None => (self.game.board().clone(), Vec::new()),
        };

        // Retro: the night sky behind the board, its pixels as big as the
        // board's
        if let Some(sky) = &skin.backdrop {
            let px = (cell / 48.0).max(1.0) * 128.0;
            let r = resp.rect;
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(r.width() / px, r.height() / px));
            painter.image(sky.tex.id(), r, uv, Color32::WHITE);
        }

        // tiles
        for s in board.squares() {
            let r = cell_rect(s);
            match &skin.tile[(s.0 + s.1) % 2] {
                Some(t) => {
                    painter.image(t.tex.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    painter.rect_filled(r, 0.0, Color32::from_rgb(10, 120, 0));
                }
            }
        }

        // last move
        if self.anim.is_none()
            && let Some(last) = self.game.last()
        {
            let mark = match skin.gait {
                // a pencil line on the paper
                Gait::Soak => Color32::from_rgba_unmultiplied(70, 58, 48, 190),
                _ => Color32::from_rgba_unmultiplied(255, 220, 80, 200),
            };
            let width = if skin.gait == Gait::Soak { 0.016 } else { 0.04 };
            let stroke = Stroke::new((cell * width).max(1.5), mark);
            painter.rect_stroke(cell_rect(last.mv.to).shrink(cell * 0.04), cell * 0.08, stroke, StrokeKind::Inside);
            if !last.mv.is_clone() {
                let faint = Stroke::new(stroke.width, stroke.color.gamma_multiply(0.45));
                painter.rect_stroke(
                    cell_rect(last.mv.from).shrink(cell * 0.04),
                    cell * 0.08,
                    faint,
                    StrokeKind::Inside,
                );
            }
        }

        // where the selected slime can go
        let side = self.game.to_move();
        if let Some(sel) = self.selected.filter(|_| self.settings.show_moves && self.anim.is_none()) {
            for s in board.squares() {
                if board.is_legal(side, sel, s) {
                    let c = cell_rect(s).center();
                    let (radius, alpha) = if distance(sel, s) == 1 { (0.16, 150) } else { (0.11, 110) };
                    if skin.gait == Gait::Soak {
                        // small pencil dots
                        let pencil = Color32::from_rgba_unmultiplied(60, 50, 42, alpha);
                        painter.circle_filled(c, cell * radius * 0.5, pencil);
                        continue;
                    }
                    painter.circle_filled(c, cell * radius, Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
                    painter.circle_stroke(
                        c,
                        cell * radius,
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, alpha / 2)),
                    );
                }
            }
        }

        // slimes
        let full = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        // jelly: the picture is as big as the square; `stretch` makes it
        // taller and thinner around the point where it stands
        let jelly = |sp: &Sprite, x: f32, y: f32, stretch: f32, lift: f32, tint: Color32| {
            let foot = origin + vec2((x + 0.5) * cell, (y + sprites::FOOT - lift) * cell);
            let size = vec2(cell * (1.0 - 0.6 * stretch), cell * (1.0 + stretch));
            let r = Rect::from_min_size(foot - vec2(0.5 * size.x, sprites::FOOT * size.y), size);
            painter.image(sp.tex.id(), r, full, tint);
        };
        let draw = |sprite: Option<&Sprite>, x: f32, y: f32, stretch: f32, lift: f32| {
            if let Some(sp) = sprite {
                if skin.gait == Gait::Hop {
                    jelly(sp, x, y, stretch, lift, Color32::WHITE);
                    return;
                }
                // 80% of the square's height, as in 2007
                let sh = cell * 0.8;
                let sw = (sh * sp.size.x / sp.size.y).min(cell);
                let c = origin + vec2((x + 0.5) * cell, (y + 0.5) * cell);
                let r = Rect::from_center_size(c, vec2(sw, sh));
                painter.image(sp.tex.id(), r, full, Color32::WHITE);
            }
        };
        // ink and Retro: the picture centred on square (x, y), `scale` times
        // the square's size, `alpha` opaque
        let place = |sp: &Sprite, x: f32, y: f32, scale: f32, alpha: f32| {
            let c = origin + vec2((x + 0.5) * cell, (y + 0.5) * cell);
            let r = Rect::from_center_size(c, Vec2::splat(cell * scale));
            painter.image(sp.tex.id(), r, full, Color32::WHITE.gamma_multiply(alpha));
        };
        // how much is left of ink that another colour is soaking into
        let faded = |s: Sq| {
            let over = walkers.iter().find(|w| skin.gait == Gait::Soak && w.to == s && w.hop > 0.0);
            over.map_or(1.0, |w| 1.0 - anim::ease((w.hop - 0.25) / 0.70))
        };
        // all shadows first, so that none falls on a neighbour
        for s in board.squares() {
            if let Some(sh) = (board.get(s) as usize).checked_sub(1).and_then(|i| skin.shadow[i][form(s)].as_ref()) {
                jelly(sh, s.0 as f32, s.1 as f32, 0.0, 0.0, Color32::WHITE);
            }
        }
        let lively = skin.gait == Gait::Hop && self.settings.animation > 0;
        let now = ui.input(|i| i.time);
        let mut next_blink = f64::INFINITY;
        let moving = self.settings.animation > 0;
        let a_side = self.anim.as_ref().map_or(0, |a| a.side);
        for s in board.squares() {
            let v = board.get(s);
            if v == 0 {
                continue;
            }
            let selected = self.selected == Some(s) && self.anim.is_none();
            let idx = v as usize - 1 + if selected { 2 } else { 0 };
            let mut sprite = skin.slime[idx][form(s)].as_ref();
            if skin.gait == Gait::Cels {
                // melting into the other colour: drawn with the walkers
                if walkers.iter().any(|w| w.to == s && w.from != s && v != a_side) {
                    continue;
                }
                if moving && selected {
                    // the chosen piece wobbles, four cels a cycle
                    let step = (now * 8.0) as usize % 4;
                    sprite = [skin.pose("sel1", v as usize - 1), skin.slime[v as usize - 1][0].as_ref()][step % 2]
                        .or(sprite);
                    if step == 2 {
                        sprite = skin.pose("sel2", v as usize - 1).or(sprite);
                    }
                    next_blink = next_blink.min(1.0 / 16.0);
                }
                if let Some(sp) = sprite {
                    place(sp, s.0 as f32, s.1 as f32, 1.0, 1.0);
                }
                continue;
            }
            if skin.gait == Gait::Soak {
                if let Some(sp) = sprite {
                    place(sp, s.0 as f32, s.1 as f32, 1.0, faded(s));
                }
                continue;
            }
            let mut stretch = 0.0;
            if lively && selected {
                // the chosen slime bobs, ready to jump
                stretch = 0.045 * (now * 6.0).sin() as f32;
                next_blink = next_blink.min(1.0 / 30.0);
            } else if lively {
                let (closed, change) = blink(s, now);
                next_blink = next_blink.min(change);
                if closed {
                    sprite = skin.blink[v as usize - 1].as_ref();
                }
            }
            draw(sprite, s.0 as f32, s.1 as f32, stretch, 0.0);
        }
        if next_blink.is_finite() {
            // sleep until the next eye opens or closes
            ui.ctx().request_repaint_after(Duration::from_secs_f64(next_blink.max(0.01)));
        }
        if let Some(a) = &self.anim {
            let p = a.side as usize - 1;
            for wk in &walkers {
                if skin.gait == Gait::Cels {
                    let t = if wk.heading == (0.0, 0.0) { 1.0 } else { wk.hop };
                    let at = |sp: Option<&Sprite>, x: f32, y: f32, lift: f32| {
                        if let Some(sp) = sp {
                            place(sp, x, y - lift, 1.0, 1.0);
                        }
                    };
                    let rest = |q: usize| skin.slime[q][0].as_ref();
                    if board.get(wk.to) == other(a.side) {
                        // melts down in its colour and rises in ours
                        let them = other(a.side) as usize - 1;
                        let (who, pose) = match (t * 8.0) as usize {
                            0 => (them, "rest"),
                            1 => (them, "melt1"),
                            2 => (them, "melt2"),
                            3 => (them, "melt3"),
                            4 => (p, "melt3"),
                            5 => (p, "melt2"),
                            6 => (p, "stretch"),
                            _ => (p, "recover"),
                        };
                        let sp = if pose == "rest" { rest(who) } else { skin.pose(pose, who) };
                        at(sp, wk.to.0 as f32, wk.to.1 as f32, 0.0);
                        continue;
                    }
                    if wk.from == wk.to || t >= 1.0 {
                        at(rest(p), wk.to.0 as f32, wk.to.1 as f32, 0.0);
                        continue;
                    }
                    // the jump: crouch, fly in an arc, splash, settle
                    let air = ((t - 0.15) / 0.70).clamp(0.0, 1.0);
                    let (fx, fy) = (wk.from.0 as f32, wk.from.1 as f32);
                    let (x, y) = (fx + (wk.to.0 as f32 - fx) * air, fy + (wk.to.1 as f32 - fy) * air);
                    let far = distance(wk.from, wk.to) as f32;
                    let lift = 4.0 * air * (1.0 - air) * 0.30 * far;
                    let pose = match t {
                        t if t < 0.15 => "squash",
                        t if t < 0.85 => "stretch",
                        t if t < 0.93 => "splat",
                        _ => "recover",
                    };
                    if let Some(sh) = &skin.shadow[p][0] {
                        place(sh, x, y, 1.0 - 0.3 * lift, 1.0);
                    }
                    at(skin.pose(pose, p), x, y, lift);
                    continue;
                }
                if skin.gait == Gait::Soak {
                    let arrived = wk.heading == (0.0, 0.0);
                    let t = if arrived { 1.0 } else { wk.hop };
                    // it spreads from the middle and darkens as it does
                    if let Some(sp) = &skin.slime[p][form(wk.to)] {
                        let scale = 0.30 + 0.70 * anim::ease(t.sqrt());
                        place(sp, wk.to.0 as f32, wk.to.1 as f32, scale, anim::ease(t * 1.5));
                    }
                    // after a jump, the old place dries up (a walker that is
                    // not alone is converting, from a square that stays)
                    let jumped = walkers.len() == 1 && !arrived && board.get(wk.from) == 0;
                    if let Some(sp) = skin.slime[p][form(wk.from)].as_ref().filter(|_| jumped) {
                        let left = 1.0 - anim::ease(t * 1.2);
                        place(sp, wk.from.0 as f32, wk.from.1 as f32, 1.0, left);
                    }
                    continue;
                }
                let (stretch, lift) = anim::jelly(wk.hop);
                if let Some(sh) = &skin.shadow[p][0] {
                    // smaller and fainter the higher it hops
                    jelly(sh, wk.x, wk.y, 0.0, 0.0, Color32::WHITE.gamma_multiply(1.0 - 1.3 * lift));
                }
                draw(skin.walk(p, wk.dir), wk.x, wk.y, stretch, lift);
            }
        }

        // hover hint for the human player
        let human = self.human_to_move();
        if let Some(p) = resp.hover_pos().filter(|_| human)
            && let Some(s) = square_at(p, origin, cell, &board)
        {
            let mine = board.get(s) == side;
            let target = self.selected.is_some_and(|sel| board.is_legal(side, sel, s));
            if mine || target {
                let hover = match skin.gait {
                    Gait::Soak => Color32::from_rgba_unmultiplied(60, 50, 42, 120),
                    _ => Color32::from_white_alpha(140),
                };
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                painter.rect_stroke(cell_rect(s).shrink(1.0), cell * 0.08, Stroke::new(1.5, hover), StrokeKind::Inside);
            }
        }

        if resp.clicked()
            && human
            && let Some(s) = resp.interact_pointer_pos().and_then(|p| square_at(p, origin, cell, &board))
        {
            self.click(s);
        }

        if !self.started && !self.setup_open {
            painter.text(
                resp.rect.center(),
                Align2::CENTER_CENTER,
                if TOUCH { "Tap Menu to start a game" } else { "Press Esc to start a game" },
                FontId::proportional(20.0),
                Color32::WHITE,
            );
        }
    }

    fn click(&mut self, s: Sq) {
        let side = self.game.to_move();
        let board = self.game.board();
        if board.get(s) == side {
            self.selected = if self.selected == Some(s) { None } else { Some(s) };
        } else if let Some(sel) = self.selected.filter(|&sel| board.is_legal(side, sel, s)) {
            // moving after an undo plays on from there, like D then a move
            self.cancel_search();
            self.play(Move { from: sel, to: s }, None, None);
        } else {
            self.selected = None;
        }
    }

    fn setup_dialog(&mut self, ctx: &egui::Context) {
        let can_resume = self.can_resume();
        let screen = ctx.content_rect();
        let width = (screen.width() - 48.0).min(600.0);
        // as tall as the screen allows; the rest scrolls
        let tall = screen.height() - 180.0;
        let mut scroll = egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall);
        if std::mem::take(&mut self.setup_from_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let modal = egui::Modal::new(egui::Id::unique("setup")).show(ctx, |ui| {
            ui.set_width(width);
            scroll.show(ui, |ui| self.setup_contents(ui, width));
            ui.add_space(10.0);
            // the buttons stay in view below the part that scrolls
            self.setup_buttons(ui)
        });
        match modal.inner {
            Some(new) => {
                // keep the View-menu settings, take the rest from the dialog
                let view = self.settings.clone();
                self.settings = Settings {
                    animation: view.animation,
                    skin: view.skin,
                    theme: view.theme,
                    show_moves: view.show_moves,
                    ..self.draft.clone()
                };
                self.setup_open = false;
                if new {
                    self.new_game();
                } else {
                    self.selected = None;
                    self.turn_start = None;
                }
            }
            None if modal.should_close() && can_resume => {
                // Esc again: resume without changes
                self.setup_open = false;
            }
            None => {}
        }
    }

    /// The New Game dialog's settings.
    fn setup_contents(&mut self, ui: &mut egui::Ui, width: f32) {
        let wide = width >= 460.0;
        ui.label(widgets::title(ui, "SlimeWar", 24.0));
        ui.add_space(8.0);
        let sprites: [Option<Sprite>; 2] = std::array::from_fn(|i| self.skin.as_ref().and_then(|s| s.icon[i].clone()));
        // the AIs that play the chosen board size (Atlas only above 64 squares)
        let squares = self.draft.width * self.draft.height;
        for p in &mut self.draft.players {
            p.ai = p.ai.for_size(squares);
        }
        if wide {
            ui.columns(2, |cols| {
                for (i, ui) in cols.iter_mut().enumerate() {
                    player_setup(ui, i, &mut self.draft.players[i], sprites[i].as_ref(), squares);
                }
            });
        } else {
            // a phone: one player above the other
            for (i, sprite) in sprites.iter().enumerate() {
                player_setup(ui, i, &mut self.draft.players[i], sprite.as_ref(), squares);
                ui.add_space(8.0);
            }
        }
        ui.add_space(8.0);

        widgets::card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section(ui, "BOARD");
            let size_row = |ui: &mut egui::Ui, label: &str, v: &mut usize| {
                widgets::row(ui, label, |ui| {
                    let mut k = *v - MIN_SIZE;
                    let text = v.to_string();
                    if widgets::slider_with_value(ui, &mut k, MAX_SIZE - MIN_SIZE, &text) {
                        *v = k + MIN_SIZE;
                    }
                });
            };
            size_row(ui, "Width", &mut self.draft.width);
            size_row(ui, "Height", &mut self.draft.height);
            // only for Custom players: Easy/Medium/Hard play every size
            if self.draft.players.iter().any(|p| p.opponent() == Opponent::Custom) {
                ui.small(
                    "The AIs are made for 7×7. Above 64 squares Mike 2007 and Claude Net cannot play: Atlas takes \
                     their place.",
                );
            }
        });
        ui.add_space(8.0);

        // these apply at once, like the View menu
        widgets::card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section(ui, "DISPLAY");
            ui.label("Animation");
            widgets::segmented(
                ui,
                "animation",
                &mut self.settings.animation,
                &[(0, "Off"), (1, "Conversions"), (2, "Full")],
            );
            let skins = sprites::skins();
            if skins.len() > 1 {
                ui.add_space(4.0);
                ui.label("Slimes");
                let mut skin = skins.iter().position(|(id, _)| *id == self.settings.skin).unwrap_or(0);
                let options: Vec<(usize, &str)> = skins.iter().enumerate().map(|(i, (_, l))| (i, *l)).collect();
                if widgets::segmented(ui, "skin", &mut skin, &options) {
                    self.settings.skin = skins[skin].0.to_string();
                }
            }
            ui.add_space(4.0);
            ui.checkbox(&mut self.settings.show_moves, "Show where a slime can move");
        });
    }

    /// New Game, Resume (and Quit): Some(true) for New Game, Some(false) for
    /// Resume.
    fn setup_buttons(&mut self, ui: &mut egui::Ui) -> Option<bool> {
        let can_resume = self.can_resume();
        let mut action = None;
        let gap = ui.spacing().item_spacing.x;
        let quit = !TOUCH; // on Android the app is left with the home button
        let n = if quit { 3.0 } else { 2.0 };
        let w = (ui.available_width() - gap * (n - 1.0)) / n;
        ui.horizontal(|ui| {
            if widgets::wide_button(ui, "New Game", vec2(w, 42.0), true, true).clicked() {
                action = Some(true);
            }
            let resume = widgets::wide_button(ui, "Resume", vec2(w, 42.0), can_resume, false);
            let resume = if self.started && !can_resume {
                resume.on_hover_text("The board size changed: start a new game.")
            } else {
                resume
            };
            if resume.clicked() {
                action = Some(false);
            }
            if quit && widgets::wide_button(ui, "Quit", vec2(w, 42.0), true, false).clicked() {
                self.quit_now = true;
            }
        });
        action
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(msg) = self.error.clone() {
            egui::Modal::new(egui::Id::unique("error")).show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.heading("Problem with the AI");
                ui.label(msg);
                ui.add_space(8.0);
                if ui.button("OK").clicked() {
                    self.error = None;
                    self.review = self.started;
                }
            });
        }
        if self.quit_now {
            // no "Are you sure?" (the 2007 angry())
            self.quit_now = false;
            self.log.line("user - TO_CLOSE");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let screen = ctx.content_rect();
        egui::Window::new("How to Play")
            .open(&mut self.show_rules)
            .default_width((screen.width() - 24.0).min(520.0))
            .max_height(screen.height() - 48.0)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(RULES);
                    ui.add_space(8.0);
                    ui.label(RichText::new("Controls").strong());
                    egui::Grid::new("keys").num_columns(2).striped(true).show(ui, |ui| {
                        for (k, what) in if TOUCH { TOUCH_CONTROLS } else { CONTROLS } {
                            ui.label(RichText::new(*k).monospace());
                            ui.label(*what);
                            ui.end_row();
                        }
                    });
                });
            });
        egui::Window::new("About SlimeWar")
            .open(&mut self.show_about)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(RichText::new("SlimeWar").heading());
                ui.label("An Ataxx game with a strong AI.");
                ui.label("Written in C in 2006–2007 by Michael Levin as an undergraduate thesis at the Università della Calabria.");
                ui.label(format!("Game window rewritten in Rust (egui) in 2026, version {}.", env!("CARGO_PKG_VERSION")));
                ui.label("Mike 2007 is Levin's AI, ported to Rust in 2026. Claude Net and Sprout were written by Claude in 2026, independently of it.");
                ui.add_space(6.0);
                for (i, slot) in self.engines.iter().enumerate() {
                    let name = slot.engine.as_ref().map_or("not started yet".to_string(), |e| e.name.clone());
                    let path = slot.paths[slot.program].display();
                    ui.label(format!("AI for player {}: {path} ({name})", i + 1));
                }
                if let Some(d) = logs::state_dir() {
                    ui.label(format!("Logs: {}", d.display()));
                }
                ui.add_space(6.0);
                ui.small("GNU General Public License v2 or later.");
            });
    }
}

/// Times per move the dialog offers, in centiseconds.
/// The slider's stops; any time from 0.01 s to an hour can be typed.
const TIMES_CS: [u32; 22] =
    [1, 2, 5, 10, 20, 30, 50, 75, 100, 150, 200, 300, 500, 750, 1000, 1500, 2000, 3000, 6000, 12000, 30000, 60000];
const MAX_TIME_CS: u32 = 360_000;
/// Depth slider: 1 to 25, then "no limit".
const MAX_DEPTH: u32 = 25;

fn format_time(cs: u32) -> String {
    if cs >= 6000 && cs % 6000 == 0 { format!("{} min", cs / 6000) } else { format!("{} s", cs as f64 / 100.0) }
}

/// One player's part of the New Game dialog.
fn player_setup(ui: &mut egui::Ui, i: usize, p: &mut PlayerCfg, sprite: Option<&Sprite>, squares: usize) {
    widgets::card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if let Some(sp) = sprite {
                ui.add(sp.icon(30.0));
            }
            ui.label(widgets::title(ui, SLIME_NAMES[i], 18.0));
        });
        ui.add_space(4.0);
        let mut who = p.opponent();
        let choices = [
            (Opponent::Human, "Human"),
            (Opponent::Easy, "Easy"),
            (Opponent::Medium, "Medium"),
            (Opponent::Hard, "Hard"),
            (Opponent::Custom, "Custom"),
        ];
        if widgets::segmented(ui, ("who", i), &mut who, &choices) {
            p.set_opponent(who, squares);
        }
        let hint = match who {
            Opponent::Human => return,
            Opponent::Easy => "Sprout easy: a beginner who overlooks moves.",
            Opponent::Medium => "Sprout medium: reads a few moves ahead, but only the obvious ones.",
            Opponent::Hard => "Sprout hard: reads further and misses less. Beat it, then try Custom.",
            Opponent::Custom => "",
        };
        ui.add_space(4.0);
        if who != Opponent::Custom {
            ui.label(RichText::new(hint).color(ui.visuals().weak_text_color()));
            ui.checkbox(&mut p.pause, "Pause a moment before moving");
            return;
        }
        widgets::row(ui, "AI", |ui| {
            // a long name is cut short rather than widening the card
            egui::ComboBox::from_id_salt(("ai", i))
                .width(ui.available_width())
                .truncate()
                .selected_text(p.ai.label())
                .show_ui(ui, |ui| {
                    for ai in Ai::ALL.into_iter().filter(|a| a.plays(squares)) {
                        ui.selectable_value(&mut p.ai, ai, ai.label());
                    }
                });
        });
        if p.ai == Ai::SproutCustom {
            sprout_setup(ui, &mut p.sprout);
        }
        if p.ai.is_sprout() {
            ui.label(
                RichText::new("Sprout answers at once: time and depth do not apply.")
                    .color(ui.visuals().weak_text_color()),
            );
            ui.checkbox(&mut p.pause, "Pause a moment before moving");
            return;
        }
        widgets::row(ui, "Time", |ui| {
            // the slider snaps to round times; the number can be typed
            let mut k = (0..TIMES_CS.len()).min_by_key(|&k| TIMES_CS[k].abs_diff(p.time_cs)).unwrap();
            let mut secs = p.time_cs as f64 / 100.0;
            let number = egui::DragValue::new(&mut secs)
                .range(0.01..=MAX_TIME_CS as f64 / 100.0)
                .speed(0.05)
                .max_decimals(2)
                .suffix(" s");
            let (slid, typed) = widgets::slider_with_number(ui, &mut k, TIMES_CS.len() - 1, number);
            if slid {
                p.time_cs = TIMES_CS[k];
            } else if typed {
                p.time_cs = ((secs * 100.0).round() as u32).clamp(1, MAX_TIME_CS);
            }
        });
        widgets::row(ui, "Depth", |ui| {
            // last stop: no limit (0)
            let mut k = if p.depth == 0 { MAX_DEPTH as usize } else { p.depth.clamp(1, MAX_DEPTH) as usize - 1 };
            let text = if p.depth == 0 { "No limit".to_string() } else { p.depth.to_string() };
            if widgets::slider_with_value(ui, &mut k, MAX_DEPTH as usize, &text) {
                p.depth = if k == MAX_DEPTH as usize { 0 } else { k as u32 + 1 };
            }
        });
    });
}

/// A slider over `min..=max` in steps of `step`, showing `text(value)`.
fn step_slider(ui: &mut egui::Ui, label: &str, v: &mut i32, (min, max, step): (i32, i32, i32), text: &str) {
    widgets::row(ui, label, |ui| {
        let mut k = ((*v).clamp(min, max) - min) as usize / step as usize;
        if widgets::slider_with_value(ui, &mut k, ((max - min) / step) as usize, text) {
            *v = min + k as i32 * step;
        }
    });
}

/// Sprout custom's habits, as sliders.
fn sprout_setup(ui: &mut egui::Ui, h: &mut [i32; 5]) {
    let [notice, reply, depth, lines, noise] = h;
    step_slider(ui, "Notices", notice, (0, 100, 5), &format!("{notice}%"));
    step_slider(ui, "Reads", depth, (1, 5, 1), &format!("{depth} ahead"));
    if *depth > 1 {
        step_slider(ui, "Lines", lines, (1, 6, 1), &lines.to_string());
    } else {
        step_slider(ui, "Replies", reply, (0, 100, 5), &format!("{reply}%"));
    }
    step_slider(ui, "Misjudges", noise, (0, 500, 10), &format!("{:.1}", *noise as f32 / 100.0));
    ui.label(
        RichText::new(
            "Notices: how often it sees an ordinary move. Reads: moves ahead. Lines: replies it follows \
             each time. Replies: how often it checks yours (reading 1 ahead). Misjudges: how far off \
             its judgement can be, in slimes.",
        )
        .small()
        .color(ui.visuals().weak_text_color()),
    );
}

fn square_at(p: Pos2, origin: Pos2, cell: f32, b: &Board) -> Option<Sq> {
    let x = ((p.x - origin.x) / cell).floor();
    let y = ((p.y - origin.y) / cell).floor();
    (x >= 0.0 && y >= 0.0 && (x as usize) < b.w && (y as usize) < b.h).then_some((x as usize, y as usize))
}

/// A key's name for a menu entry; none on Android (no keyboard).
fn key_hint(key: &str) -> &str {
    if TOUCH { "" } else { key }
}

/// Which of a look's bodies (Ink has three per side) lies on `s`.
fn form(s: Sq) -> usize {
    (s.0 * 5 + s.1 * 7 + s.0 * s.1) % sprites::FORMS
}

/// Whether the slime on `s` has its eyes closed at `now` (seconds), and how
/// long until that changes. Each square has its own rhythm, 6 to 13 s.
fn blink(s: Sq, now: f64) -> (bool, f64) {
    const CLOSED: f64 = 0.15;
    let h = ((s.0 * 73 + s.1 * 151 + 17) as u64 * 2654435761 % 4294967296) as f64 / 4294967296.0;
    let period = 6.0 + 7.0 * h;
    let t = (now + h * 97.0) % period;
    if t < CLOSED { (true, CLOSED - t) } else { (false, period - t) }
}

fn format_cs(cs: u32) -> String {
    format!("{}.{:02} s", cs / 100, cs % 100)
}

fn apply_theme(ctx: &egui::Context, theme: Theme) {
    ctx.set_theme(match theme {
        Theme::System => egui::ThemePreference::System,
        Theme::Dark => egui::ThemePreference::Dark,
        Theme::Light => egui::ThemePreference::Light,
    });
}

// The text of the 2007 rules screen (original-2007/rules.bmp).
const RULES: &str = "The game is played on a 7 by 7 board; each player starts off with two slimes of his/her \
color on diagonally opposite corners of the board. At each turn, a player may either create a new slime \
adjacent to any of his existing slimes, or jump to a position of distance 2, thereby losing the original \
slime. In either case, all the opponent's slimes adjacent to the newly created or positioned slime switch \
color to become that player's. If no legal moves are available to a player he must pass. If a legal move \
is possible, the player cannot pass. The game ends when the board is full. The player who has more slimes \
wins. There is no rule against repeated moves or positions as in chess and go, so a game could potentially \
last forever. This is probably a short sight by the authors of the game. SlimeWar fixes this by \
implementing a threefold repetition draw rule as defined by FIDE.";

const CONTROLS: &[(&str, &str)] = &[
    ("Click", "select one of your slimes, then click an empty square up to two steps away"),
    ("Esc", "menu: players, time, depth, board size"),
    ("U", "undo a move"),
    ("R", "redo a move"),
    ("D", "continue playing from here after undoing"),
    ("F", "make the computer move now"),
    ("Ctrl +/-", "zoom"),
];

const TOUCH_CONTROLS: &[(&str, &str)] = &[
    ("Tap", "one of your slimes, then an empty square up to two steps away"),
    ("Menu", "players, time, depth, board size (also the back button)"),
    ("Undo, Redo", "go back and forward through the moves"),
    ("Continue", "play on from here after undoing"),
    ("Move now", "make the computer move with what it has found"),
];

impl eframe::App for App {
    /// Runs before every frame and also while the window is minimized, so
    /// a computer-vs-computer game keeps going.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.step(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.keys(&ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::BrowserBack)) {
            self.back();
        }
        // a phone held upright: players above the board instead of beside it
        let narrow = ctx.content_rect().width() < 560.0;

        self.inset_panels(ui);
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        if TOUCH {
            egui::Panel::bottom("touch").show(ui, |ui| self.touch_bar(ui));
        } else {
            egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        }
        if narrow {
            egui::Panel::top("players").show(ui, |ui| self.compact_header(ui));
        } else {
            egui::Panel::right("info").resizable(false).exact_size(230.0).show(ui, |ui| self.side_panel(ui));
        }
        egui::CentralPanel::default().show(ui, |ui| self.board_view(ui));

        if self.setup_open {
            self.setup_dialog(&ctx);
        }
        self.dialogs(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, STORAGE_KEY, &self.settings);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cancel_search();
        for e in &mut self.engines {
            e.engine = None; // Drop sends quit
        }
    }
}
