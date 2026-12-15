set shell := ["nu", "-c"]

llvm-cov := require("cargo-llvm-cov")

[private]
default:
  just -l

workspace:
  cargo nextest run --workspace

test package:
  cargo nextest run --package {{package}} --lib

run args filter="trace":
  with-env { RUST_LOG: "wollok={{filter}}" } { cargo pretty run -- {{args}} }

run-release args filter="info":
  with-env { RUST_LOG: "wollok={{filter}}" } { cargo pretty run --release  -- {{args}} }

# requires `cargo install cargo-llvm-cov` once
coverage:
  cargo llvm-cov --workspace --html --open

coverage-summary:
  echo using {{ llvm-cov }}
  cargo llvm-cov --workspace --summary-only
