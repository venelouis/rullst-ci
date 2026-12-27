/// What the application answers, without any network: easy to test.
pub fn answer(path: &str, release: &str) -> (u16, String) {
    match path {
        "/health" => (200, "ok".to_owned()),
        "/release" => (200, release.to_owned()),
        _ => (404, "not here".to_owned()),
    }
}
