fn main() {
	println!("cargo:rerun-if-changed=assets/reforgeon.ico");
	println!("cargo:rerun-if-changed=assets/reforgeon.rc");

	#[cfg(target_os = "windows")]
	if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
		let _ = embed_resource::compile("assets/reforgeon.rc", embed_resource::NONE);
	}
}
