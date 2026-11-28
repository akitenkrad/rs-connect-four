use std::io::Write;
use std::process::{Command, Stdio};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rs-connect-four")
}

#[test]
fn help_lists_normal_and_replay_options() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    for expected in ["--cols", "--rows", "--record-dir", "--lang", "replay"] {
        assert!(stdout.contains(expected), "{stdout}");
    }
}

#[test]
fn replay_help_only_lists_replay_and_shared_options() {
    let output = Command::new(binary()).args(["replay", "--help"]).output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    for expected in ["--interval", "--paused", "--exit-on-end", "--print", "--lang"] {
        assert!(stdout.contains(expected), "{stdout}");
    }
    for normal_only in ["--cols", "--rows", "--record-dir"] {
        assert!(!stdout.contains(normal_only), "{normal_only} leaked into replay help:\n{stdout}");
    }
}

#[test]
fn replay_rejects_normal_game_only_options_even_before_the_subcommand() {
    for normal_only in [["--cols", "4"], ["--rows", "4"], ["--record-dir", "."]] {
        let output = Command::new(binary())
            .args(normal_only)
            .args(["replay", "examples/records/unfinished.c4rec", "--print"])
            .output()
            .unwrap();
        assert!(!output.status.success(), "{normal_only:?} was silently accepted");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("cannot be used with replay"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn replay_print_contains_every_move_ascii_board_and_result() {
    let output = Command::new(binary())
        .args(["replay", "examples/records/standard-red-wins.c4rec", "--print"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Move 1: Alice Red d"), "{stdout}");
    assert!(stdout.contains("Move 15: Alice Red b"), "{stdout}");
    assert!(stdout.contains("R"), "{stdout}");
    assert!(stdout.contains("Y"), "{stdout}");
    assert!(stdout.contains("."), "{stdout}");
    assert!(stdout.contains("Winner: Alice"), "{stdout}");
}

#[test]
fn replay_print_uses_requested_japanese_language() {
    let output = Command::new(binary())
        .args(["replay", "examples/records/standard-red-wins.c4rec", "--lang", "ja", "--print"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("手数 7: Alice 赤 e"), "{stdout}");
    assert!(stdout.contains("勝者: Alice"), "{stdout}");
}

#[test]
fn replay_print_distinguishes_draw_and_unfinished_in_english() {
    let draw = "cols = 4\nrows = 4\na\nc\nb\nd\nc\na\nd\nb\na\nc\nb\nd\nc\na\nd\nb\n";
    let mut child = Command::new(binary())
        .args(["replay", "-", "--print"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(draw.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout).unwrap().ends_with("Result: draw\n"));

    let mut child = Command::new(binary())
        .args(["replay", "-", "--print"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"d\ne\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout).unwrap().ends_with("End of record (unfinished)\n"));
}

#[test]
fn replay_reads_stdin_and_invalid_input_uses_prefix_and_exit_one() {
    let mut child = Command::new(binary())
        .args(["replay", "-", "--print"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"cols = 3\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("rs-connect-four: "), "{stderr}");
    assert!(stderr.contains("line 1"), "{stderr}");
}

#[test]
fn invalid_normal_board_size_exits_before_starting_the_tui() {
    for arguments in [["--cols", "3"], ["--rows", "10"]] {
        let output = Command::new(binary()).args(arguments).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.starts_with("rs-connect-four: board size must be"), "{stderr}");
    }
}
