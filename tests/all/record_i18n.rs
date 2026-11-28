use rs_connect_four::game::Side;
use rs_connect_four::i18n::Lang;
use rs_connect_four::record::{parse, to_text};

#[test]
fn omitted_names_are_resolved_in_the_display_language() {
    let record = parse("first = human\nd\n").unwrap();
    assert_eq!(record.name(Side::Human, Lang::En), "You");
    assert_eq!(record.name(Side::Human, Lang::Ja), "あなた");
    assert_eq!(record.name(Side::Cpu, Lang::En), "CPU");
    assert_eq!(record.name(Side::Cpu, Lang::Ja), "CPU");
}

#[test]
fn serialization_omits_names_that_were_omitted() {
    let record = parse("d\n").unwrap();
    let text = to_text(&record);
    assert!(!text.contains("human ="), "{text}");
    assert!(!text.contains("cpu ="), "{text}");
    assert_eq!(parse(&text).unwrap(), record);
}

#[test]
fn explicit_default_text_names_remain_explicit_on_round_trip() {
    for human in ["You", "あなた"] {
        let record = parse(&format!("human = {human}\ncpu = CPU\nd\n")).unwrap();
        let text = to_text(&record);
        assert!(text.contains(&format!("human = {human}\n")), "{text}");
        assert!(text.contains("cpu   = CPU\n"), "{text}");
        assert_eq!(parse(&text).unwrap(), record);
    }
}

#[test]
fn serialization_preserves_custom_names() {
    let record = parse("human = Alice\ncpu = Bob\nd\n").unwrap();
    let text = to_text(&record);
    assert!(text.contains("human = Alice\n"), "{text}");
    assert!(text.contains("cpu   = Bob\n"), "{text}");
}
