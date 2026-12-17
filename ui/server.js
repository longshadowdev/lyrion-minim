// "Other Server…" prompt. Validation and saving happen in Rust (connect_server).
const { invoke } = window.__TAURI__.core;
const { getCurrentWindow } = window.__TAURI__.window;

const form = document.getElementById("form");
const host = document.getElementById("host");
const port = document.getElementById("port");
const error = document.getElementById("error");
const connect = document.getElementById("connect");

invoke("get_server").then((server) => {
  if (server) {
    host.value = server.host;
    port.value = server.port;
    host.select();
  }
});

form.addEventListener("submit", async (e) => {
  e.preventDefault();
  error.textContent = "";
  connect.disabled = true;
  connect.textContent = "Connecting…";
  try {
    await invoke("connect_server", { host: host.value, port: Number(port.value) });
  } catch (err) {
    error.textContent = String(err);
    connect.disabled = false;
    connect.textContent = "Connect";
  }
});

document.getElementById("cancel").addEventListener("click", () => getCurrentWindow().close());
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") getCurrentWindow().close();
});
