// Links in the local pages name a destination (data-link) that Rust maps to a
// URL and opens in the browser. Escape closes the window.
const { invoke: invokeLink } = window.__TAURI__.core;

document.addEventListener("click", (e) => {
  const link = e.target.closest("a[data-link]");
  if (!link) return;
  e.preventDefault();
  invokeLink("open_link", { link: link.dataset.link }).catch((err) => console.error(err));
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") window.__TAURI__.window.getCurrentWindow().close();
});
