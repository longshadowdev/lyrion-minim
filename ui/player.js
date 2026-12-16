// Shows the LMS Material "now playing" page for this player, or an empty state.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const frame = document.getElementById("player");
const empty = document.getElementById("empty");

function show(url) {
  if (url) {
    if (frame.src !== url) frame.src = url;
    frame.hidden = false;
    empty.hidden = true;
  } else {
    frame.removeAttribute("src");
    frame.hidden = true;
    empty.hidden = false;
  }
}

listen("player-url", (event) => show(event.payload));
invoke("get_player_url").then(show);
