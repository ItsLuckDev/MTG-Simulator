#!/usr/bin/env bash
cd "$(dirname "$0")" # run from the project root, wherever the script is launched from

(cd backend && cargo run)
python3 -m http.server 1515 --bind 127.0.0.1 --directory frontend
