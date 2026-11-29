// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() {
    // `sovngarde-desktop.exe mcp [--workspace <dir>]` runs the MCP server on stdio,
    // so AI clients can use the installed app without a separate CLI binary.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "mcp") {
        let workspace = args.windows(2).find(|pair| pair[0] == "--workspace").map(|pair| PathBuf::from(&pair[1]));
        if let Err(error) = sovngarde_core::mcp::serve(workspace) {
            eprintln!("sovngarde mcp: {error}");
            std::process::exit(1);
        }
        return;
    }
    sovngarde_desktop_lib::run();
}
