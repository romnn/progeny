//! The differential harness: both renderings of one contract, asserted equivalent.
//!
//! `derived` and `hand` are the *same* document generated twice, once with `serde-impl =
//! "derive-always"` and once with `"hand-written-where-eligible"`. Every assertion below is a
//! property the hand-written path has to share with the derive, and each one is a behaviour the
//! predecessor got wrong at least once.
//!
//! Comparison is on the wire, not on the values: the two modules define different Rust types, so
//! "equivalent" means "the same bytes come out and the same bytes go in", which is the only
//! definition that matters to a caller.

use color_eyre::eyre::{self, OptionExt as _, bail};
use differential::{derived, hand};

/// Deserialize a payload through both renderings and compare what came out.
fn both(payload: &str) -> eyre::Result<Result<(String, String), (String, String)>> {
    let left = serde_json::from_str::<derived::types::Spike>(payload)
        .and_then(|value| serde_json::to_string(&value));
    let right = serde_json::from_str::<hand::types::Spike>(payload)
        .and_then(|value| serde_json::to_string(&value));
    Ok(match (left, right) {
        (Ok(left), Ok(right)) => Ok((left, right)),
        (Err(left), Err(right)) => Err((left.to_string(), right.to_string())),
        (Ok(left), Err(right)) => bail!(
            "the derive accepted {payload} and produced {left}; the hand-written impl refused it: \
             {right}"
        ),
        (Err(left), Ok(right)) => bail!(
            "the derive refused {payload} with {left}; the hand-written impl accepted it and \
             produced {right}"
        ),
    })
}

/// Assert that both renderings accept a payload and write the same bytes back.
fn agree(payload: &str) -> eyre::Result<()> {
    match both(payload)? {
        Ok((left, right)) => assert_eq!(left, right, "re-serializing {payload} disagreed"),
        Err((left, right)) => bail!("both refused {payload}: {left} / {right}"),
    }
    Ok(())
}

/// Assert that both renderings refuse a payload with the same message, byte for byte.
fn refuse(payload: &str) -> eyre::Result<()> {
    match both(payload)? {
        Ok((left, _)) => bail!("both accepted {payload} and produced {left}"),
        Err((left, right)) => assert_eq!(left, right, "the messages for {payload} disagreed"),
    }
    Ok(())
}

/// Assert that both renderings refuse a payload with the same message, and that both say *where* —
/// but not necessarily at the same offset.
///
/// **The one reviewed exception to byte-identical errors.** An error raised while replaying a
/// buffered member cannot name that member's offset in the input, because the format has already
/// read past it: the derive reports the offset of the offending value, the buffered implementation
/// reports the end of the object that held it. The sentence is identical, the offset is not, and no
/// amount of care in the implementation can recover it — buffering is what loses it. serde's own
/// internally-tagged and untagged deserialization has the same property for the same reason.
fn refuse_modulo_offset(payload: &str) -> eyre::Result<()> {
    match both(payload)? {
        Ok((left, _)) => bail!("both accepted {payload} and produced {left}"),
        Err((left, right)) => {
            assert_eq!(
                message(&left),
                message(&right),
                "the messages for {payload} disagreed"
            );
            // Both still have to say where, or the exception would be hiding a lost position.
            assert!(left.contains(" at line "), "{left}");
            assert!(right.contains(" at line "), "{right}");
        }
    }
    Ok(())
}

/// An error message without its trailing offset.
fn message(error: &str) -> &str {
    match error.find(" at line ") {
        Some(at) => error.split_at(at).0,
        None => error,
    }
}

