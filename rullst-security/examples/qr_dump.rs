//! Writes enrolment QR codes, one per NUL.
#![allow(warnings)]
fn main() {
    use std::io::Write;
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut out = std::io::stdout().lock();
    let (mut changed, mut total) = (0, 0);
    for i in 0..n {
        let secret = rullst_security::generate_mfa_secret();
        let svg = rullst_security::build_mfa_qr_svg("Rullst", &format!("user{i}@example.com"), &secret).unwrap();
        total += 1;
        if rullst_core::security::mask_pii(&svg) != svg { changed += 1; }
        if i < 40 { out.write_all(svg.as_bytes()).unwrap(); out.write_all(b"\0").unwrap(); }
    }
    eprintln!("qr codes {total}, changed by the branch {changed}");
}
