use super::*;

#[test]
fn remove_if_reports_whether_it_removed_an_element() {
    let mut v = vec![1, 2, 3];
    assert!(remove_if(&mut v, |x| x % 2 == 0));
    assert!(!remove_if(&mut v, |x| x % 2 == 0));
}

#[test]
fn combine_puts_the_longer_vectors_elements_first() {
    type Case = (&'static str, Vec<i32>, Vec<i32>, Vec<i32>);

    let cases: &[Case] = &[
        ("a longer destination", vec![1, 2], vec![3], vec![1, 2, 3]),
        ("a longer source", vec![1], vec![2, 3], vec![2, 3, 1]),
        ("vectors of one length", vec![1], vec![2], vec![1, 2]),
        ("an empty source", vec![1], vec![], vec![1]),
        ("an empty destination", vec![], vec![1], vec![1]),
    ];
    for (case, destination, source, expected) in cases {
        let mut combined = destination.clone();
        combine(&mut combined, source.clone());
        assert_eq!(combined, *expected, "{case}");
    }
}
