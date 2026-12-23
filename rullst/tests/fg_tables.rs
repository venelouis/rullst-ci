#![allow(dead_code)]
use rullst::security::runtime::form_guard::*;
use std::time::*;

// (text, a person would call it a link, category)
const T: &[(&str, bool)] = &[
 // no link expected
 ("Preciso de um dev Node.js/React para o site", false),
 ("Trabalho com Vue.js/Nuxt.js e Next.js/Tailwind", false),
 ("Looking for a Node.js/TypeScript developer", false),
 ("three.js/WebGL experience", false),
 ("Sei C#/ASP.NET/VB.NET", false),
 ("experiência em ASP.net/MVC", false),
 ("socket.io/redis", false),
 ("leia o README.md/CHANGELOG.md", false),
 ("the file main.ts/app.ts fails", false),
 ("deploy.sh/run.sh", false),
 ("main.py/utils.py", false),
 ("index.html/style.css", false),
 ("foto.jpg/foto.png", false),
 ("planilha.xls/xlsx", false),
 ("e/ou", false), ("Quero aula particular e/ou em grupo.", false),
 ("80 km/h", false), ("S.A./Ltda", false), ("S.A/Ltda.", false), ("Sr./Sra.", false), ("Sr./Sra. Silva", false),
 ("Dr./Dra. Ana", false), ("Prof.ª/Prof.", false), ("prof.dr/dra", false), ("Ilmo.sr/sra", false),
 ("p.ex./i.e.", false), ("a.C./d.C.", false), ("a.m./p.m.", false), ("i.e./e.g.", false), ("N.º 5/6", false),
 ("R$ 1.500,00/mês", false), ("R$ 1.500/mês", false), ("US$ 9.99/mo", false), ("$1.5k/yr", false), ("R$ 50.hr/aula", false),
 ("dia 24/12/2026 às 10.30/11.30", false), ("24.12.2026/25.12.2026", false), ("12.dez/13.dez", false),
 ("versão 13.1.0-rc.1/rc.2", false), ("v1.2.x/v1.3.x", false), ("1.0.rc/2", false),
 ("ana@exemplo.com.br", false), ("ana@exemplo.com.br/bia@exemplo.com.br", false), ("ana.silva@uol.com.br / 11 99999-0000", false),
 ("ana.silva@exemplo.com/11999990000", false), ("mailto:ana@exemplo.com", false),
 ("Gostei muito.eu/ela vamos", false), ("Obrigado.Eu/ela vamos", false), ("terminou.se/quando", false),
 ("It is fine.we/they agree", false), ("Call me.my/our number", false), ("etc.ou/e", false),
 ("C:\\Users\\ana", false), ("C://Users/ana", false), ("D:/fotos/a.br/x", false), ("/etc/nginx/a.conf", false),
 ("pt.BR/en.US", false), ("24/7", false), ("w/o", false), ("1/2 kg", false), ("5.kg/m", false), ("10.mg/ml", false),
 ("...", false), ("Oi...eu/ela", false), ("wwwwww.", false), ("www", false), ("Santos.SP/RJ", false), ("PDF.zip/rar", false),
 // links expected
 ("https://exemplo.com", true), ("(https://exemplo.com)", true), ("“https://exemplo.com”", true), ("veja:https://exemplo.com.", true),
 ("Http://Exemplo.com", true), ("https://пример.рф", true), ("https://münchen.de/", true), ("münchen.de/angebot", true), ("пример.рф/акция", true),
 ("ação.com.br/x", true), ("ac\u{327}a\u{303}o.com.br/x", true), ("xn--ao-jia.com/x", true),
 ("[oferta](https://x.co)", true), ("[oferta](bit.ly/abc)", true), ("<bit.ly/abc>", true), ("**bit.ly/abc**", true), ("_bit.ly/abc_", true), ("`bit.ly/abc`", true),
 ("<a href='//evil.com/x'>a</a>", true), ("<a href=evil.com/x>a</a>", true), ("[url=https://x.co]a[/url]", true),
 ("t.me/+AbCdEfGhIj", true), ("t.me/joinchat/AbC", true), ("chat.whatsapp.com/AbCdEf", true), ("wa.me/5511999990000", true), ("api.whatsapp.com/send?phone=55", true),
 ("minhaloja.com/?ref=123", true), ("minhaloja.com/?utm_source=x", true), ("minhaloja.com?ref=1", true), ("minhaloja.com/#promo", true), ("exemplo.com/_x", true), ("exemplo.com/-x", true), ("exemplo.com/%20x", true),
 ("BIT.LY/3xYzAb", true), ("EXEMPLO.COM.BR/PROMO", true), ("Exemplo.Com/promo", true),
 ("exemplo.com:8080/a", true), ("exemplo.com./a", true), ("exemplo.com", true), ("exemplo.com/", true),
 ("tinyurl.com/abc!", true), ("cutt.ly/abc,", true), ("is.gd/abc;", true), ("exemplo.shop/x", true), ("exemplo.online/x", true), ("exemplo.xyz/x", true), ("exemplo.info/x", true), ("rebrand.link/x", true), ("exemplo.app/x", true),
 ("youtu.be/abc", true), ("a.co/d/abc", true), ("WWW.exemplo.com", true), ("www2.exemplo.com.br", true), ("www.ação.com.br", true), ("http://192.168.0.1", true), ("192.168.0.1/admin", true), ("https://[2001:db8::1]/", true),
 ("oferta→bit.ly/abc", true), ("oferta\u{200b}bit.ly/abc", true), ("bit\u{200b}.ly/abc", true), ("ofertas😀bit.ly/abc", true), ("https:\u{200b}//x.co", true), ("bit.ly／abc", true),
 ("\nwww.exemplo.com\n", true), ("Visite www.exemplo.com.", true), ("site=www.exemplo.com", true), ("_www.exemplo.com_", true),
];

