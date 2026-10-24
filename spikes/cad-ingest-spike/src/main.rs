use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: cad-ingest-spike <drawing.dxf> [route-layer]");
        return ExitCode::from(2);
    };
    let route_layer = args.get(1).map(String::as_str).unwrap_or("AV-CABLE-ROUTE");
    match cad_ingest_spike::inspect(&PathBuf::from(path), route_layer) {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).expect("serialize report")
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
