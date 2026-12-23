use asn1_rs_impl::{encode_int, encode_oid};

#[test]
fn test_encode_oid() {
    // example from http://luca.ntop.org/Teaching/Appunti/asn1.html
    let oid = encode_oid! {1.2.840.113549};
    assert_eq!(oid, [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d]);
}

#[test]
fn test_encode_int() {
    //
    let int = encode_int!(1234);
    assert_eq!(int, [0x04, 0xd2]);
    // zero is encoded as one byte
    assert_eq!(encode_int!(0), [0x00]);
    // a leading zero is required if the first bit is set, or the integer would be negative
    assert_eq!(encode_int!(127), [0x7f]);
    assert_eq!(encode_int!(128), [0x00, 0x80]);
    assert_eq!(encode_int!(255), [0x00, 0xff]);
    assert_eq!(encode_int!(256), [0x01, 0x00]);
    assert_eq!(encode_int!(32768), [0x00, 0x80, 0x00]);
    assert_eq!(
        encode_int!(0xffff_ffff_ffff_ffff),
        [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]
    );
}
