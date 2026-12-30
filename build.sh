#!/bin/sh
set -eu
cd "$(dirname "$0")"
rustc --edition=2021 -C panic=abort -C opt-level=3 -C lto=fat -C codegen-units=1 -C strip=symbols main.rs -o nitropaint
