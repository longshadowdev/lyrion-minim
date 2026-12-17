// The update window: release notes, then download and install progress.
// Checking, downloading and installing happen in Rust (updater.rs).
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;

const $ = (id) => document.getElementById(id);
const install = $("install");
const later = $("later");
const status = $("status");
const progress = $("progress");
const statusBox = $("status-box");

function showInstalling(percent, installing) {
  statusBox.hidden = false;
  install.disabled = true;
  install.textContent = "Installing…";
  later.textContent = "Hide";
  status.classList.remove("error");
  progress.hidden = false;
  if (installing) {
    status.textContent = "Installing, the app will restart…";
    progress.removeAttribute("value");
  } else if (percent == null) {
    status.textContent = "Downloading…";
    progress.removeAttribute("value");
  } else {
    status.textContent = `Downloading… ${percent}%`;
    progress.value = percent;
  }
}

function showError(message) {
  statusBox.hidden = false;
  progress.hidden = true;
  status.textContent = "";
  const text = document.createElement("span");
  text.className = "error";
  text.textContent = `Update failed: ${message} `;
  const link = document.createElement("a");
  link.dataset.link = "releases";
  link.textContent = "Download from GitHub";
  status.append(text, link);
  install.disabled = false;
  install.textContent = "Try Again";
  later.textContent = "Close";
}

invoke("get_update").then((update) => {
  if (!update) {
    $("title").textContent = "No update available";
    $("subtitle").textContent = "Lyrion Minim is up to date.";
    install.hidden = true;
    later.textContent = "Close";
    return;
  }
  $("title").textContent = `Lyrion Minim ${update.version} is available`;
  $("subtitle").textContent =
    `You have ${update.currentVersion}. The player stops while the update installs, then the app restarts.`;
  if (update.notes) {
    renderMarkdown($("notes"), update.notes);
    $("notes").hidden = false;
    $("notes-heading").hidden = false;
  }
  if (update.installing) showInstalling(null, false);
});

install.addEventListener("click", async () => {
  showInstalling(null, false);
  try {
    await invoke("install_update");
  } catch (err) {
    showError(String(err));
  }
});
later.addEventListener("click", () => getCurrentWindow().close());

listen("update-progress", ({ payload }) => showInstalling(payload.percent, payload.installing));
listen("update-error", ({ payload }) => showError(payload));

// --- A small Markdown subset for release notes: paragraphs, headings, bullet
// and numbered lists, **bold**, *italic*, `code` and [links](url) (shown as
// text). It builds DOM nodes, never HTML, so notes can't inject markup.

function renderMarkdown(container, source) {
  container.replaceChildren();
  let paragraph = null;
  let list = null;
  const endBlocks = () => {
    paragraph = null;
    list = null;
  };
  for (const raw of source.replace(/\r\n?/g, "\n").split("\n")) {
    const line = raw.trim();
    if (!line) {
      endBlocks();
      continue;
    }
    const heading = line.match(/^#{1,6}\s+(.*)$/);
    const bullet = line.match(/^[-*+]\s+(.*)$/);
    const numbered = line.match(/^\d+[.)]\s+(.*)$/);
    if (heading) {
      endBlocks();
      container.append(inline("h3", heading[1]));
    } else if (bullet || numbered) {
      const tag = bullet ? "ul" : "ol";
      if (!list || list.tagName.toLowerCase() !== tag) {
        paragraph = null;
        list = document.createElement(tag);
        container.append(list);
      }
      list.append(inline("li", (bullet || numbered)[1]));
    } else if (paragraph) {
      paragraph.append(" ", ...inline("span", line).childNodes);
    } else {
      list = null;
      paragraph = inline("p", line);
      container.append(paragraph);
    }
  }
}

function inline(tag, text) {
  const el = document.createElement(tag);
  const pattern = /\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\([^)]*\)|\*(.+?)\*|_(.+?)_/g;
  let last = 0;
  for (const m of text.matchAll(pattern)) {
    el.append(text.slice(last, m.index));
    const [, bold, code, linkText, italic, italic2] = m;
    if (bold) el.append(styled("strong", bold));
    else if (code) el.append(styled("code", code));
    else if (linkText) el.append(linkText);
    else el.append(styled("em", italic || italic2));
    last = m.index + m[0].length;
  }
  el.append(text.slice(last));
  return el;
}

function styled(tag, text) {
  const el = document.createElement(tag);
  el.textContent = text;
  return el;
}
