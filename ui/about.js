window.__TAURI__.core.invoke("get_about").then(({ version }) => {
  document.getElementById("version").textContent = version;
});
