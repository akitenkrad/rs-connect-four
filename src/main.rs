use std::fmt::Write as _;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use rs_connect_four::app::App;
use rs_connect_four::game::{BoardSize, Cell, DEFAULT_COLS, DEFAULT_ROWS, Disc, Game, Outcome};
use rs_connect_four::i18n::{Lang, Msg};
use rs_connect_four::record::{self, Record};
use rs_connect_four::ui;

const TICK: Duration = Duration::from_millis(33);
const DEFAULT_REPLAY_INTERVAL_MS: u64 = 1_500;

#[derive(Debug, Parser)]
#[command(name = "rs-connect-four")]
struct Cli {
    /// Number of columns for a new game (4..=10).
    #[arg(long)]
    cols: Option<usize>,

    /// Number of rows for a new game (4..=9).
    #[arg(long)]
    rows: Option<usize>,

    /// Directory used when saving records from a normal game.
    #[arg(long)]
    record_dir: Option<PathBuf>,

    /// Display language.
    #[arg(long, default_value = "en", global = true, value_parser = parse_lang)]
    lang: Lang,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Replay a .c4rec game record.
    Replay {
        /// Record file, or - to read from standard input.
        file: PathBuf,

        /// Automatic playback interval in milliseconds.
        #[arg(long, default_value_t = DEFAULT_REPLAY_INTERVAL_MS)]
        interval: u64,

        /// Start playback paused.
        #[arg(long)]
        paused: bool,

        /// Exit three seconds after reaching a finished record's end.
        #[arg(long)]
        exit_on_end: bool,

        /// Print the replay as text instead of starting the TUI.
        #[arg(long)]
        print: bool,
    },
}

fn main() -> ExitCode {
    match execute(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rs-connect-four: {error}");
            ExitCode::from(1)
        }
    }
}

fn execute(cli: Cli) -> Result<(), String> {
    let lang = cli.lang;
    match cli.command {
        None => {
            let size = BoardSize::new(cli.cols.unwrap_or(DEFAULT_COLS), cli.rows.unwrap_or(DEFAULT_ROWS)).map_err(|error| error.to_string())?;
            let mut app = App::with_size(size).with_lang(lang);
            app.set_record_dir(cli.record_dir.unwrap_or_else(|| PathBuf::from(".")));
            run_tui(app).map_err(|error| error.to_string())
        }
        Some(Command::Replay {
            file,
            interval,
            paused,
            exit_on_end,
            print,
        }) => {
            if cli.cols.is_some() || cli.rows.is_some() || cli.record_dir.is_some() {
                return Err("--cols, --rows, and --record-dir cannot be used with replay".into());
            }
            let text = read_record_text(&file)?;
            let record = record::parse(&text).map_err(|error| format!("{}: {error}", file.display()))?;
            if print {
                io::stdout()
                    .write_all(format_replay(&record, lang).as_bytes())
                    .map_err(|error| format!("failed to write replay: {error}"))?;
                return Ok(());
            }
            let app = App::new_replay(record, Duration::from_millis(interval), paused, exit_on_end, lang);
            run_tui(app).map_err(|error| error.to_string())
        }
    }
}

fn read_record_text(path: &Path) -> Result<String, String> {
    if path.as_os_str() == "-" {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| format!("failed to read stdin: {error}"))?;
        Ok(text)
    } else {
        std::fs::read_to_string(path).map_err(|error| format!("failed to read {}: {error}", path.display()))
    }
}

fn parse_lang(value: &str) -> Result<Lang, String> {
    Lang::from_str(value).ok_or_else(|| "language must be 'en' or 'ja'".into())
}

fn format_replay(record: &Record, lang: Lang) -> String {
    let mut output = String::new();
    let mut game = Game::new(record.size, record.first);
    for (index, &column) in record.moves.iter().enumerate() {
        let side = game.to_move;
        let disc = game.disc_for(side);
        game.play(column).expect("parsed record moves are legal");
        let _ = writeln!(
            output,
            "{}",
            lang.move_line(
                index + 1,
                record.name(side, lang),
                disc.label(lang),
                &rs_connect_four::game::column_name(column)
            )
        );
        output.push_str(&format_board(&game));
    }
    match game.outcome() {
        Some(Outcome::Win { side, .. }) => {
            let _ = writeln!(output, "{}", lang.winner_line(record.name(side, lang)));
        }
        Some(Outcome::Draw) => {
            output.push_str(Msg::ResultDraw.text(lang));
            output.push('\n');
        }
        None => {
            output.push_str(Msg::EndUnfinished.text(lang));
            output.push('\n');
        }
    }
    output
}

fn format_board(game: &Game) -> String {
    let mut output = String::new();
    for row in (0..game.size.rows).rev() {
        for column in 0..game.size.cols {
            if column > 0 {
                output.push(' ');
            }
            output.push(match game.disc_at(Cell::new(column, row)) {
                Some(Disc::Red) => 'R',
                Some(Disc::Yellow) => 'Y',
                None => '.',
            });
        }
        output.push('\n');
    }
    output
}

struct RestoreTerminal;

impl Drop for RestoreTerminal {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

fn run_tui(app: App) -> io::Result<()> {
    let mut terminal = ratatui::init();
    let _restore = RestoreTerminal;
    run(&mut terminal, app)
}

fn run(terminal: &mut ratatui::DefaultTerminal, mut app: App) -> io::Result<()> {
    let mut last_tick = Instant::now();
    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, &app))?;
        let timeout = TICK.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            app.on_key(key);
        }
        if last_tick.elapsed() >= TICK {
            app.on_tick();
            last_tick = Instant::now();
        }
    }
    Ok(())
}
