use rullst_ai::ai::AiGuardrails;
use std::time::{Duration, Instant};
const U: &[&str] = &["[","[[","![","*","_","**a","*a ","`","``","``` ","$","$$","<","<a ","<a href=\"","&","&amp","|","| a ","> ","- ","\t","\r","[a]: /x\n","[^1]","[^1]: x\n","~","~~a","\\","]","](","]: ","(","\n","\n\n","1. ","# ","<!--","<![CDATA[","<?","{","}","[a][b]","[a]","![a]","![a](x.png)","`x` ","*x* ","[x](y) ","a\n: b\n","\n---\n","\n===\n","x | y\n-|-\n","[[w]]","![[w]]","$x$ ","<b>","</b>","<img x=","<img src=a ","<img x=\"","'","\"","=","<input a=","<video ","&#","&#x","%","\\(","\\[","> > ","  - ","    ","\n> ","\n- ","\n1. ","[l]: /x\n\n","- a\n> q\n\n","[l]:\n","\"t\"\n","((","[](","[]()","![](","![]()","!","![a][","[a]:","\n[","\n[a]","]:[","<x","</","<img","a ","ab","\u{200d}","\u{1}","é","\u{3000}"];
fn build(core: &str, style: &str, all: bool, bytes: usize) -> String {
    let n = 63.min(bytes / 64);
    let pre = if all { "\u{200d}\u{1}" } else { "" };
    let imgs = match style { "one" => "![a](x.png) ".into(), "spans" => format!("{} ]", " `![a]`".repeat(n)), "open" => "![a ".repeat(n), "tags" => "<img x= ".repeat(n), "refs" => "![a][b] ".repeat(n), _ => String::new() };
    let tail = if all { "\n\n[l]: /x\n\n- a\n> q\n\nz\n" } else { "" };
    let end = if style == "oneend" { "![a](x.png)" } else { "" };
    let room = bytes.saturating_sub(pre.len() + imgs.len() + tail.len() + end.len() + 8);
    let body = core.repeat(room / core.len());
    if style == "spans" || style == "oneend" { format!("{pre}{body}{imgs}{end}{tail}") } else { format!("{pre}{imgs}{body}{end}{tail}") }
}
fn best(t: &str, n: usize) -> Duration { (0..n).map(|_| { let s = Instant::now(); std::hint::black_box(AiGuardrails::prepare(std::hint::black_box(t))).ok(); s.elapsed() }).min().unwrap() }
fn main() {
    let sizes = [512usize, 1024, 2048, 4096, 8192, 16384, 32768, 65536];
    let prose = "The quick brown fox isn't in a hurry; it reads the release notes, then writes a summary for the team. ";
    let code = "    let value = map.get(&key).ok_or(Error::Missing)?; // see [docs](https://docs.rs)\n";
    let md = "## Setup\n\nRun `cargo test` first. See ![logo](assets/logo.png) and [the guide](docs/guide.md).\n\n- one\n- two\n\n";
    for (name, unit) in [("prose", prose), ("code", code), ("markdown", md), ("cjk", "東京で会議があります。")] {
        print!("ordinary {name:9}");
        for b in sizes { let t: String = unit.repeat(b / unit.len() + 1); let mut e = b; while !t.is_char_boundary(e) { e -= 1 } print!(" {:>8.1}", best(&t[..e], 9).as_secs_f64() * 1e6); }
        println!(" us");
    }
    // The slowest shapes at 64 KiB.
    let mut all: Vec<(Duration, String, &str, bool)> = vec![];
    let mut cores: Vec<String> = U.iter().map(|s| s.to_string()).collect();
    let mut x = 7usize;
    for _ in 0..200 { x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); let (a, b) = ((x >> 20) % U.len(), (x >> 40) % U.len()); cores.push(format!("{}{}", U[a], U[b])); }
    for c in &cores { for s in ["one", "spans", "open", "tags", "refs", "oneend"] { for a in [true, false] { let t = build(c, s, a, 65536); all.push((best(&t, 1), c.clone(), s, a)); } } }
    all.sort_by(|a, b| b.0.cmp(&a.0));
    let mut max = [0f64; 8];
    for (i, (_, c, s, a)) in all.iter().take(60).enumerate() {
        let row: Vec<f64> = sizes.iter().map(|&z| best(&build(c, s, *a, z), 3).as_secs_f64() * 1e6).collect();
        for (m, r) in max.iter_mut().zip(&row) { *m = m.max(*r) }
        if i < 12 { println!("slow {c:?} {s} {a} {row:.0?} us"); }
    }
    println!("slowest per size {max:.0?} us for {sizes:?}");
    for b in [4096usize, 65536] {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
        rt.block_on(async {
            for k in ["pool", "thread"] {
                let text = "a".repeat(b); let mut v = vec![];
                for _ in 0..4000 { let s = Instant::now(); let t = text.clone();
                    if k == "pool" { tokio::task::spawn_blocking(move || t.len()).await.unwrap(); } else { let (tx, rx) = tokio::sync::oneshot::channel(); std::thread::Builder::new().spawn(move || { let _ = tx.send(t.len()); }).unwrap(); rx.await.unwrap(); }
                    v.push(s.elapsed()); }
                v.sort(); println!("hand-over {k} {b} B: p50 {:?} p99 {:?}", v[2000], v[3960]);
            }
        });
    }
}
