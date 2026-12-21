use super::*;

#[test]
fn arg_answers_the_first_value_of_its_key_or_nothing() {
    let query = Query {
        args: vec![
            (b"text".as_slice(), b"first".as_slice()),
            (b"text".as_slice(), b"second".as_slice()),
        ],
    };
    let cases: &[(&str, &[u8], &[u8])] = &[
        ("a key given twice", b"text", b"first"),
        ("a key not given", b"entities", b""),
    ];
    for (case, key, value) in cases {
        assert_eq!(query.arg(key), *value, "{case}");
    }
}
