// Shows the LMS Material "now playing" page for this player, or an empty
// state, and applies window appearance settings from the tray menu.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;

const shell = document.getElementById("shell");
const frame = document.getElementById("player");
const empty = document.getElementById("empty");
const drag = document.getElementById("drag");
const grip = document.getElementById("grip");

function showUrl(url) {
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

function applyAppearance({ opacity, floating, resizable }) {
  shell.style.opacity = opacity;
  drag.hidden = !floating;
  grip.hidden = !resizable;
}

// Fallback resize handle: borderless windows can't always be resized from
// their edges (notably on macOS).
grip.addEventListener("mousedown", (e) => {
  if (e.button === 0) getCurrentWindow().startResizeDragging("SouthEast");
});

listen("player-url", (event) => showUrl(event.payload));
listen("appearance", (event) => applyAppearance(event.payload));
invoke("get_player_url").then(showUrl);
invoke("get_appearance").then(applyAppearance);
