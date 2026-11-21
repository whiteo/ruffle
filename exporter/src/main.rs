use anyhow::Result;
use clap::Parser;
use exporter::{cli::Opt, run_main};

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    let opt: Opt = Opt::parse();
    run_main(opt)
}
