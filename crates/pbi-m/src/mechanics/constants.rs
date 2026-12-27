//! Values recovered from the IL of Power BI Desktop 2.157.1354.0 (managed, IL-only:
//! the native engine finds 0 functions, so each value cites its .NET method token).
//! Evidence: ev_175426db (MashupEngine), ev_fb01b07e (FuzzyMatching), ev_895bd4a4 (Packaging).

// FuzzyJoinOptions::ToFuzzyJoinOptions  MashupEngine 0x06005AF6
pub const FUZZY_THRESHOLD: f64 = 0.8;
pub const FUZZY_IGNORE_CASE: bool = true;
pub const FUZZY_IGNORE_SPACE: bool = true;
// FuzzyLookupEntry::CreateFuzzyLookupBuilder  FuzzyMatching 0x0600029A
pub const EDIT_THRESHOLD: f64 = 0.65;
pub const MAX_EDIT_RULES_PER_TOKEN: usize = 10;
// CustomComparer::.ctor  FuzzyMatching 0x06000262
pub const CONTAINMENT_BIAS: f64 = 0.5;
// CustomComparer::ComputeTransformationPenalty  FuzzyMatching 0x0600026C
pub const STATIC_TRANSFORMATION_PENALTY: f64 = 0.05;
// IdfTokenWeightProvider::GetPreciseWeight  FuzzyMatching 0x06000BBD : max(1, ln(N/df))
pub const MIN_IDF_WEIGHT: f64 = 1.0;

// DynamicJoinAlgorithm+DynamicJoinEnumerable::ShouldJoinHeuristic  MashupEngine 0x0600A7B2
pub const JOIN_SMALL_OTHER: i64 = 100;
pub const JOIN_MEDIUM_OTHER: i64 = 200;
pub const JOIN_MATCH_RATIO: i64 = 50;

// NumberValue::New / TryParseHard  MashupEngine 0x060096CE / 0x06009704
pub const MAX_DOUBLE_SIGNIFICANT_DIGITS: u32 = 15;
pub const MAX_DOUBLE_INT_VALUE: i64 = 4_503_599_627_370_496;

// PackageComponents::Deserialize  Packaging 0x06000018
pub const MASHUP_CONTAINER_VERSION: i32 = 0;
