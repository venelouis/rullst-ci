#[path = "pii_scan.rs"]
pub mod scan;
#[path = "pii_cards.rs"]
pub mod cards;
pub fn mask(s: &str) -> String {
    
    let mut c: Vec<char> = s.chars().collect();
    cards::mask_card_numbers(&mut c);
    c.into_iter().collect()
}
