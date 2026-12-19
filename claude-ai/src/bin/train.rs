//! claude-train: trains the evaluation network (nnue.rs) on self-play
//! positions from claude-datagen.
//!
//!   claude-train OUT.nn DATA... [-H hidden] [-B buckets] [-e epochs]
//!                [-l lambda] [-r learning-rate] [-j threads] [-i start.nn] [-S]
//!
//! -S squares the clipped ReLU (SCReLU).
//!
//! The target mixes the search score and the game result:
//! lambda * sigmoid(score / 400) + (1 - lambda) * result. Each position is
//! used in a random one of the board's 8 symmetries. OUT is rewritten after
//! every epoch.

use claude_ataxx::data::{Record, permute, read_file, symmetries};
use claude_ataxx::nnue::{self, INPUTS, Network, QA, QB, SCALE, SQUARES, bucket};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn uniform(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[derive(Clone)]
struct Params {
    squared: bool,
    h: usize,
    b: usize,
    w1: Vec<f32>,
    b1: Vec<f32>,
    w2: Vec<f32>,
    b2: Vec<f32>,
}

impl Params {
    fn zeros(squared: bool, h: usize, b: usize) -> Params {
        Params { squared, h, b, w1: vec![0.0; INPUTS * h], b1: vec![0.0; h], w2: vec![0.0; b * h], b2: vec![0.0; b] }
    }
    fn slices_mut(&mut self) -> [&mut Vec<f32>; 4] {
        [&mut self.w1, &mut self.b1, &mut self.w2, &mut self.b2]
    }
    fn clear(&mut self) {
        self.slices_mut().into_iter().for_each(|v| v.iter_mut().for_each(|x| *x = 0.0));
    }
    fn add(&mut self, o: &Params) {
        let [a, b, c, d] = self.slices_mut();
        for (x, y) in [(a, &o.w1), (b, &o.b1), (c, &o.w2), (d, &o.b2)] {
            x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
        }
    }

    /// Forward pass; returns (output, hidden pre-activations). The output
    /// times SCALE is the score in centipawns.
    fn forward(&self, me: u64, opp: u64, acc: &mut [f32]) -> f32 {
        let h = self.h;
        acc.copy_from_slice(&self.b1);
        for f in features(me, opp) {
            acc.iter_mut().zip(&self.w1[f * h..f * h + h]).for_each(|(a, w)| *a += w);
        }
        let k = bucket((me | opp).count_ones(), self.b);
        let w2 = &self.w2[k * h..k * h + h];
        let act = |a: f32| {
            let c = a.clamp(0.0, 1.0);
            if self.squared { c * c } else { c }
        };
        self.b2[k] + acc.iter().zip(w2).map(|(&a, w)| act(a) * w).sum::<f32>()
    }

    fn quantize(&self) -> Network {
        let q = |v: &[f32], s: f32| v.iter().map(|x| (x * s).round().clamp(-32767.0, 32767.0) as i16).collect();
        Network::from_parts(
            self.squared,
            self.h,
            self.b,
            q(&self.w1, QA as f32),
            q(&self.b1, QA as f32),
            q(&self.w2, QB as f32),
            self.b2.iter().map(|x| (x * (QA * QB) as f32).round() as i32).collect(),
        )
    }

    fn from_network(n: &Network) -> Params {
        let bytes = n.to_bytes();
        let h = n.hidden;
        let b = n.buckets;
        let mut at = 20;
        let mut i16s = |cnt: usize, s: f32| -> Vec<f32> {
            let v =
                bytes[at..at + 2 * cnt].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / s).collect();
            at += 2 * cnt;
            v
        };
        let w1 = i16s(INPUTS * h, QA as f32);
        let b1 = i16s(h, QA as f32);
        let w2 = i16s(b * h, QB as f32);
        let b2 = bytes[at..at + 4 * b]
            .chunks_exact(4)
            .map(|c| i32::from_le_bytes(c.try_into().unwrap()) as f32 / (QA * QB) as f32)
            .collect();
        Params { squared: n.squared, h, b, w1, b1, w2, b2 }
    }
}

fn features(me: u64, opp: u64) -> impl Iterator<Item = usize> {
    bits(me).chain(bits(opp).map(|s| s + SQUARES))
}

fn bits(mut b: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (b != 0).then(|| {
            let s = b.trailing_zeros() as usize;
            b &= b - 1;
            s
        })
    })
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

