#[path = "../old/media_type.rs"]
pub mod media_type;
#[path = "../old/pii.rs"]
pub mod pii;
#[path = "../abl/mod.rs"]
pub mod abl;
pub mod csrf_multipart {
    pub fn multipart_boundary<'a>(_: &'a str, _: &str) -> Option<&'a str> { None }
}
#[path = "../cur/mod.rs"]
pub mod cur;
#[path = "../simp/mod.rs"]
pub mod simp;
