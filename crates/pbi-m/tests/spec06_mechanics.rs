use pbi_m::mechanics::{constants, fuzzy, join, number};

#[test]
fn number_2_pow_53_plus_1_kept_exact_and_vectors() {
    let n = number::parse_number("9007199254740993");
    assert!(
        matches!(
            &n,
            Some(number::Number::DoubleDecimal(d, f))
                if d.to_string() == "9007199254740993" && *f == 9007199254740992.0
        ),
        "expected DoubleDecimal(9007199254740993, 9007199254740992.0), got {n:?}"
    );

    // 16 significant digits (> 15) -> DoubleDecimal
    let n16 = number::parse_number("9007199254740992");
    assert!(matches!(n16, Some(number::Number::DoubleDecimal(..))));

    // 15 significant digits -> Double
    let n15 = number::parse_number("123456789012345");
    assert!(matches!(n15, Some(number::Number::Double(..))));
}

#[test]
fn rounding_modes_and_decimal_add() {
    let d25 = number::Decimal::parse("2.5").unwrap();
    let d35 = number::Decimal::parse("3.5").unwrap();
    let dm25 = number::Decimal::parse("-2.5").unwrap();

    assert_eq!(d25.round(0, number::RoundingMode::ToEven).to_string(), "2");
    assert_eq!(d35.round(0, number::RoundingMode::ToEven).to_string(), "4");
    assert_eq!(
        d25.round(0, number::RoundingMode::AwayFromZero).to_string(),
        "3"
    );
    assert_eq!(dm25.round(0, number::RoundingMode::Up).to_string(), "-2");
    assert_eq!(dm25.round(0, number::RoundingMode::Down).to_string(), "-3");

    let sum = number::Decimal::add(
        number::Decimal::parse("0.1").unwrap(),
        number::Decimal::parse("0.2").unwrap(),
    )
    .to_string();
    assert_eq!(sum, "0.3");
}

#[test]
fn fuzzy_case_accent_and_threshold_vectors() {
    let reference = ["Apple Inc", "Banana Co", "Cherry Ltd", "Apple Computer"];
    let o = fuzzy::Options {
        ignore_space: false,
        ..Default::default()
    };

    let m = fuzzy::matches("apple inc", &reference, &o);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].0, 0);
    assert!((m[0].1 - 1.0).abs() < 1e-9);

    let m2 = fuzzy::matches("Ápple   Inc", &reference, &o);
    assert_eq!(m2.first().map(|x| x.0), Some(0));

    let m3 = fuzzy::matches("Durian", &reference, &fuzzy::Options::default());
    assert!(m3.is_empty());
}

#[test]
fn six_join_kinds_and_dynamic_heuristic() {
    let l: Vec<join::Row> = vec![vec![Some("1".into())], vec![Some("2".into())], vec![None]];
    let r: Vec<join::Row> = vec![vec![Some("2".into())], vec![Some("3".into())], vec![None]];
    let counts: Vec<usize> = [
        join::JoinKind::Inner,
        join::JoinKind::LeftOuter,
        join::JoinKind::RightOuter,
        join::JoinKind::FullOuter,
        join::JoinKind::LeftAnti,
        join::JoinKind::RightAnti,
    ]
    .iter()
    .map(|k| join::join(&l, &[0], &r, &[0], *k).len())
    .collect();

    assert_eq!(counts, vec![2, 3, 3, 4, 1, 1]);
    assert!(join::should_index(1000, 5, 150));
    assert!(!join::should_index(10, 5, 500));
}

#[test]
fn extracted_constants_sanity() {
    assert!((constants::FUZZY_THRESHOLD - 0.8).abs() < 1e-12);
    assert!((constants::EDIT_THRESHOLD - 0.65).abs() < 1e-12);
    assert!((constants::CONTAINMENT_BIAS - 0.5).abs() < 1e-12);
    assert!((constants::STATIC_TRANSFORMATION_PENALTY - 0.05).abs() < 1e-12);
    assert_eq!(constants::JOIN_SMALL_OTHER, 100);
    assert_eq!(constants::JOIN_MEDIUM_OTHER, 200);
    assert_eq!(constants::JOIN_MATCH_RATIO, 50);
    assert_eq!(constants::MAX_DOUBLE_SIGNIFICANT_DIGITS, 15);
    assert_eq!(constants::MASHUP_CONTAINER_VERSION, 0);
}
