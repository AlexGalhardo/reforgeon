// The downloads of the hero. A new release changes `version`; a new platform changes its entry here. Nothing else.
import { site } from "@/lib/site";

const version = "0.8.0";

/** Releases up to 0.6.0 were published under the old project name and keep it (ADR-0019 rule 4). */
function assetStem(v: string): string {
	const [major, minor] = v.split(".").map(Number);
	return major === 0 && minor <= 6 ? "ps2-reforge" : "reforgeon";
}

type Build =
	| { arch: string; status: "available"; asset: string; kind: string }
	| { arch: string; status: "not available yet" };

interface System {
	name: string;
	icon: "monitor" | "terminal" | "laptop";
	builds: readonly [Build, Build];
}

export const systems: readonly System[] = [
	{
		name: "Windows",
		icon: "monitor",
		builds: [
			{ arch: "x64", status: "available", asset: `${assetStem(version)}-${version}-windows-x64-setup.exe`, kind: "Windows installer (.exe)" },
			{ arch: "ARM64", status: "not available yet" },
		],
	},
	{
		name: "Linux",
		icon: "terminal",
		builds: [
			{ arch: "x64", status: "not available yet" },
			{ arch: "ARM64", status: "not available yet" },
		],
	},
	{
		name: "macOS",
		icon: "laptop",
		builds: [
			{ arch: "Apple silicon", status: "not available yet" },
			{ arch: "Intel", status: "not available yet" },
		],
	},
];

export const releaseLabel = `v${version}`;

export function assetUrl(asset: string): string {
	return `${site.repo}/releases/download/v${version}/${asset}`;
}
