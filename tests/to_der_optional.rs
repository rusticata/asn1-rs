#![cfg(feature = "std")]

use asn1_rs::*;
use hex_literal::hex;

#[derive(Debug, PartialEq, Sequence)]
#[asn1(parse = "BER,DER", encode = "BER,DER")]
struct OptionalFields {
    a: Option<bool>,
    #[tag_explicit(0)]
    #[optional]
    b: Option<u32>,
    #[tag_implicit(1)]
    #[optional]
    c: Option<u32>,
    d: u16,
}

#[derive(Debug, PartialEq, Sequence)]
#[asn1(parse = "DER", encode = "DER")]
struct ImplicitField<'a> {
    #[tag_implicit(0)]
    a: OctetString<'a>,
}

#[test]
fn to_der_option() {
    assert_eq!(Some(2u32).to_der_vec().unwrap(), hex!("02 01 02"));
    assert_eq!(Some(2u32).to_ber_vec().unwrap(), hex!("02 01 02"));
    assert_eq!(Some(2u32).tag(), Tag::Integer);
    assert_eq!(Some(2u32).der_total_len(), Length::Definite(3));

    // absent: no bytes
    assert!(None::<u32>.to_der_vec().unwrap().is_empty());
    assert!(<&Option<u32> as ToDer>::to_der_vec(&&None)
        .unwrap()
        .is_empty());
    assert_eq!(None::<u32>.der_total_len(), Length::Definite(0));

    let v = vec![Some(1u32), None, Some(3)];
    assert_eq!(v.to_der_vec().unwrap(), hex!("30 06 020101 020103"));
    assert_eq!(v.to_ber_vec().unwrap(), hex!("30 06 020101 020103"));
}

#[test]
fn to_der_option_tagged() {
    let mut v = Vec::new();
    Some(2u32)
        .der_encode_tagged_explicit(Class::ContextSpecific, 0, &mut v)
        .unwrap();
    assert_eq!(v, hex!("a0 03 020102"));

    v.clear();
    Some(2u32)
        .der_encode_tagged_implicit(Class::ContextSpecific, 0, &mut v)
        .unwrap();
    assert_eq!(v, hex!("80 01 02"));

    // absent: no bytes, not even the outer tag
    v.clear();
    None::<u32>
        .der_encode_tagged_explicit(Class::ContextSpecific, 0, &mut v)
        .unwrap();
    None::<u32>
        .der_encode_tagged_implicit(Class::ContextSpecific, 0, &mut v)
        .unwrap();
    assert!(v.is_empty());
}

#[test]
fn derive_optional_fields() {
    let mut value = OptionalFields {
        a: Some(true),
        b: Some(1),
        c: Some(2),
        d: 3,
    };
    let v = value.to_der_vec().unwrap();
    assert_eq!(v, hex!("30 0e 0101ff a003020101 810102 020103"));
    assert_eq!(value.to_ber_vec().unwrap(), v);
    let (_, value2) = OptionalFields::parse_der(Input::from(&v)).unwrap();
    assert_eq!(value, value2);

    value.a = None;
    value.b = None;
    value.c = None;
    let v = value.to_der_vec().unwrap();
    assert_eq!(v, hex!("30 03 020103"));
    assert_eq!(value.to_ber_vec().unwrap(), v);
    let (_, value2) = OptionalFields::parse_der(Input::from(&v)).unwrap();
    assert_eq!(value, value2);
}

#[test]
fn derive_implicit_field_length() {
    // the total length of the field and its content length can require a different number of
    // length bytes
    for len in [
        0usize, 125, 126, 127, 128, 253, 254, 255, 256, 65533, 65535, 65536,
    ] {
        let data = vec![0x55; len];
        let value = ImplicitField {
            a: OctetString::from(data.as_slice()),
        };
        let v = value.to_der_vec().unwrap();
        let (rem, value2) = ImplicitField::parse_der(Input::from(&v)).unwrap();
        assert!(rem.is_empty(), "content length {}", len);
        assert_eq!(value, value2);
    }
}
