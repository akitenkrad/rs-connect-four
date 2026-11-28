use std::fs;
use std::path::PathBuf;

use rs_connect_four::game::{BoardSize, Outcome, Side};
use rs_connect_four::i18n::Lang;
use rs_connect_four::record::{Record, RecordError, game_at, parse, to_text};

fn assert_error(input: &str, expected: RecordError, message: &str) {
    let error = parse(input).unwrap_err();
    assert_eq!(error, expected);
    assert_eq!(error.to_string(), message);
}

#[test]
fn parses_both_column_notations_case_insensitively_and_any_size_key_order() {
    let record = parse(
        "# rs-connect-four record v1\n\
         rows = 5 # may precede cols\n\
         first = cpu\n\
         human = Alice Smith\n\
         cpu = Bob CPU\n\
         cols = 6\n\
         \n\
         A\n\
         6\n\
         c\n",
    )
    .unwrap();

    assert_eq!(record.size, BoardSize::new(6, 5).unwrap());
    assert_eq!(record.first, Side::Cpu);
    assert_eq!(record.names, [Some("Alice Smith".into()), Some("Bob CPU".into())]);
    assert_eq!(record.moves, vec![0, 5, 2]);
    assert_eq!(record.name(Side::Human, Lang::En), "Alice Smith");
    assert_eq!(record.name(Side::Cpu, Lang::En), "Bob CPU");
}

#[test]
fn applies_defaults_and_ignores_comments_and_blank_lines() {
    let record = parse("# comment\n\na # opening\n2\n").unwrap();
    assert_eq!(record.size, BoardSize::default());
    assert_eq!(record.first, Side::Human);
    assert_eq!(record.names, [None, None]);
    assert_eq!(record.moves, vec![0, 1]);
}

#[test]
fn rejects_unknown_duplicate_and_late_headers_with_line_numbers() {
    assert_error(
        "mystery = value\n",
        RecordError::UnknownKey {
            line: 1,
            key: "mystery".into(),
        },
        "line 1: unknown key 'mystery'",
    );
    assert_error(
        "cols = 7\ncols = 6\n",
        RecordError::DuplicateKey { line: 2, key: "cols".into() },
        "line 2: duplicate key 'cols'",
    );
    assert_error(
        "a\nrows = 5\n",
        RecordError::HeaderAfterMove { line: 2 },
        "line 2: header after first move",
    );
}

#[test]
fn rejects_invalid_header_values_and_empty_names() {
    assert_error(
        "first = robot\n",
        RecordError::InvalidFirst {
            line: 1,
            value: "robot".into(),
        },
        "line 1: invalid first side 'robot'",
    );
    for (input, line, key, value, message) in [
        ("cols = 3\n", 1, "cols", "3", "line 1: cols must be an integer in 4..=10 (got '3')"),
        (
            "# heading\nrows = 10\n",
            2,
            "rows",
            "10",
            "line 2: rows must be an integer in 4..=9 (got '10')",
        ),
        (
            "cols = many\n",
            1,
            "cols",
            "many",
            "line 1: cols must be an integer in 4..=10 (got 'many')",
        ),
    ] {
        assert_error(
            input,
            RecordError::InvalidSize {
                line,
                key: key.into(),
                value: value.into(),
            },
            message,
        );
    }
    assert_error(
        "human = # absent\n",
        RecordError::EmptyName {
            line: 1,
            key: "human".into(),
        },
        "line 1: human name must not be empty",
    );
    assert_error(
        "cpu =\n",
        RecordError::EmptyName { line: 1, key: "cpu".into() },
        "line 1: cpu name must not be empty",
    );
}

#[test]
fn rejects_malformed_and_out_of_range_columns() {
    for value in ["0", "8", "k", "aa", "1 extra", "+1", "-1", "１"] {
        let input = format!("# heading\n{value}\n");
        assert_error(
            &input,
            RecordError::InvalidMove {
                line: 2,
                value: value.into(),
            },
            &format!("line 2: invalid column '{value}'"),
        );
    }
}

#[test]
fn accepts_tenth_numeric_column_on_ten_column_board() {
    let record = parse("cols = 10\n10\n").unwrap();
    assert_eq!(record.moves, vec![9]);
}

#[test]
fn rejects_a_full_column_and_a_move_after_game_over() {
    assert_error(
        "cols = 4\nrows = 4\na\na\na\na\na\n",
        RecordError::ColumnFull { line: 7, column: 0 },
        "line 7: column a is full",
    );
    assert_error(
        "a\nb\na\nb\na\nb\na\nc\n",
        RecordError::MoveAfterGameOver { line: 8 },
        "line 8: move after game over",
    );
}

#[test]
fn to_text_uses_letter_columns_and_round_trips() {
    let original = Record {
        size: BoardSize::new(10, 9).unwrap(),
        first: Side::Cpu,
        names: [Some("Alice Smith".into()), Some("Bob CPU".into())],
        moves: vec![0, 9, 2, 9],
    };
    let text = to_text(&original);
    assert!(text.starts_with("# rs-connect-four record v1\n"));
    assert!(text.contains("cols = 10\n"));
    assert!(text.contains("rows = 9\n"));
    assert!(text.contains("first = cpu\n"));
    assert!(text.ends_with("a\nj\nc\nj\n"));
    assert_eq!(parse(&text).unwrap(), original);
}

#[test]
fn reconstructs_every_ply_with_history() {
    let record = parse("first = cpu\na\nb\na\nc\n").unwrap();
    for ply in 0..=record.moves.len() {
        let game = record.game_at(ply).unwrap();
        assert_eq!(game.history.len(), ply);
        assert_eq!(game.to_move, if ply % 2 == 0 { Side::Cpu } else { Side::Human });
        assert_eq!(game, game_at(&record, ply).unwrap());
    }
    assert_eq!(record.game_at(record.moves.len() + 1), None);
}

#[test]
fn parses_every_example_record() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records");
    let mut paths = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "c4rec"))
        .collect::<Vec<_>>();
    paths.sort();
    assert_eq!(paths.len(), 3);

    for path in paths {
        let text = fs::read_to_string(&path).unwrap();
        parse(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    }
}

#[test]
fn standard_example_is_a_complete_red_win() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records/standard-red-wins.c4rec");
    let record = parse(&fs::read_to_string(path).unwrap()).unwrap();
    let game = record.game_at(record.moves.len()).unwrap();
    assert!(matches!(game.outcome(), Some(Outcome::Win { side: Side::Human, .. })));

    let before_final = record.game_at(record.moves.len() - 1).unwrap();
    assert_eq!(before_final.outcome(), None);
    assert_eq!(before_final.to_move, Side::Human);
    let winning_columns = before_final
        .legal_moves()
        .into_iter()
        .filter(|&column| {
            let mut next = before_final.clone();
            next.play(column).unwrap();
            matches!(next.outcome(), Some(Outcome::Win { side: Side::Human, .. }))
        })
        .collect::<Vec<_>>();
    assert_eq!(winning_columns, vec![1, 5], "the final position must offer wins in b and f");
}
