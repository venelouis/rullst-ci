use release_line::answer;

#[test]
fn it_says_that_it_is_well() {
    assert_eq!(answer("/health", "v1"), (200, "ok".to_owned()));
}

#[test]
fn it_says_which_release_it_is() {
    assert_eq!(answer("/release", "v1").1, "v1");
}

#[test]
fn an_unknown_address_is_not_a_success() {
    assert_eq!(answer("/secret", "v1").0, 404);
}
