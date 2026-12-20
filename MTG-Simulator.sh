#!/usr/bin/env bash
cd "$(dirname "$0")" # run from the project root, wherever the script is launched from

trap 'kill 0' EXIT # when the script ends (Ctrl+C) every process it started stops too

(cd backend && cargo run) & # backend API on 127.0.0.1:1514
python3 -m http.server 1515 --bind 127.0.0.1 --directory frontend >/dev/null 2>&1 & # frontend

# the backend opens its port only after downloading the decks: wait for it, so the page finds the data
echo "Waiting for the backend..."
until curl -s -o /dev/null http://127.0.0.1:1514/state; do sleep 0.5; done

# opens the frontend on system browser
xdg-open http://127.0.0.1:1515/ >/dev/null 2>&1
wait # keep running until Ctrl+C
