#[path = "pii_scan.rs"]
pub mod scan;
#[path = "pii_cards.rs"]
pub mod cards;
pub fn mask(flags: u32, s: &str) -> String {
    cards::FLAGS.store(flags, std::sync::atomic::Ordering::Relaxed);
    let mut c: Vec<char> = s.chars().collect();
    cards::mask_card_numbers(&mut c);
    c.into_iter().collect()
}
