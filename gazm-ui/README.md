# Gazm workbench

Run `cargo run -- /path/to/project 1000` with a project directory and hexadecimal origin. A packaged executable also reads GAZM_PROJECT and GAZM_ORIGIN. Package with `sh package.sh /path/to/output`.

Click an address row to select it, or an operand to navigate. G accepts a hex address or symbol, R names an address, semicolon edits a comment, and Command-Z restores the previous project text. Return follows an operand and Escape goes back. Edits are saved to project.toml. Use gazm-analysis to regenerate the source. Reopen after external project edits.
