use std::path::PathBuf;
use std::process::ExitCode;

use lore::config::Config;
use lore::run;

const USAGE: &str = "\
Lore — a read-aloud companion for Dungeon Masters

Usage:
  lore [OPTIONS]

Options:
  --content-dir <PATH>  Read entries from PATH instead of ~/.lore/content
  --transparent         Leave the terminal background unpainted
  -h, --help            Show this help
  -V, --version         Show the version
";

fn main() -> ExitCode {
    let mut config = Config::from_env();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("lore {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--content-dir" => {
                let Some(path) = args.next() else {
                    eprintln!("lore: --content-dir needs a path\n\n{USAGE}");
                    return ExitCode::from(2);
                };
                config = config.with_content_dir(PathBuf::from(path));
            }
            "--transparent" => {
                config = config.with_transparent(true);
            }
            unknown => {
                eprintln!("lore: unknown argument '{unknown}'\n\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }

    match run(config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lore: {error}");
            ExitCode::FAILURE
        }
    }
}