#[test_util::test]
fn a_complete_payload_round_trips_identically() {
    agree(r#"{"required":"a","optional":1,"wireName":true,"limit":5,"state":"done"}"#)?;
}

#[test_util::test]
fn an_absent_optional_member_is_accepted_by_both() {
    // A bare `Option<T>` accepts a missing key with no `default` attribute. Getting this wrong
    // rejects valid responses, which is the expensive direction.
    agree(r#"{"required":"a"}"#)?;
}

#[test_util::test]
fn an_explicit_null_and_an_absent_member_are_treated_alike_by_both() {
    agree(r#"{"required":"a","optional":null}"#)?;
    agree(r#"{"required":"a","wireName":null}"#)?;
}

#[test_util::test]
fn preserved_presence_distinguishes_omit_null_and_value_on_the_wire() {
    let (omitted_left, omitted_right) = both(r#"{"required":"a"}"#)?
        .map_err(|(left, right)| eyre::eyre!("both refused omission: {left} / {right}"))?;
    assert_eq!(omitted_left, omitted_right);
    assert!(!omitted_left.contains(r#""clearable""#), "{omitted_left}");

    let (null_left, null_right) = both(r#"{"required":"a","clearable":null}"#)?
        .map_err(|(left, right)| eyre::eyre!("both refused null: {left} / {right}"))?;
    assert_eq!(null_left, null_right);
    assert!(null_left.contains(r#""clearable":null"#), "{null_left}");

    let (value_left, value_right) = both(r#"{"required":"a","clearable":"set"}"#)?
        .map_err(|(left, right)| eyre::eyre!("both refused a value: {left} / {right}"))?;
    assert_eq!(value_left, value_right);
    assert!(value_left.contains(r#""clearable":"set""#), "{value_left}");
}

#[test_util::test]
fn a_declared_default_is_applied_by_neither() {
    let (left, right) = both(r#"{"required":"a"}"#)?
        .map_err(|(left, right)| eyre::eyre!("both refused it: {left} / {right}"))?;
    assert_eq!(left, right);
    // OpenAPI's `default` says what the *server* assumes when a member is absent. Filling it in on
    // the way in means writing it on the way out, which turns "the caller said nothing" into "the
    // caller said 20" — a different request, sent silently. Both renderings decline, and the value
    // is stated in the member's documentation instead.
    assert!(!left.contains(r#""limit""#), "{left}");
    assert!(!right.contains(r#""limit""#), "{right}");
}

#[test_util::test]
fn a_member_written_under_its_wire_name_is_read_by_both() {
    let (left, right) = both(r#"{"required":"a","wireName":false}"#)?
        .map_err(|(left, right)| eyre::eyre!("both refused it: {left} / {right}"))?;
    assert_eq!(left, right);
    assert!(left.contains(r#""wireName":false"#), "{left}");
}

#[test_util::test]
fn an_undeclared_member_is_ignored_by_both() {
    agree(r#"{"required":"a","surprise":{"deep":[1,2]}}"#)?;
}

#[test_util::test]
fn a_missing_required_member_is_refused_the_same_way() {
    refuse(r#"{"optional":1}"#)?;
}

#[test_util::test]
fn a_member_of_the_wrong_type_is_refused_the_same_way() {
    refuse_modulo_offset(r#"{"required":7}"#)?;
    refuse_modulo_offset(r#"{"required":"a","optional":"seven"}"#)?;
    // A string the enum does not list is *accepted* by both — every enum is open — so the wrong
    // type for it is a number.
    refuse_modulo_offset(r#"{"required":"a","state":5}"#)?;
}

#[test_util::test]
fn a_payload_that_is_not_an_object_is_refused_the_same_way() {
    refuse("[]")?;
    refuse(r#""a string""#)?;
    refuse("7")?;
}

#[test_util::test]
fn a_duplicate_member_is_refused_the_same_way() {
    // Constructed as raw text on purpose: a `serde_json::Value` cannot hold two members with one
    // name, so a harness that went through `Value` would lose exactly the case being tested.
    refuse(r#"{"required":"a","required":"b"}"#)?;
    refuse(r#"{"required":"a","optional":1,"optional":2}"#)?;
}

#[test_util::test]
fn an_undeclared_member_is_refused_the_same_way_when_the_schema_says_so() {
    let payload = r#"{"required":"a","surprise":1}"#;
    let left = serde_json::from_str::<derived::types::Closed>(payload)
        .err()
        .ok_or_eyre("the derive should refuse it")?
        .to_string();
    let right = serde_json::from_str::<hand::types::Closed>(payload)
        .err()
        .ok_or_eyre("the hand-written impl should refuse it")?
        .to_string();
    assert_eq!(left, right);
}

/// The fixed-arity trailing-element bug class, which only the buffered path can have.
///
/// The tuple's own implementation is derived on both sides — the eligibility function rules tuples
/// to the derive — so what differs is what surrounds it. In derive mode `serde_json` reads the
/// array itself and notices the leftovers. In hand-written mode the struct **buffers** the member
/// and replays it, which makes progeny the format: a replay that stops at the arity it was asked
/// for and never looks again drops the rest in silence. It did exactly that until this test, and
/// the fix is `SeqDeserializer::end()` after `visit_seq`.
#[test_util::test]
fn a_fixed_arity_member_given_too_many_elements_is_refused_by_both() {
    agree(r#"{"required":"a","pair":[1,2]}"#)?;
    both(r#"{"required":"a","pair":[1,2,3]}"#)?
        .err()
        .ok_or_eyre("a third element must not be accepted by either")?;
    both(r#"{"required":"a","pair":[1]}"#)?
        .err()
        .ok_or_eyre("a short pair must not be accepted either")?;
}

/// A struct with no members, which is a shape three corpus documents declare.
///
/// The interesting part is that it *compiles*: every binding in the generated impls has nothing to
/// do, and each one warned — an unused `buffer`, a `mut` on a count nothing increments, a `mut` on
/// a state nothing writes to. Warnings are errors in a consumer's build about code they did not
/// write, so this belongs in the fast gate rather than only in the tier that compiles eight
/// documents.
#[test_util::test]
fn a_struct_with_no_members_round_trips_through_both() {
    let left = serde_json::from_str::<derived::types::Empty>("{}")
        .and_then(|value| serde_json::to_string(&value))?;
    let right = serde_json::from_str::<hand::types::Empty>("{}")
        .and_then(|value| serde_json::to_string(&value))?;
    assert_eq!(left, right);
}

#[test_util::test]
fn a_fieldless_enum_reads_and_writes_the_same_bytes() {
    for payload in [r#""in-progress""#, r#""done""#, r#""unknown""#] {
        let left = serde_json::from_str::<derived::types::State>(payload)
            .and_then(|value| serde_json::to_string(&value))?;
        let right = serde_json::from_str::<hand::types::State>(payload)
            .and_then(|value| serde_json::to_string(&value))?;
        assert_eq!(left, right);
        assert_eq!(left, payload);
    }
}

/// Every string enum is open: a value the description does not list lands in the fallback
/// variant, keeps its bytes, and writes back exactly as it arrived — under both strategies,
/// because the string enum takes the one hand-written path under both.
#[test_util::test]
fn an_unknown_variant_is_kept_the_same_way() {
    let payload = r#""nonsense""#;
    let left = serde_json::from_str::<derived::types::State>(payload)?;
    let right = serde_json::from_str::<hand::types::State>(payload)?;
    assert!(matches!(left, derived::types::State::Unknown(ref raw) if raw == "nonsense"));
    assert!(matches!(right, hand::types::State::Unknown(ref raw) if raw == "nonsense"));
    assert_eq!(left.as_str(), "nonsense");
    assert_eq!(serde_json::to_string(&left)?, payload);
    assert_eq!(serde_json::to_string(&right)?, payload);
}

/// A declared `unknown` is a declared value, not the fallback, under both strategies.
#[test_util::test]
fn a_declared_unknown_value_is_not_the_fallback() {
    let payload = r#""unknown""#;
    let left = serde_json::from_str::<derived::types::State>(payload)?;
    let right = serde_json::from_str::<hand::types::State>(payload)?;
    assert!(matches!(left, derived::types::State::Unknown_));
    assert!(matches!(right, hand::types::State::Unknown_));
}

/// The read form under both strategies: the same value out of a drifted payload, the same
/// report, and the same bytes written back.
#[test_util::test]
fn the_read_form_decodes_and_reports_the_same_way() {
    let payload = r#"{"optional":"seven","clearable":null,"state":"paused","undeclared":[1]}"#;
    let left = derived::types::Decoded::<derived::types::read::Spike>::from_json(payload)?;
    let right = hand::types::Decoded::<hand::types::read::Spike>::from_json(payload)?;
    assert_eq!(
        left.degradations.to_string(),
        right.degradations.to_string()
    );
    // Decoded on its own, a read form keys its report at its own site under both strategies.
    assert_eq!(left.degradations.root(), derived::types::read::Spike::SITE);
    assert_eq!(right.degradations.root(), hand::types::read::Spike::SITE);
    // A required member absent, a member of the wrong type, an unlisted enum value, and an
    // undeclared member: four sites, four entries.
    assert_eq!(left.degradations.len(), 4, "{}", left.degradations);
    assert_eq!(left.value.required, None);
    assert_eq!(left.value.optional, None);
    assert_eq!(right.value.optional, None);
    assert!(matches!(
        left.value.state,
        Some(derived::types::State::Unknown(ref raw)) if raw == "paused"
    ));
    assert_eq!(
        serde_json::to_string(&left.value)?,
        serde_json::to_string(&right.value)?
    );
    assert_eq!(
        serde_json::to_string(&right.value)?,
        r#"{"clearable":null,"state":"paused","undeclared":[1]}"#
    );
}

/// Payloads generated from the contract itself: every subset of the optional members, with each
/// member present, absent and null.
///
/// The contract knows every member, its presence and its type, so the generator falls out of it —
/// which is the cheap version of the property-based layer, and it is what turns "the cases I thought
/// of" into "every combination of them".
#[test_util::test]
fn every_combination_of_presence_agrees() {
    const MEMBERS: [(&str, [&str; 2]); 5] = [
        ("optional", ["1", "null"]),
        ("clearable", [r#""set""#, "null"]),
        ("wireName", ["true", "null"]),
        ("limit", ["7", "null"]),
        ("state", [r#""done""#, "null"]),
    ];
    // Three states per member — present, present-and-null, absent — over five members.
    for mask in 0..3_u32.pow(5) {
        let mut members = vec![r#""required":"a""#.to_owned()];
        let mut divisor = 1;
        for (name, values) in MEMBERS {
            let state = (mask / divisor) % 3;
            divisor *= 3;
            match state {
                0 => members.push(format!(r#""{name}":{}"#, values[0])),
                1 => members.push(format!(r#""{name}":{}"#, values[1])),
                _ => {}
            }
        }
        let payload = format!("{{{}}}", members.join(","));
        match both(&payload)? {
            Ok((left, right)) => assert_eq!(left, right, "re-serializing {payload} disagreed"),
            Err((left, right)) => assert_eq!(
                message(&left),
                message(&right),
                "the messages for {payload} disagreed"
            ),
        }
    }
}

/// Read a tool through both renderings and write it back, refusing a payload either refuses.
fn tool(payload: &str) -> eyre::Result<(derived::types::Tool, String, String)> {
    let left = serde_json::from_str::<derived::types::Tool>(payload)?;
    let right = serde_json::from_str::<hand::types::Tool>(payload)?;
    let written = serde_json::to_string(&left)?;
    assert_eq!(written, serde_json::to_string(&right)?, "{payload}");
    Ok((left, written, payload.to_owned()))
}

/// A union whose branches name themselves picks the branch every spelling, a missing tag and a
/// `null` one name, and writes the tag back the way the payload had it.
#[test_util::test]
fn a_self_naming_union_reads_every_way_a_branch_is_named_and_keeps_it() {
    use derived::types::Tool;

    // A missing tag is the custom tool, and it stays missing.
    let (read, written, payload) = tool(r#"{"name":"mine"}"#)?;
    assert!(matches!(read, Tool::Custom(_)), "{read:?}");
    assert_eq!(written, payload);
    // A `null` tag is the nullish tool, and it stays `null`.
    let (read, written, payload) = tool(r#"{"name":"mine","type":null}"#)?;
    assert!(matches!(read, Tool::Nullish(_)), "{read:?}");
    assert_eq!(written, payload);
    // Both spellings of the search tool read as it, and each is written back as it was.
    for spelling in ["search_v2", "search"] {
        let (read, written, payload) = tool(&format!(r#"{{"name":"web","type":"{spelling}"}}"#))?;
        assert!(matches!(read, Tool::SearchV2(_)), "{read:?}");
        assert_eq!(written, payload);
    }
    // A tool named once is read and written as before.
    let (read, written, _) = tool(r#"{"name":"sh","type":"bash"}"#)?;
    assert!(matches!(read, Tool::Bash(_)), "{read:?}");
    assert!(written.contains(r#""type":"bash""#), "{written}");
    // A tag of another kind, or one no branch lists, is kept whole in the open arm.
    for payload in [r#"{"name":"x","type":7}"#, r#"{"name":"x","type":"other"}"#] {
        let (read, written, payload) = tool(payload)?;
        assert!(matches!(read, Tool::Unknown(_)), "{read:?}");
        assert_eq!(written, payload);
    }
}

/// A hand-built value whose own tag names another branch is written with its branch's name, so
/// it reads back as the branch it was built as.
#[test_util::test]
fn a_self_naming_union_writes_the_branch_a_value_was_built_as() {
    let search = derived::types::SearchTool {
        name: "web".to_owned(),
        type_: derived::types::SearchToolType::Unknown("bash".to_owned()),
    };
    let written = serde_json::to_string(&derived::types::Tool::SearchV2(Box::new(search)))?;
    assert!(written.contains(r#""type":"search_v2""#), "{written}");
    let custom = hand::types::CustomTool {
        name: "mine".to_owned(),
        type_: Some(hand::types::CustomToolType::Unknown("bash".to_owned())),
    };
    let written = serde_json::to_string(&hand::types::Tool::Custom(Box::new(custom)))?;
    assert!(written.contains(r#""type":"custom""#), "{written}");
}

/// The read form routes and writes the same way under both strategies.
#[test_util::test]
fn a_self_naming_union_read_form_routes_the_same_way() {
    for payload in [
        r#"{"name":"mine"}"#,
        r#"{"name":"mine","type":null}"#,
        r#"{"name":"web","type":"search"}"#,
    ] {
        let left = derived::types::Decoded::<derived::types::read::Tool>::from_json(payload)?;
        let right = hand::types::Decoded::<hand::types::read::Tool>::from_json(payload)?;
        assert!(
            left.degradations.is_empty(),
            "{payload}: {}",
            left.degradations
        );
        assert_eq!(serde_json::to_string(&left.value)?, payload);
        assert_eq!(serde_json::to_string(&right.value)?, payload);
    }
}

/// A member and an enum value named by edition 2024's reserved `gen` compile and round-trip.
#[test_util::test]
fn a_name_edition_2024_reserves_is_escaped_and_round_trips() {
    let payload = r#"{"gen":"x","kind":"gen"}"#;
    let left = serde_json::from_str::<derived::types::Keywords>(payload)?;
    let right = serde_json::from_str::<hand::types::Keywords>(payload)?;
    assert_eq!(serde_json::to_string(&left)?, payload);
    assert_eq!(serde_json::to_string(&right)?, payload);
}

/// Read `payload` as `T` and `U`, the two renderings of one type, and write both back.
fn round_trip<T, U>(payload: &str) -> eyre::Result<(String, String)>
where
    T: serde::de::DeserializeOwned + serde::Serialize,
    U: serde::de::DeserializeOwned + serde::Serialize,
{
    let left = serde_json::to_string(&serde_json::from_str::<T>(payload)?)?;
    let right = serde_json::to_string(&serde_json::from_str::<U>(payload)?)?;
    Ok((left, right))
}

/// Members beside a union read into the struct and the union beside it, and are written back
/// among each other, the same bytes under both strategies.
#[test_util::test]
fn members_beside_a_union_round_trip_through_the_flattened_union() {
    for payload in [
        r#"{"type":"image","url":"https://x","detail":"high"}"#,
        r#"{"fileId":"f1","type":"image"}"#,
    ] {
        let (left, right) =
            round_trip::<derived::types::ImageUserInput, hand::types::ImageUserInput>(payload)?;
        assert_eq!(left, right, "{payload}");
        // The same members come back, in the order the struct writes them.
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&left)?,
            serde_json::from_str::<serde_json::Value>(payload)?,
            "{payload}"
        );
    }
    // The union holds what the struct's own members left.
    let image = serde_json::from_str::<hand::types::ImageUserInput>(
        r#"{"type":"image","url":"u","detail":"high"}"#,
    )?;
    assert_eq!(image.detail.as_deref(), Some("high"));
    assert!(matches!(
        image.variant,
        hand::types::ImageUserInputVariant::Url(ref url) if url.as_str() == "u"
    ));

    // Closed branches decided by shape see only the members the struct leaves them.
    for payload in [
        r#"{"label":"home","lat":1.5,"lon":2.5}"#,
        r#"{"street":"Main","city":"X"}"#,
    ] {
        let (left, right) = round_trip::<derived::types::Located, hand::types::Located>(payload)?;
        assert_eq!(left, right, "{payload}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&left)?,
            serde_json::from_str::<serde_json::Value>(payload)?,
            "{payload}"
        );
    }
    let located = serde_json::from_str::<hand::types::Located>(r#"{"street":"Main","city":"X"}"#)?;
    assert_eq!(located.label, None);
    assert!(!matches!(
        located.variant,
        hand::types::LocatedVariant::Unknown(_)
    ));
}

/// A union whose branches name themselves reads each payload by its tag, the branch with a union
/// flattened beside its members included, and writes the same members back under both
/// strategies.
#[test_util::test]
fn a_self_naming_union_reads_a_branch_with_a_flattened_union_by_its_tag() {
    for payload in [
        r#"{"type":"text","text":"hi"}"#,
        r#"{"type":"image","uri":"https://x","detail":"high"}"#,
        r#"{"type":"image","blob":"f1"}"#,
        r#"{"type":"localAudio","path":"/a.wav"}"#,
    ] {
        let (left, right) =
            round_trip::<derived::types::UserInput, hand::types::UserInput>(payload)?;
        assert_eq!(left, right, "{payload}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&left)?,
            serde_json::from_str::<serde_json::Value>(payload)?,
            "{payload}"
        );
    }
    // The tag decides the branch, so a payload no earlier branch could hold is never mistaken
    // for the image.
    let audio =
        serde_json::from_str::<hand::types::UserInput>(r#"{"type":"localAudio","path":"/a.wav"}"#)?;
    assert!(matches!(audio, hand::types::UserInput::LocalAudio(_)));
    let image = serde_json::from_str::<hand::types::UserInput>(
        r#"{"type":"image","uri":"u","detail":"high"}"#,
    )?;
    let hand::types::UserInput::Image(image) = image else {
        bail!("the image payload is not the image variant");
    };
    assert_eq!(image.detail.as_deref(), Some("high"));
}

/// A union matched by shape reads each payload into the branch it fits, whether the branches
/// differ one level down or a closed earlier branch reads what it accepts whole, the same way
/// under both strategies.
#[test_util::test]
fn a_union_matched_by_shape_reads_each_payload_into_its_branch() {
    for payload in [
        r#"{"items":{"enum":["a"]}}"#,
        r#"{"items":{"anyOf":["a"]}}"#,
    ] {
        let (left, right) =
            round_trip::<derived::types::MultiSelect, hand::types::MultiSelect>(payload)?;
        assert_eq!((left.as_str(), right.as_str()), (payload, payload));
    }
    let titled = serde_json::from_str::<hand::types::MultiSelect>(r#"{"items":{"anyOf":["a"]}}"#)?;
    assert!(matches!(
        titled,
        hand::types::MultiSelect::TitledMultiSelect(_)
    ));

    for payload in [r#"{"enum":["a"]}"#, r#"{"enum":["a"],"enumNames":["A"]}"#] {
        let (left, right) =
            round_trip::<derived::types::EnumSchema, hand::types::EnumSchema>(payload)?;
        assert_eq!((left.as_str(), right.as_str()), (payload, payload));
    }
    // The member the earlier branch does not declare makes it refuse, so the later one reads it.
    let legacy =
        serde_json::from_str::<hand::types::EnumSchema>(r#"{"enum":["a"],"enumNames":["A"]}"#)?;
    assert!(matches!(legacy, hand::types::EnumSchema::LegacyEnum(_)));
    let untitled = serde_json::from_str::<hand::types::EnumSchema>(r#"{"enum":["a"]}"#)?;
    assert!(matches!(untitled, hand::types::EnumSchema::UntitledEnum(_)));
}

/// A struct reads an object and nothing else, so a list reaches the list branch after it, and
/// both renderings write each payload back as it came.
#[test_util::test]
fn a_list_reaches_the_list_branch_after_an_object_one() {
    for payload in [r#"["Ada"]"#, r#"{"name":"Ada"}"#] {
        let derived = serde_json::from_str::<derived::types::Either>(payload)?;
        let hand = serde_json::from_str::<hand::types::Either>(payload)?;
        assert_eq!(serde_json::to_string(&derived)?, payload);
        assert_eq!(serde_json::to_string(&hand)?, payload);
    }
}

/// A union of itself and `null` reads `null` and refuses every other value, the same way under
/// both strategies, strictly and through the read form of the struct holding it.
/// A decoder handing a value back to the type it came from would recurse until the stack
/// overflowed, which aborts this whole test binary rather than failing one test.
#[test_util::test]
fn a_union_of_itself_and_null_refuses_other_values_instead_of_recursing() {
    // Strict decoding
    serde_json::from_str::<derived::types::Maybe>("null")?;
    serde_json::from_str::<hand::types::Maybe>("null")?;
    for payload in ["1", "{}", "[null]"] {
        assert!(
            serde_json::from_str::<derived::types::Maybe>(payload).is_err(),
            "{payload}"
        );
        assert!(
            serde_json::from_str::<hand::types::Maybe>(payload).is_err(),
            "{payload}"
        );
    }
    for payload in [
        r#"{"a":1,"b":null,"c":null,"label":"x"}"#,
        r#"{"a":null,"b":{"a":1},"c":null,"label":"x"}"#,
    ] {
        assert!(
            serde_json::from_str::<derived::types::MaybeHolder>(payload).is_err(),
            "{payload}"
        );
        assert!(
            serde_json::from_str::<hand::types::MaybeHolder>(payload).is_err(),
            "{payload}"
        );
    }

    // Lenient decoding: the type alone refuses, and the read form tolerates the member as absent
    assert!(derived::types::Decoded::<derived::types::Maybe>::from_json("1").is_err());
    assert!(hand::types::Decoded::<hand::types::Maybe>::from_json("1").is_err());
    let payload = r#"{"a":1,"b":null,"c":null,"label":"x"}"#;
    let left = derived::types::Decoded::<derived::types::read::MaybeHolder>::from_json(payload)?;
    let right = hand::types::Decoded::<hand::types::read::MaybeHolder>::from_json(payload)?;
    assert!(left.value.a.is_none() && right.value.a.is_none());
    assert!(!left.degradations.is_empty(), "{}", left.degradations);
    assert!(!right.degradations.is_empty(), "{}", right.degradations);
}

/// A required member typed by the union of itself and `null`, directly or through an alias,
/// holds `null` as a value: both renderings write it back strictly, and the read form, which
/// the required string gives the holder, reads it without reporting it and writes it back too.
/// So does one typed by an alias of a nullable list of itself, which is a newtype once its
/// recursion is promoted, and which holds its lists through every rendering as well.
#[test_util::test]
fn a_null_in_a_required_member_typed_through_an_alias_round_trips() {
    for payload in [
        r#"{"a":null,"b":null,"c":null,"label":"x"}"#,
        r#"{"a":null,"b":null,"c":[null,[[]]],"label":"x"}"#,
    ] {
        let (left, right) =
            round_trip::<derived::types::MaybeHolder, hand::types::MaybeHolder>(payload)?;
        assert_eq!((left.as_str(), right.as_str()), (payload, payload));

        let left =
            derived::types::Decoded::<derived::types::read::MaybeHolder>::from_json(payload)?;
        let right = hand::types::Decoded::<hand::types::read::MaybeHolder>::from_json(payload)?;
        assert!(left.degradations.is_empty(), "{}", left.degradations);
        assert!(right.degradations.is_empty(), "{}", right.degradations);
        assert_eq!(serde_json::to_string(&left.value)?, payload);
        assert_eq!(serde_json::to_string(&right.value)?, payload);
    }
    // The holder is twinned, so its read form is a type of its own rather than a re-export.
    let _: derived::types::read::MaybeHolder = derived::types::MaybeHolder {
        a: None,
        b: None,
        c: None,
        label: "x".to_owned(),
    }
    .into();
}

/// A base listing its one subtype, tagged, reads a payload into that subtype by its tag, and
/// writes it back with the tag first and the subtype's members after it, under both strategies.
/// A tag the family does not list is kept whole, and a payload without one is refused.
#[test_util::test]
fn a_family_of_one_round_trips_through_its_tag() {
    let payload = r#"{"type":"OTEL","endpoint":"https://x","logTypes":["EVENTS"]}"#;
    let (left, right) = round_trip::<derived::types::LogExport, hand::types::LogExport>(payload)?;
    assert_eq!((left.as_str(), right.as_str()), (payload, payload));
    // The subtype holds the base's members and its own, the consumed tag aside.
    let derived::types::LogExport::Otel(read) = serde_json::from_str(payload)? else {
        bail!("the tag names the one subtype");
    };
    assert_eq!(read.endpoint, "https://x");
    assert_eq!(read.log_types, ["EVENTS"]);

    // A tag the family does not list, written back as the JSON it was read as
    let other = r#"{"endpoint":"https://x","type":"KAFKA"}"#;
    let (left, right) = round_trip::<derived::types::LogExport, hand::types::LogExport>(other)?;
    assert_eq!((left.as_str(), right.as_str()), (other, other));
    assert!(matches!(
        serde_json::from_str::<hand::types::LogExport>(other)?,
        hand::types::LogExport::Unknown(_)
    ));

    // The read form reads the response the same way, and has nothing to report about it.
    let left = derived::types::Decoded::<derived::types::read::LogExport>::from_json(payload)?;
    let right = hand::types::Decoded::<hand::types::read::LogExport>::from_json(payload)?;
    assert!(left.degradations.is_empty(), "{}", left.degradations);
    assert!(right.degradations.is_empty(), "{}", right.degradations);
    assert_eq!(serde_json::to_string(&left.value)?, payload);
    assert_eq!(serde_json::to_string(&right.value)?, payload);
}

/// A subtype a response also carries on its own keeps its tag, and the family carries it: the
/// union reads the tag, hands the whole payload to the subtype, and writes the tag first and the
/// subtype's members after it.
#[test_util::test]
fn a_family_of_one_whose_subtype_is_used_directly_carries_its_tag() {
    let payload = r#"{"kind":"email","address":"a@b","label":"work"}"#;
    let (left, right) = round_trip::<derived::types::Channel, hand::types::Channel>(payload)?;
    assert_eq!((left.as_str(), right.as_str()), (payload, payload));
    let derived::types::Channel::Email(read) = serde_json::from_str(payload)? else {
        bail!("the tag names the one subtype");
    };
    assert_eq!(read.kind, "email");
    // The subtype on its own is the same struct, tag included, in the order it declares them.
    let alone = r#"{"address":"a@b","kind":"email","label":"work"}"#;
    let (left, right) =
        round_trip::<derived::types::EmailChannel, hand::types::EmailChannel>(alone)?;
    assert_eq!((left.as_str(), right.as_str()), (alone, alone));
}

/// A union beside members whose branch is itself members beside a union reads both levels and
/// writes the same members back, the same bytes under both strategies.
#[test_util::test]
fn a_flattened_union_round_trips_through_a_branch_that_flattens_its_own() {
    for payload in [
        r#"{"type":"image","fileId":"f","startedAtMs":1}"#,
        r#"{"type":"image","result":"r"}"#,
        r#"{"type":"text","text":"t"}"#,
    ] {
        let (left, right) =
            round_trip::<derived::types::ThreadItem, hand::types::ThreadItem>(payload)?;
        assert_eq!(left, right, "{payload}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&left)?,
            serde_json::from_str::<serde_json::Value>(payload)?,
            "{payload}"
        );
    }
    // Both levels are typed: the image is its variant, and its file id the inner union's.
    let item = serde_json::from_str::<hand::types::ThreadItem>(
        r#"{"type":"image","fileId":"f","startedAtMs":1}"#,
    )?;
    let hand::types::ThreadItemVariant::Image(image) = item.variant else {
        bail!("the image payload is not the image variant");
    };
    assert!(matches!(
        image.variant,
        hand::types::ImageThreadItemVariant::FileId(ref id) if id.as_str() == "f"
    ));
}

/// Read a payload through the read forms of one type under both strategies, and write both back,
/// with whether both read it without a report.
///
/// A macro because the trait a read form decodes through is in a module the two renderings do
/// not name alike.
macro_rules! read_back {
    ($left:ty, $right:ty, $payload:expr) => {{
        let payload: &str = $payload;
        let left = derived::types::Decoded::<$left>::from_json(payload)?;
        let right = hand::types::Decoded::<$right>::from_json(payload)?;
        let clean = left.degradations.is_empty() && right.degradations.is_empty();
        (
            serde_json::to_string(&left.value)?,
            serde_json::to_string(&right.value)?,
            clean,
        )
    }};
}

/// A string beside objects that name themselves in `provider` reads a string as the string branch
/// and an object as the branch its tag names, and writes each back as it came, under both
/// strategies and in the read form.
/// The objects are only this union's, so they keep the tag and the union carries it.
#[test_util::test]
fn a_string_beside_tagged_objects_reads_each_by_its_kind_and_then_its_tag() {
    use derived::types::Detection;

    let read = |payload: &str| serde_json::from_str::<Detection>(payload);
    // The string is the string branch, and each object the branch its tag names, although the
    // Google branch would read the Vapi payload by shape.
    assert!(matches!(read(r#""off""#)?, Detection::Detection0(_)));
    assert!(matches!(
        read(r#"{"provider":"google"}"#)?,
        Detection::Google(_)
    ));
    assert!(matches!(
        read(r#"{"model":"m","provider":"vapi"}"#)?,
        Detection::Vapi(_)
    ));
    // An unlisted tag, an object without one and a value of another kind are kept whole.
    for payload in [r#"{"provider":"other"}"#, r#"{"model":"m"}"#, "7", "[]"] {
        assert!(matches!(read(payload)?, Detection::Unknown(_)), "{payload}");
    }
    // The tag stays on the object type, which writes it where the payload had it.
    let google = derived::types::GoogleDetection {
        model: None,
        provider: derived::types::GoogleDetectionProvider::Google,
    };
    assert_eq!(
        serde_json::to_string(&Detection::Google(Box::new(google)))?,
        r#"{"provider":"google"}"#
    );

    // Every payload comes back as it went in, the tag written first, and the read form reports
    // only the ones the description does not list.
    for (payload, listed) in [
        (r#""off""#, true),
        (r#"{"provider":"google","model":"m"}"#, true),
        (r#"{"provider":"vapi"}"#, true),
        (r#""on""#, false),
        (r#"{"provider":"other"}"#, false),
        ("7", false),
    ] {
        let (left, right) =
            round_trip::<derived::types::Detection, hand::types::Detection>(payload)?;
        assert_eq!((left.as_str(), right.as_str()), (payload, payload));
        let (left, right, clean) = read_back!(
            derived::types::read::Detection,
            hand::types::read::Detection,
            payload
        );
        assert_eq!((left.as_str(), right.as_str()), (payload, payload));
        assert_eq!(clean, listed, "{payload}");
    }
}

/// Read an optional-only struct's read form out of a payload with an undeclared member, under one
/// strategy, and check what it keeps: the member captured in `extra`, reported at the type's own
/// site, and written back; and a standalone `Deserialize` that reads a mistyped member as absent.
///
/// A macro because the two renderings' types are only named alike up to their module.
macro_rules! keeps_undeclared {
    ($rendering:ident, $note:ident) => {{
        use $rendering::types::{Decoded, DegradationKind, read};

        let payload = r#"{"text":"t","color":"red"}"#;
        let decoded = Decoded::<read::$note>::from_json(payload)?;
        assert_eq!(
            decoded.value.extra.get("color"),
            Some(&serde_json::json!("red"))
        );
        let reported: Vec<(DegradationKind, Vec<String>)> = decoded
            .degradations
            .iter()
            .map(|entry| (entry.kind, entry.samples.to_vec()))
            .collect();
        assert_eq!(
            reported,
            [(DegradationKind::UndeclaredMember, vec!["color".to_owned()])]
        );
        assert!(decoded.degradations.touches(read::$note::SITE));
        assert_eq!(serde_json::to_string(&decoded.value)?, payload);

        let mistyped: read::$note = serde_json::from_value(serde_json::json!({"text": 5}))?;
        assert_eq!(mistyped.text, None);
        assert!(mistyped.extra.is_empty());
    }};
}

/// An optional-only struct's read form is the same whichever directions reach it: `Note`, which
/// only a response yields, and `SharedNote`, which a request sends too, both keep and report an
/// undeclared member and tolerate a mistyped one.
/// The request's strict `SharedNote` stays strict: it writes no capture map, refuses the mistyped
/// member, and converts into a read form with nothing captured.
#[test_util::test]
fn a_read_form_keeps_undeclared_members_whichever_directions_reach_it() {
    keeps_undeclared!(derived, Note);
    keeps_undeclared!(hand, Note);
    keeps_undeclared!(derived, SharedNote);
    keeps_undeclared!(hand, SharedNote);

    let left = derived::types::SharedNote {
        text: Some("t".to_owned()),
    };
    let right = hand::types::SharedNote {
        text: Some("t".to_owned()),
    };
    assert_eq!(serde_json::to_string(&left)?, r#"{"text":"t"}"#);
    assert_eq!(serde_json::to_string(&right)?, r#"{"text":"t"}"#);
    assert!(serde_json::from_str::<derived::types::SharedNote>(r#"{"text":5}"#).is_err());
    assert!(serde_json::from_str::<hand::types::SharedNote>(r#"{"text":5}"#).is_err());
    let left: derived::types::read::SharedNote = left.into();
    let right: hand::types::read::SharedNote = right.into();
    assert!(left.extra.is_empty() && right.extra.is_empty());
}

/// A named list that differs from its read form only through the struct it lists names that
/// struct's read form, so each element keeps what the description does not declare.
#[test_util::test]
fn a_list_of_a_twinned_struct_names_its_read_form() {
    let payload = r#"{"notes":[{"text":"a","pinned":true}]}"#;
    let (left, right, clean) = read_back!(
        derived::types::read::NoteBoard,
        hand::types::read::NoteBoard,
        payload
    );
    assert_eq!((left.as_str(), right.as_str()), (payload, payload));
    assert!(!clean, "the undeclared member is reported");

    let board = derived::types::Decoded::<derived::types::read::NoteBoard>::from_json(payload)?;
    let notes: derived::types::read::SharedNotes = board.value.notes.ok_or_eyre("notes")?;
    let note = notes.first().ok_or_eyre("one note")?;
    assert_eq!(note.extra.get("pinned"), Some(&serde_json::json!(true)));
}

/// Read a tag-only branch that a request sends too, under one strategy: a member beside the tag
/// is captured, reported and written back, while the tag the union consumes is not.
macro_rules! tag_only_keeps_undeclared {
    ($rendering:ident) => {{
        use $rendering::types::{Decoded, DegradationKind, read};

        let payload = r#"{"state":"idle","note":"x"}"#;
        let decoded = Decoded::<read::NoteStatus>::from_json(payload)?;
        let read::NoteStatus::Idle(idle) = &decoded.value else {
            bail!("the tag names the idle branch: {:?}", decoded.value);
        };
        assert_eq!(idle.extra.keys().collect::<Vec<_>>(), ["note"]);
        let reported: Vec<(DegradationKind, Vec<String>)> = decoded
            .degradations
            .iter()
            .map(|entry| (entry.kind, entry.samples.to_vec()))
            .collect();
        assert_eq!(
            reported,
            [(DegradationKind::UndeclaredMember, vec!["note".to_owned()])]
        );
        assert_eq!(serde_json::to_string(&decoded.value)?, payload);

        let clean = Decoded::<read::NoteStatus>::from_json(r#"{"state":"idle"}"#)?;
        assert!(clean.degradations.is_empty(), "{}", clean.degradations);
    }};
}

/// A branch that carries only the tag its union consumes, used in both directions, keeps its
/// empty struct: a response keeps a member beside the tag, and a request writes the tag alone.
#[test_util::test]
fn a_tag_only_branch_both_directions_reach_keeps_what_a_response_adds() {
    tag_only_keeps_undeclared!(derived);
    tag_only_keeps_undeclared!(hand);

    let left = derived::types::NoteStatus::Idle(Box::new(derived::types::IdleNoteStatus {}));
    let right = hand::types::NoteStatus::Idle(Box::new(hand::types::IdleNoteStatus {}));
    assert_eq!(serde_json::to_string(&left)?, r#"{"state":"idle"}"#);
    assert_eq!(serde_json::to_string(&right)?, r#"{"state":"idle"}"#);
    let payload = r#"{"state":"idle"}"#;
    let (left_back, right_back) =
        round_trip::<derived::types::NoteStatus, hand::types::NoteStatus>(payload)?;
    assert_eq!(
        (left_back.as_str(), right_back.as_str()),
        (payload, payload)
    );

    let derived::types::read::NoteStatus::Idle(idle) = left.into() else {
        bail!("the conversion keeps the branch");
    };
    assert!(idle.extra.is_empty());
}

/// Build a chapter nested in another as the request's strict value under one strategy, then check
/// that it writes the payload, reads it back strictly and leniently, and converts into the read
/// form.
///
/// The struct literals are the layout assertion: they compile only while the union's arm holds
/// the cycle's one box, so `Chapter.section` is a plain `Option<Section>`.
macro_rules! nests_through_the_union {
    ($rendering:ident) => {{
        use $rendering::types::{Chapter, Decoded, Passage, Section, read};

        let payload =
            r#"{"section":{"body":{"section":{"body":"end"},"title":"inner"}},"title":"outer"}"#;
        let inner = Chapter {
            section: Some(Section {
                body: Some(Passage::Text(Box::new("end".to_owned()))),
            }),
            title: "inner".to_owned(),
        };
        let outer = Chapter {
            section: Some(Section {
                body: Some(Passage::Chapter(Box::new(inner))),
            }),
            title: "outer".to_owned(),
        };
        assert_eq!(serde_json::to_string(&outer)?, payload);
        let strict: Chapter = serde_json::from_str(payload)?;
        assert_eq!(serde_json::to_string(&strict)?, payload);

        // The read form reads the nested value without a degradation and writes the same bytes.
        let decoded = Decoded::<read::Chapter>::from_json(payload)?;
        assert!(decoded.degradations.is_empty(), "{}", decoded.degradations);
        assert_eq!(serde_json::to_string(&decoded.value)?, payload);

        // The conversion carries the inner chapter across the boxed arm into its read form.
        let converted: read::Chapter = outer.into();
        let Some(read::Section {
            body: Some(read::Passage::Chapter(nested)),
            ..
        }) = &converted.section
        else {
            bail!("the conversion keeps the nested chapter: {converted:?}");
        };
        assert_eq!(nested.title.as_deref(), Some("inner"));
        assert_eq!(serde_json::to_string(&converted)?, payload);
    }};
}

/// A cycle that runs through a union's arm is boxed there alone, and a finite nested value
/// round-trips through the strict form, the read form and the conversion between them, under
/// both strategies.
#[test_util::test]
fn a_cycle_through_a_union_is_boxed_only_at_its_arm() {
    nests_through_the_union!(derived);
    nests_through_the_union!(hand);
}

/// A JSON array of `arity` integers, which the named tuples hold.
fn integers(arity: usize) -> serde_json::Value {
    (1..=arity).collect()
}

/// A JSON array of `arity` strings, which the inline tuples hold.
fn strings(arity: usize) -> serde_json::Value {
    (1..=arity).map(|position| position.to_string()).collect()
}

/// A payload filling every tuple member of `Tuples` with an array of its arity.
fn every_tuple() -> serde_json::Value {
    let mut payload = serde_json::Map::new();
    for (member, arity) in [
        ("one", 1),
        ("twelve", 12),
        ("thirteen", 13),
        ("sixteen", 16),
        ("seventeen", 17),
    ] {
        payload.insert(member.to_owned(), integers(arity));
        payload.insert(format!("{member}Inline"), strings(arity));
    }
    payload.into()
}

/// Read a payload through the read form of `Tuples`, and return what it writes back and
/// whether reading it tolerated nothing.
macro_rules! read_tuples {
    ($rendering:ident, $payload:expr) => {{
        use $rendering::types::{Decoded, read};

        let decoded = Decoded::<read::Tuples>::from_json($payload)?;
        let written: serde_json::Value = serde_json::to_value(&decoded.value)?;
        (written, decoded.degradations.is_empty())
    }};
}

/// A tuple of every arity up to 16, named or inline, reads and writes the JSON array it was
/// given, strictly and leniently, under both strategies; past 16 the member is the same JSON.
#[test_util::test]
fn tuples_of_every_supported_arity_round_trip_as_arrays() {
    let payload = every_tuple();
    let text = payload.to_string();

    // Strict
    let (left, right) = round_trip::<derived::types::Tuples, hand::types::Tuples>(&text)?;
    assert_eq!(serde_json::from_str::<serde_json::Value>(&left)?, payload);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&right)?, payload);

    // Lenient
    assert_eq!(read_tuples!(derived, &text), (payload.clone(), true));
    assert_eq!(read_tuples!(hand, &text), (payload, true));
}

/// A named singleton is built from the one-element tuple it wraps and written as a one-element
/// array, and an inline one is the `(T,)` read from one.
#[test_util::test]
fn a_singleton_tuple_is_a_one_element_array() {
    assert_eq!(serde_json::to_string(&derived::types::One((7,)))?, "[7]");
    assert_eq!(serde_json::to_string(&hand::types::One((7,)))?, "[7]");
    let inline: derived::types::Tuples = serde_json::from_str(r#"{"oneInline":["a"]}"#)?;
    assert_eq!(inline.one_inline, Some(("a".to_owned(),)));
}

/// A singleton refuses its bare element and an array of any other length, named or inline,
/// strictly under both strategies and leniently at the root; a lenient read form reports the
/// member and leaves it out.
#[test_util::test]
fn a_singleton_tuple_refuses_a_scalar_and_other_lengths() {
    for element in ["7", "[]", "[7,8]"] {
        assert!(serde_json::from_str::<derived::types::One>(element).is_err());
        assert!(serde_json::from_str::<hand::types::One>(element).is_err());
        assert!(derived::types::Decoded::<derived::types::One>::from_json(element).is_err());
        assert!(hand::types::Decoded::<hand::types::One>::from_json(element).is_err());

        for member in ["one", "oneInline"] {
            let payload = format!(r#"{{"{member}":{element}}}"#);
            assert!(serde_json::from_str::<derived::types::Tuples>(&payload).is_err());
            assert!(serde_json::from_str::<hand::types::Tuples>(&payload).is_err());
            assert_eq!(
                read_tuples!(derived, &payload),
                (serde_json::json!({}), false)
            );
            assert_eq!(read_tuples!(hand, &payload), (serde_json::json!({}), false));
        }
    }
}

/// A tuple past 16 positions is arbitrary JSON, which keeps whatever arrives, the declared
/// array or anything else, exactly as it was.
#[test_util::test]
fn a_tuple_past_sixteen_positions_keeps_any_json() {
    for value in [
        integers(17),
        integers(18),
        serde_json::json!({"not": "a list"}),
    ] {
        let payload = serde_json::json!({"seventeen": value, "seventeenInline": value});
        let text = payload.to_string();
        let (left, right) = round_trip::<derived::types::Tuples, hand::types::Tuples>(&text)?;
        assert_eq!(serde_json::from_str::<serde_json::Value>(&left)?, payload);
        assert_eq!(serde_json::from_str::<serde_json::Value>(&right)?, payload);
        assert_eq!(read_tuples!(derived, &text), (payload.clone(), true));
        assert_eq!(read_tuples!(hand, &text), (payload, true));
    }
}

/// Requirements that name themselves in `kind` beside two closed ones without it read a payload
/// with a tag as the branch it names, and one without as the closed branch that reads it, and
/// write each back as it came, under both strategies and in the read form.
#[test_util::test]
fn closed_branches_without_the_tag_read_the_payloads_that_leave_it_out() {
    use derived::types::Requirement;

    let read = |payload: &str| serde_json::from_str::<Requirement>(payload);
    // Each payload with a tag is the branch it names, although the not-expired branch would read
    // the signed payload by shape.
    assert!(matches!(
        read(r#"{"kind":"signed"}"#)?,
        Requirement::Signed(_)
    ));
    assert!(matches!(
        read(r#"{"kind":"not_expired"}"#)?,
        Requirement::NotExpired(_)
    ));
    assert!(matches!(
        read(r#"{"instruction":"i","kind":"text"}"#)?,
        Requirement::Text(_)
    ));
    // A payload without one is the closed branch whose member it holds.
    assert!(matches!(
        read(r#"{"builtin":"b"}"#)?,
        Requirement::BuiltinReference(_)
    ));
    assert!(matches!(
        read(r#"{"instruction":"i"}"#)?,
        Requirement::InstructionRequirement(_)
    ));
    // An unlisted tag, an object without one that no closed branch reads, and a value of another
    // kind are kept whole.
    for payload in [
        r#"{"kind":"other"}"#,
        r#"{"builtin":"b","kind":"other"}"#,
        r#"{"other":"o"}"#,
        "7",
    ] {
        assert!(
            matches!(read(payload)?, Requirement::Unknown(_)),
            "{payload}"
        );
    }

    // Every payload comes back as it went in, and the read form reports only the ones the
    // description does not list.
    for (payload, listed) in [
        (r#"{"kind":"signed"}"#, true),
        (r#"{"kind":"max_age","months":6}"#, true),
        (r#"{"builtin":"b"}"#, true),
        (r#"{"instruction":"i"}"#, true),
        (r#"{"kind":"other"}"#, false),
        (r#"{"other":"o"}"#, false),
    ] {
        let (left, right) =
            round_trip::<derived::types::Requirement, hand::types::Requirement>(payload)?;
        assert_eq!((left.as_str(), right.as_str()), (payload, payload));
        let (left, right, clean) = read_back!(
            derived::types::read::Requirement,
            hand::types::read::Requirement,
            payload
        );
        assert_eq!((left.as_str(), right.as_str()), (payload, payload));
        assert_eq!(clean, listed, "{payload}");
    }
}

/// A required member of any JSON value reads `null` as its value, so the union reads a closed
/// branch holding it as that branch under strict and lenient decoding alike, and writes it back as
/// it came; leaving the member out is still drift the read form reports.
#[test_util::test]
fn a_required_member_of_any_value_reads_null_as_its_value() {
    let payload = r#"{"builtin":null}"#;
    // The branch it is, under both strategies, strictly and in the read form.
    assert!(matches!(
        serde_json::from_str::<derived::types::Requirement>(payload)?,
        derived::types::Requirement::BuiltinReference(_)
    ));
    assert!(matches!(
        serde_json::from_str::<hand::types::Requirement>(payload)?,
        hand::types::Requirement::BuiltinReference(_)
    ));
    let read = derived::types::Decoded::<derived::types::read::Requirement>::from_json(payload)?;
    assert!(
        matches!(
            read.value,
            derived::types::read::Requirement::BuiltinReference(_)
        ),
        "{:?}",
        read.value
    );
    let read = hand::types::Decoded::<hand::types::read::Requirement>::from_json(payload)?;
    assert!(
        matches!(
            read.value,
            hand::types::read::Requirement::BuiltinReference(_)
        ),
        "{:?}",
        read.value
    );

    // The union and the object alone each read it without a report, and write it back as it came.
    let (left, right) =
        round_trip::<derived::types::Requirement, hand::types::Requirement>(payload)?;
    assert_eq!((left.as_str(), right.as_str()), (payload, payload));
    let (left, right, clean) = read_back!(
        derived::types::read::Requirement,
        hand::types::read::Requirement,
        payload
    );
    assert_eq!(
        (left.as_str(), right.as_str(), clean),
        (payload, payload, true)
    );
    let (left, right, clean) = read_back!(
        derived::types::read::BuiltinReference,
        hand::types::read::BuiltinReference,
        payload
    );
    assert_eq!(
        (left.as_str(), right.as_str(), clean),
        (payload, payload, true)
    );

    let absent =
        derived::types::Decoded::<derived::types::read::BuiltinReference>::from_json("{}")?;
    let reported: Vec<derived::types::DegradationKind> =
        absent.degradations.iter().map(|entry| entry.kind).collect();
    assert_eq!(reported, [derived::types::DegradationKind::RequiredAbsent]);
}
