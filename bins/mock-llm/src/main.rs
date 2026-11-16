// SPDX-License-Identifier: AGPL-3.0-or-later
//! Thin entry point for the mock model endpoint.

use smutje_mock_llm::{Config, serve};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    serve(Config::from_env()).await
}
