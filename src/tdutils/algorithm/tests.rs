use super::*;

#[test]
fn remove_if_removes_each_match_and_keeps_the_order_of_the_rest() {
    let mut v = vec![1, 2, 3, 4, 5];
    assert!(remove_if(&mut v, |x| x % 2 == 0));
    assert_eq!(v, [1, 3, 5]);
}

#[test]
fn remove_if_reports_a_vector_it_leaves_alone() {
    let mut v = vec![1, 3];
    assert!(!remove_if(&mut v, |x| x % 2 == 0));
    assert_eq!(v, [1, 3]);
}

#[test]
fn combine_puts_the_longer_vectors_elements_first() {
    // Each case holds its name, its destination, its source, and the combined
    // vector.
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