fn target(r: &Record, lambda: f32) -> f32 {
    let wdl = (r.stm_result() as f32 + 1.0) / 2.0;
    lambda * sigmoid(r.score as f32 / SCALE as f32) + (1.0 - lambda) * wdl
}

/// Adds this sample's gradient to `g`; returns its loss.
fn backprop(p: &Params, g: &mut Params, me: u64, opp: u64, t: f32, acc: &mut [f32]) -> f32 {
    let h = p.h;
    let out = p.forward(me, opp, acc);
    let pred = sigmoid(out);
    let err = pred - t;
    let d = 2.0 * err * pred * (1.0 - pred);
    let k = bucket((me | opp).count_ones(), p.b);
    g.b2[k] += d;
    let w2 = &p.w2[k * h..k * h + h];
    let gw2 = &mut g.w2[k * h..k * h + h];
    // reuse acc for the hidden gradient
    for i in 0..h {
        let a = acc[i];
        let c = a.clamp(0.0, 1.0);
        let inside = a > 0.0 && a < 1.0;
        if p.squared {
            gw2[i] += d * c * c;
            acc[i] = if inside { d * w2[i] * 2.0 * c } else { 0.0 };
        } else {
            gw2[i] += d * c;
            acc[i] = if inside { d * w2[i] } else { 0.0 };
        }
    }
    g.b1.iter_mut().zip(acc.iter()).for_each(|(x, y)| *x += y);
    for f in features(me, opp) {
        g.w1[f * h..f * h + h].iter_mut().zip(acc.iter()).for_each(|(x, y)| *x += y);
    }
    err * err
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |f: &str| -> Option<String> {
        let i = args.iter().position(|a| a == f)?;
        args.remove(i);
        Some(args.remove(i))
    };
    let hidden: usize = flag("-H").map_or(128, |s| s.parse().unwrap());
    let buckets: usize = flag("-B").map_or(4, |s| s.parse().unwrap());
    let epochs: usize = flag("-e").map_or(12, |s| s.parse().unwrap());
    let lambda: f32 = flag("-l").map_or(0.5, |s| s.parse().unwrap());
    let lr0: f32 = flag("-r").map_or(0.002, |s| s.parse().unwrap());
    let threads: usize = flag("-j").map_or(2, |s| s.parse().unwrap());
    let start = flag("-i");
    let squared = args.iter().position(|a| a == "-S").map(|i| args.remove(i)).is_some();
    if args.len() < 2 {
        eprintln!(
            "usage: claude-train OUT.nn DATA... [-H hidden] [-B buckets] [-e epochs] [-l lambda] [-r lr] [-j threads]"
        );
        std::process::exit(2);
    }
    let out = args.remove(0);
    let mut data: Vec<Record> = Vec::new();
    for f in &args {
        data.extend(read_file(f).unwrap_or_else(|e| panic!("{f}: {e}")));
    }
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    for i in (1..data.len()).rev() {
        data.swap(i, (rng.next() % (i as u64 + 1)) as usize);
    }
    let n_val = (data.len() / 50).min(50_000);
    let (val, train) = data.split_at(n_val);
    eprintln!(
        "{} training positions, {} validation; hidden {hidden}, buckets {buckets}, lambda {lambda}{}",
        train.len(),
        val.len(),
        if squared { ", SCReLU" } else { "" }
    );

    let mut p = match &start {
        Some(f) => {
            let n = nnue::Network::load(&std::fs::read(f).expect("start net")).expect("start net");
            assert_eq!((n.squared, n.hidden, n.buckets), (squared, hidden, buckets), "start net has another shape");
            Params::from_network(&n)
        }
        None => {
            let mut p = Params::zeros(squared, hidden, buckets);
            let a = 1.0 / (24.0f32).sqrt();
            p.w1.iter_mut().for_each(|w| *w = (rng.uniform() * 2.0 - 1.0) * a);
            p.b1.iter_mut().for_each(|w| *w = 0.25 + 0.25 * rng.uniform());
            let a2 = 1.0 / (hidden as f32).sqrt();
            p.w2.iter_mut().for_each(|w| *w = (rng.uniform() * 2.0 - 1.0) * a2);
            p
        }
    };
    let syms = symmetries(7);
    let mut m = Params::zeros(squared, hidden, buckets);
    let mut v = Params::zeros(squared, hidden, buckets);
    let (beta1, beta2, eps) = (0.9f32, 0.999f32, 1e-8f32);
    let batch = 16384;
    let mut step = 0i32;
    let mut grads: Vec<Params> = (0..threads).map(|_| Params::zeros(squared, hidden, buckets)).collect();
    let val_loss = |p: &Params| -> f32 {
        let mut acc = vec![0.0; hidden];
        val.iter()
            .map(|r| {
                let (me, opp) = r.sides();
                let e = sigmoid(p.forward(me, opp, &mut acc)) - target(r, lambda);
                e * e
            })
            .sum::<f32>()
            / val.len() as f32
    };
    eprintln!("start: validation loss {:.5}", val_loss(&p));
    let total_steps = (epochs * train.len().div_ceil(batch)) as f32;
    for epoch in 0..epochs {
        let t0 = std::time::Instant::now();
        let mut loss_sum = 0.0f64;
        let mut order: Vec<u32> = (0..train.len() as u32).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, (rng.next() % (i as u64 + 1)) as usize);
        }
        let seed = rng.next();
        for (bi, chunk) in order.chunks(batch).enumerate() {
            let per = chunk.len().div_ceil(threads);
            let losses: Vec<f64> = std::thread::scope(|s| {
                let handles: Vec<_> = grads
                    .iter_mut()
                    .zip(chunk.chunks(per))
                    .enumerate()
                    .map(|(ti, (g, part))| {
                        let p = &p;
                        let syms = &syms;
                        s.spawn(move || {
                            g.clear();
                            let mut acc = vec![0.0; p.h];
                            let mut r =
                                Rng((seed ^ (bi as u64) << 8 ^ ti as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
                            let mut loss = 0.0f64;
                            for &i in part {
                                let rec = &train[i as usize];
                                let (me, opp) = rec.sides();
                                let sym = &syms[(r.next() % 8) as usize];
                                let (me, opp) = (permute(me, sym), permute(opp, sym));
                                loss += backprop(p, g, me, opp, target(rec, lambda), &mut acc) as f64;
                            }
                            loss
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            loss_sum += losses.iter().sum::<f64>();
            let (first, rest) = grads.split_at_mut(1);
            for g in rest.iter() {
                first[0].add(g);
            }
            // Adam, learning rate decaying to a tenth over the run
            step += 1;
            let lr = lr0 * 0.1f32.powf(step as f32 / total_steps);
            let scale = 1.0 / chunk.len() as f32;
            let bc1 = 1.0 - beta1.powi(step);
            let bc2 = 1.0 - beta2.powi(step);
            let g = &first[0];
            let limits = [1.98f32, 1.98, 31.0, 1e6];
            for (((pw, gw), (mw, vw)), lim) in p
                .slices_mut()
                .into_iter()
                .zip([&g.w1, &g.b1, &g.w2, &g.b2])
                .zip(m.slices_mut().into_iter().zip(v.slices_mut()))
                .zip(limits)
            {
                for i in 0..pw.len() {
                    let gr = gw[i] * scale;
                    mw[i] = beta1 * mw[i] + (1.0 - beta1) * gr;
                    vw[i] = beta2 * vw[i] + (1.0 - beta2) * gr * gr;
                    let upd = lr * (mw[i] / bc1) / ((vw[i] / bc2).sqrt() + eps);
                    pw[i] = (pw[i] - upd).clamp(-lim, lim);
                }
            }
        }
        let vl = val_loss(&p);
        let net = p.quantize();
        std::fs::write(&out, net.to_bytes()).expect("write net");
        // how well the quantized net matches the float one
        let mut acc = vec![0.0; hidden];
        let qerr: f32 = val
            .iter()
            .take(2000)
            .map(|r| {
                let (me, opp) = r.sides();
                (p.forward(me, opp, &mut acc) * SCALE as f32 - net.evaluate(me, opp) as f32).abs()
            })
            .sum::<f32>()
            / 2000f32.min(val.len() as f32);
        eprintln!(
            "epoch {:>2}: train loss {:.5}, validation loss {vl:.5}, quantization error {qerr:.1} cp, {:.0} s",
            epoch + 1,
            loss_sum / train.len() as f64,
            t0.elapsed().as_secs_f64()
        );
    }
}