#[test]
fn tables() {
    let (mut fp, mut fneg) = (0, 0);
    for (t, want) in T {
        let got = contains_link(t);
        if got != *want { if got { fp += 1; print!("FALSE POSITIVE ") } else { fneg += 1; print!("missed         ") } println!("{t:?}"); }
    }
    println!("texts {} false-positives {fp} missed {fneg}", T.len());

    // linear time at 256 KiB, 1 MiB, 4 MiB
    for unit in ["a", ".", "/", "a.", "a/", "www", "www.", "://", "a://", "a.b/", "@a.me/", "a.me/ ", "é.é/", "ab.", "a-", "a.a.a.a", "://a:", "@www.a ", "_a.com/", "/.", "é", "\u{10ffff}/", "a.com/-", "a.js/?", "a.js/+", "a.ts/#", "?#+/"] {
        let mut row = vec![];
        for kib in [256usize, 1024, 4096] {
            let text = unit.repeat(kib * 1024 / unit.len());
            let s = Instant::now(); let r = contains_link(&text); row.push((s.elapsed().as_micros(), r));
        }
        println!("{unit:12?} {row:?}");
    }
    // one slow tail: long label then many slashes / dots
    for text in [format!("{}{}", "a".repeat(524_288), "/".repeat(524_288)), format!("{}{}", "a".repeat(524_288), ".".repeat(524_288)), format!("{}/{}", ".a".repeat(262_144), "a.".repeat(262_144)), format!("{}.com", "a.".repeat(500_000)), format!("@{}.com/x", "a.".repeat(500_000))] {
        let s = Instant::now(); let r = contains_link(&text); println!("tail {} {r} {:?}", &text[..3], s.elapsed());
    }

    // tokens
    let key = b"0123456789abcdef0123456789abcdef";
    let g = FormGuard::try_new(key, "contact").unwrap().try_with_times(Duration::ZERO, Duration::from_secs(7200)).unwrap();
    let tok = g.issue();
    assert_eq!(g.check(&tok, ""), FormCheck::Accepted);
    let mut variants: Vec<String> = vec![tok.to_uppercase(), format!("{}{}", &tok[..16], tok[16..].to_uppercase()), format!("{}{}", tok[..16].to_uppercase(), &tok[16..]), format!("+{}", &tok[1..]), format!("-{}", &tok[1..]), format!("{tok} "), format!(" {}", &tok[..79]), format!("0{tok}"), tok[1..].to_string(), format!("{}\0", &tok[..79]), format!("{tok}\0"), format!("0x{}", &tok[2..])];
    for split in 0..80 { for ch in ["é", "€", "😀", "\u{ff10}"] { let mut s = String::from_utf8_lossy(&tok.as_bytes()[..split]).into_owned(); s.push_str(ch); while s.len() < 80 { s.push('0'); } variants.push(s); } }
    for v in &variants { assert_eq!(g.check(v, ""), FormCheck::Invalid, "{v:?}"); }
    println!("{} altered tokens invalid", variants.len());
    let mut accepted = 0;
    for i in 0..80 { for b in 0..128u8 { let mut v = tok.clone().into_bytes(); v[i] = b; if g.check(std::str::from_utf8(&v).unwrap(), "") != FormCheck::Invalid { accepted += 1; assert_eq!(v, tok.as_bytes()); } } }
    println!("accepted spellings with one byte replaced (80 = the token itself): {accepted}");
    let hex: String = tok.bytes().map(|c| char::from_digit((c - b'a') as u32, 16).unwrap()).collect();
    assert_eq!(g.check(&hex, ""), FormCheck::Invalid);
    let mixed = format!("{}{}", &hex[..16], &tok[16..]); assert_eq!(g.check(&mixed, ""), FormCheck::Invalid);
    // form/stamp ambiguity, names that differ only at the end, unicode NUL-like
    for n in ["contac", "contact ", "contactt", "Contact", "contact0", "conta\u{0441}t"] { let o = FormGuard::try_new(key, n).unwrap(); assert_eq!(o.check(&tok, ""), FormCheck::Invalid); }
    // HMAC pads short keys with zeros: key and key+NUL are the same key
    let mut k2 = key.to_vec(); k2.push(0);
    println!("key+NUL same tag: {}", FormGuard::try_new(&k2, "contact").unwrap().check(&tok, "") != FormCheck::Invalid);
    println!("all-zero 32 byte key accepted: {}", FormGuard::try_new([0u8; 32], "contact").is_ok());

    // time extremes
    for t in [UNIX_EPOCH, UNIX_EPOCH - Duration::from_secs(1 << 40), UNIX_EPOCH + Duration::from_secs(i64::MAX as u64)] {
        let k = g.issue_at(t); println!("issue_at {t:?} -> {} {:?}", &k[..16], g.check(&k, ""));
    }
    for (a, b) in [(Duration::ZERO, Duration::from_nanos(1)), (Duration::from_nanos(1), Duration::from_nanos(2)), (Duration::ZERO, Duration::MAX), (Duration::MAX - Duration::from_nanos(1), Duration::MAX), (Duration::MAX, Duration::MAX)] {
        let r = FormGuard::try_new(key, "c").unwrap().try_with_times(a, b); println!("times {a:?} {b:?} ok={} {:?}", r.is_ok(), r.map(|g| g.check(&g.issue(), "")));
    }
    println!("sub 20s from epoch: {:?}", std::panic::catch_unwind(|| UNIX_EPOCH - Duration::from_secs(20)).is_ok());
    // huge input cost
    let big = "0".repeat(64 << 20); let s = Instant::now(); let _ = g.check(&big, &big); println!("64 MiB token: {:?}", s.elapsed());
    let s = Instant::now(); for _ in 0..100_000 { std::hint::black_box(g.check(&tok, "")); } println!("check: {:?} each", s.elapsed() / 100_000);
}
