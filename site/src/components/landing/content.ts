// The copy of the landing page. Every claim follows the code and docs/plans/00-roadmap.md:
// what has not shipped is listed only in `roadmap`.
import type { ImageMetadata } from "astro";
import launcherHomeDark from "@/assets/launcher/launcher-home-dark.png";
import launcherHomeLight from "@/assets/launcher/launcher-home-light.png";

/** The part of a capture to show: its left edge, top edge and width, in pixels of the 1280x800 original. */
export interface Crop {
	x: number;
	y: number;
	w: number;
}

export interface Screen {
	dark: ImageMetadata;
	light: ImageMetadata;
	alt: string;
	/** The square part shown on a phone, where the whole window would be too small to read. */
	phone: Crop;
}

/** The drawings of Sketch.astro. */
export type Art = "disc" | "folder" | "build";

export interface Step {
	id: string;
	title: string;
	text: string;
	/** Shown until `capture` is set. */
	sketch: { art: Art; label: string };
	/** A real capture of this step. It replaces the drawing. `crop` shows only the part the step is about. */
	capture?: { screen: Screen; crop?: Crop };
}

export const library: Screen = {
	dark: launcherHomeDark,
	light: launcherHomeLight,
	alt: "The REFORGEON desktop launcher built with GPUI Kit: select a PlayStation 2 ISO, choose an output folder, and start native Rust recompilation with Dark and Light themes.",
	phone: { x: 350, y: 180, w: 680 },
};

/**
 * The three-step Forge flow implemented in the GPUI Kit launcher.
 */
export const flow = {
	status: "Live in the GPUI Kit launcher",
	title: "Your disc, a folder, and Start",
	lead: "Pick your PlayStation 2 .iso, choose the destination folder on Windows 11, and click Start Recompilation to build in the background.",
	sketchNote: "Screenshot of the GPUI Kit launcher",
	steps: [
		{
			id: "disc",
			title: "Select your disc",
			text: "Choose your game's .iso or .chd file. REFORGEON reads it read-only and never modifies your original image.",
			sketch: { art: "disc", label: "Drawing of a disc going into a tray" },
			capture: { screen: library, crop: { x: 360, y: 220, w: 760 } },
		},
		{
			id: "folder",
			title: "Choose a folder",
			text: "Pick where to save the native Windows 11 executable on your PC.",
			sketch: { art: "folder", label: "Drawing of a chip going into a folder" },
			capture: { screen: library, crop: { x: 360, y: 480, w: 760 } },
		},
		{
			id: "build",
			title: "Click Start Recompilation",
			text: "Recompile natively in Rust in the background, with 60 FPS pacing, 10 monitor aspect ratios, and F1/F10/F11 overlays.",
			sketch: { art: "build", label: "Drawing of a hammer striking hot metal on an anvil" },
			capture: { screen: library, crop: { x: 360, y: 580, w: 760 } },
		},
	] as readonly Step[],
} as const;

export const promises = [
	{
		icon: "disc",
		title: "Bring your own disc",
		text: "You make the image from a disc you own. The project never distributes games, BIOS files, firmware, keys or game assets.",
	},
	{
		icon: "drive",
		title: "Your image stays intact",
		text: "REFORGEON only reads your disc image. The rebuilt program is made on your machine and stays there.",
	},
	{
		icon: "eye-off",
		title: "No telemetry",
		text: "The network is used only when you start or enable it. On the command line, --offline turns it off.",
	},
] as const;

/** Real output formats (crates/reforgeon-cli/src/render/human.rs) with made-up serials and values. */
export const commands = [
	{
		id: "identify",
		label: "Identify",
		command: "reforgeon identify game.iso",
		output: [
			"Image      game.iso  (iso, 4.2 GiB)",
			"Game ID    SLUS-00001",
			"Region     NTSC-U",
			"Video      NTSC",
			"Boot file  SLUS_000.01  (4.0 MiB)",
			"Media      DVD",
		],
	},
	{
		id: "library",
		label: "Library",
		command: "reforgeon library add game.iso",
		output: ["Added      SLUS-00001  SLUS-00001  (iso)", "1 added, 0 updated, 0 skipped"],
	},
	{
		id: "analyze",
		label: "Analyse",
		command: "reforgeon analyze SLUS-00001",
		output: [
			"Game ID      SLUS-00001",
			"Executable   ELF32 little-endian MIPS, entry 0x00100008",
			"Segments     2 loadable (1 executable)",
			"Code words   950,272 swept; 1.3% not classified as instructions",
			"Call stubs   120 kernel-call stubs; 20 other syscall words",
			"IOP modules  3 (1 embedded, 2 as disc files)",
			"VU regions   3 candidates (heuristic)",
			"Written      games/SLUS-00001/analysis.json",
		],
	},
] as const;

export const commandNotes = [
	{ icon: "code", title: "Ready for scripts", text: "Add --json for a machine-readable result. Every exit code is documented." },
	{ icon: "library", title: "The whole flow", text: "Identify, analyse, build, run and report, one command at a time." },
	{ icon: "doctor", title: "Check your setup", text: "Run reforgeon doctor to find problems with your environment." },
] as const;

export const roadmap = [
	{ icon: "cpu", state: "In progress", title: "Real engine runs", text: "Build a game and run it from start to finish through REFORGEON itself." },
	{ icon: "sliders", state: "Planned", title: "In-game menu", text: "Press F1 to change graphics, audio and controls while a game runs." },
	{ icon: "save", state: "Planned", title: "Saves in the launcher", text: "Manage the saves of each game in the launcher. Today the command line does it." },
	{ icon: "puzzle", state: "Planned", title: "Mods", text: "Replace game data and apply memory patches." },
	{ icon: "compass", state: "Planned", title: "Gamepad navigation", text: "Use the launcher with a gamepad. Today it works with a keyboard." },
	{ icon: "package", state: "Planned", title: "Installer", text: "Set up REFORGEON without unpacking a zip." },
] as const;
