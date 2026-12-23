//! Does what the launcher's build button does: copies the prebuilt player under the game's name.
//!
//! Usage: `package_game <disc> <output folder> <title> <reforgeon-player executable>`

use std::env;
use std::path::PathBuf;

use reforgeon_ps2::{PackageConfig, package_game};

fn main() {
	let args: Vec<String> = env::args().skip(1).collect();
	let [disc, output, title, player] = args.as_slice() else {
		eprintln!("Usage: package_game <disc> <output folder> <title> <player executable>");
		std::process::exit(2);
	};
	let config = PackageConfig {
		iso_path: PathBuf::from(disc),
		output_dir: PathBuf::from(output),
		game_title: title.clone(),
		player_exe: PathBuf::from(player),
	};
	match package_game(&config, |event| println!("{}", event.message)) {
		Ok(report) => {
			if let Some(executable) = report.executable_path {
				println!("{}", executable.display());
			}
		}
		Err(error) => {
			eprintln!("{error}");
			std::process::exit(1);
		}
	}
}
