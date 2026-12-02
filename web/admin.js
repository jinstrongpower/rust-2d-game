// Dark Quota — Real-Time Developer Admin Dashboard (Method A gated)
const STORAGE_KEY = "dark_quota_admin_config_v1";

const TABS = [
  {
    id: "vision",
    label: "Vision",
    sections: [
      {
        title: "Vision & Horror",
        controls: [
          { path: ["lighting", "darknessAlpha"], label: "Darkness Alpha", min: 0, max: 1, step: 0.01 },
          { path: ["lighting", "flashlightRadius"], label: "Flashlight Radius", min: 40, max: 450, step: 5 },
          { path: ["lighting", "flashlightAngleDeg"], label: "Flashlight Angle", min: 15, max: 180, step: 1, suffix: "°" },
          { path: ["lighting", "ambientRadius"], label: "Ambient Radius", min: 10, max: 180, step: 2 },
          { path: ["lighting", "flickerIntensity"], label: "Flicker Intensity", min: 0, max: 1, step: 0.01 },
          { path: ["lighting", "heartbeatDistance"], label: "Heartbeat Dist", min: 40, max: 350, step: 5 },
        ],
      },
    ],
  },
  {
    id: "ai",
    label: "Noise & AI",
    sections: [
      {
        title: "Noise",
        controls: [
          { path: ["noise", "walkRadius"], label: "Walk Radius", min: 0, max: 200, step: 5 },
          { path: ["noise", "sprintRadius"], label: "Sprint Radius", min: 20, max: 320, step: 5 },
          { path: ["noise", "attackRadius"], label: "Attack Radius", min: 20, max: 320, step: 5 },
          { path: ["noise", "throwRadius"], label: "Throw Radius", min: 40, max: 380, step: 5 },
          { path: ["noise", "decayPerSec"], label: "Decay / sec", min: 20, max: 300, step: 5 },
        ],
      },
      {
        title: "AI & Spawns",
        controls: [
          { path: ["ai", "hearingSensitivity"], label: "Hearing Sensitivity", min: 0.2, max: 3.0, step: 0.05 },
          { path: ["ai", "monsterSpeed"], label: "Monster Speed", min: 20, max: 200, step: 2 },
          { path: ["ai", "bossSpeed"], label: "Boss Speed", min: 20, max: 180, step: 2 },
          { path: ["ai", "freezeOnLight"], label: "Freeze On Light", type: "toggle" },
          { path: ["ai", "fleeOnLight"], label: "Flee On Light", type: "toggle" },
          { path: ["ai", "allyBotCount"], label: "Ally Bot Count", min: 0, max: 6, step: 1, int: true },
          { path: ["ai", "monsterCount"], label: "Monster Count", min: 0, max: 20, step: 1, int: true },
          { path: ["ai", "includeMidBoss"], label: "Include Mid-Boss", type: "toggle" },
        ],
      },
    ],
  },
  {
    id: "extraction",
    label: "Player",
    sections: [
      {
        title: "Extraction",
        controls: [
          { path: ["extraction", "roundDurationSec"], label: "Round Duration", min: 20, max: 300, step: 5, int: true, suffix: "s" },
          { path: ["extraction", "quotaTarget"], label: "Quota Target", min: 50, max: 2000, step: 25, int: true },
          { path: ["extraction", "lootCount"], label: "Loot Count", min: 1, max: 40, step: 1, int: true },
          { path: ["extraction", "lootBaseValue"], label: "Loot Base Value", min: 10, max: 300, step: 5, int: true },
          { path: ["extraction", "zoneRadius"], label: "Zone Radius", min: 20, max: 120, step: 2, int: true },
        ],
      },
      {
        title: "Player",
        controls: [
          { path: ["player", "speed"], label: "Move Speed", min: 60, max: 320, step: 5 },
          { path: ["player", "sprintMultiplier"], label: "Sprint Multiplier", min: 1.0, max: 2.5, step: 0.05, suffix: "x" },
          { path: ["player", "carrySlowPerItem"], label: "Carry Slow / Item", min: 0, max: 0.35, step: 0.01 },
          { path: ["player", "maxCarry"], label: "Max Carry", min: 1, max: 10, step: 1, int: true },
          { path: ["player", "reviveSec"], label: "Revive Time", min: 0.5, max: 10, step: 0.25, suffix: "s" },
          { path: ["player", "godMode"], label: "God Mode", type: "toggle" },
        ],
      },
    ],
  },
  { id: "qa", label: "QA" },
];

const PRESETS = [
  { name: "Default", patch: null },
  {
    name: "Pitch Black Horror",
    patch: {
      lighting: { darknessAlpha: 0.98, flashlightRadius: 145, flashlightAngleDeg: 40, ambientRadius: 24, flickerIntensity: 0.4, heartbeatDistance: 190 },
      ai: { hearingSensitivity: 1.4, freezeOnLight: true, fleeOnLight: false },
    },
  },
  {
    name: "Chaos Friendslop",
    patch: {
      ai: { allyBotCount: 3, monsterCount: 10, monsterSpeed: 108, bossSpeed: 84, includeMidBoss: true, freezeOnLight: false, fleeOnLight: false },
      extraction: { lootCount: 22, quotaTarget: 750 },
    },
  },
  {
    name: "Speedrun",
    patch: {
      player: { speed: 210, sprintMultiplier: 1.75, carrySlowPerItem: 0.05, reviveSec: 1.25 },
      extraction: { roundDurationSec: 60, quotaTarget: 450 },
    },
  },
];

function clone(obj) {
  return JSON.parse(JSON.stringify(obj));
}

function deepMerge(base, override) {
  const out = clone(base);
  if (!override || typeof override !== "object") return out;
  for (const [k, v] of Object.entries(override)) {
    if (v && typeof v === "object" && !Array.isArray(v) && out[k] && typeof out[k] === "object") {
      out[k] = { ...out[k], ...v };
    } else if (v !== undefined) {
      out[k] = v;
    }
  }
  return out;
}

function encodeBase64Url(str) {
  const bytes = new TextEncoder().encode(str);
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

async function copyText(text) {
  if (navigator.clipboard?.writeText) {
    await navigator.clipboard.writeText(text);
    return;
  }
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.style.position = "fixed";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  ta.select();
  document.execCommand("copy");
  ta.remove();
}

function ensureStylesheet() {
  if (document.getElementById("dq-admin-stylesheet")) return;
  const link = document.createElement("link");
  link.id = "dq-admin-stylesheet";
  link.rel = "stylesheet";
  link.href = "./admin.css";
  document.head.appendChild(link);
}

function formatVal(val, ctrl) {
  if (typeof val !== "number") return String(val ?? "");
  const decimals = ctrl.int ? 0 : ctrl.step < 0.1 ? 2 : ctrl.step < 1 ? 1 : 0;
  return `${val.toFixed(decimals)}${ctrl.suffix || ""}`;
}

export function initAdminDashboard({ getConfig, applyRuntimeConfig, wasm, resetConfig }) {
  if (document.getElementById("dq-admin-root")) return;
  ensureStylesheet();

  const defaultSnapshot = clone(getConfig());
  const params = new URLSearchParams(window.location.search);
  const hasTuneParam = params.has("tune");

  if (!hasTuneParam) {
    try {
      const savedRaw = localStorage.getItem(STORAGE_KEY);
      if (savedRaw) {
        const merged = deepMerge(getConfig(), JSON.parse(savedRaw));
        applyRuntimeConfig(merged);
      }
    } catch {
      localStorage.removeItem(STORAGE_KEY);
    }
  }

  let activeTab = "vision";
  let isOpen = false;
  let toastTimer = null;

  const root = document.createElement("div");
  root.id = "dq-admin-root";
  root.className = "dq-admin-root";

  const pill = document.createElement("button");
  pill.type = "button";
  pill.className = "dq-admin-pill";
  pill.title = "Toggle Admin Dashboard (Ctrl+Shift+D)";
  pill.innerHTML = `<span class="dq-admin-pill-dot"></span><span>ADMIN</span>`;

  const panel = document.createElement("aside");
  panel.className = "dq-admin-panel is-hidden";

  const header = document.createElement("div");
  header.className = "dq-admin-header";
  header.innerHTML = `<span class="dq-admin-title">Dark Quota Tuner</span><span class="dq-admin-kbd">Ctrl+Shift+D</span>`;

  const tabBar = document.createElement("div");
  tabBar.className = "dq-admin-tabs";

  const body = document.createElement("div");
  body.className = "dq-admin-body";

  const footer = document.createElement("div");
  footer.className = "dq-admin-footer";

  const toast = document.createElement("div");
  toast.className = "dq-admin-toast";

  panel.append(header, tabBar, body, footer);
  root.append(pill, panel, toast);
  document.body.appendChild(root);

  function showToast(msg) {
    toast.textContent = msg;
    toast.classList.add("is-visible");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.classList.remove("is-visible"), 1900);
  }

  function persistAndApply(nextCfg) {
    applyRuntimeConfig(nextCfg);
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(nextCfg));
    } catch {
      // Ignore quota/storage restrictions
    }
  }

  function setOpen(next) {
    isOpen = next;
    panel.classList.toggle("is-hidden", !isOpen);
    if (isOpen) renderBody();
  }

  function renderTabs() {
    tabBar.innerHTML = "";
    for (const tab of TABS) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `dq-admin-tab${tab.id === activeTab ? " is-active" : ""}`;
      btn.textContent = tab.label;
      btn.addEventListener("click", () => {
        activeTab = tab.id;
        renderTabs();
        renderBody();
      });
      tabBar.appendChild(btn);
    }
  }

  function renderControl(ctrl, cfg) {
    const [sec, key] = ctrl.path;
    const currentVal = cfg?.[sec]?.[key];

    if (ctrl.type === "toggle") {
      const row = document.createElement("label");
      row.className = "dq-admin-row-inline";
      row.innerHTML = `<span class="dq-admin-label">${ctrl.label}</span>
        <span class="dq-admin-switch"><input type="checkbox" ${currentVal ? "checked" : ""}><span class="dq-admin-switch-track"></span></span>`;
      const input = row.querySelector("input");
      input.addEventListener("change", () => {
        const next = clone(getConfig());
        next[sec] = { ...(next[sec] || {}), [key]: input.checked };
        persistAndApply(next);
      });
      return row;
    }

    const row = document.createElement("div");
    row.className = "dq-admin-row";
    const labelLine = document.createElement("div");
    labelLine.className = "dq-admin-label-line";
    const lbl = document.createElement("span");
    lbl.className = "dq-admin-label";
    lbl.textContent = ctrl.label;
    const valEl = document.createElement("span");
    valEl.className = "dq-admin-val";
    valEl.textContent = formatVal(currentVal, ctrl);
    labelLine.append(lbl, valEl);

    const input = document.createElement("input");
    input.type = "range";
    input.className = "dq-admin-range";
    input.min = String(ctrl.min);
    input.max = String(ctrl.max);
    input.step = String(ctrl.step);
    input.value = String(currentVal ?? ctrl.min);
    input.addEventListener("input", () => {
      const parsed = ctrl.int ? parseInt(input.value, 10) : parseFloat(input.value);
      valEl.textContent = formatVal(parsed, ctrl);
      const next = clone(getConfig());
      next[sec] = { ...(next[sec] || {}), [key]: parsed };
      persistAndApply(next);
    });

    row.append(labelLine, input);
    return row;
  }

  function renderQaTab() {
    const actTitle = document.createElement("div");
    actTitle.className = "dq-admin-section";
    actTitle.textContent = "Live WASM Actions";

    const actGrid = document.createElement("div");
    actGrid.className = "dq-admin-grid-2";
    const actions = [
      { label: "Spawn Loot", fn: () => wasm?.spawn_loot_now?.(), msg: "Spawned loot" },
      { label: "Spawn Monster", fn: () => wasm?.spawn_monster_now?.(), msg: "Spawned monster" },
      { label: "Clear Monsters", fn: () => wasm?.clear_monsters?.(), msg: "Cleared monsters", danger: true },
      { label: "Reset Round", fn: () => wasm?.reset_round?.(), msg: "Round reset", danger: true },
    ];
    for (const a of actions) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `dq-admin-btn${a.danger ? " dq-admin-btn-danger" : ""}`;
      btn.textContent = a.label;
      btn.addEventListener("click", () => {
        a.fn();
        showToast(a.msg);
      });
      actGrid.appendChild(btn);
    }

    const presetTitle = document.createElement("div");
    presetTitle.className = "dq-admin-section";
    presetTitle.textContent = "One-Click Presets";

    const chips = document.createElement("div");
    chips.className = "dq-admin-chips";
    for (const p of PRESETS) {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = "dq-admin-chip";
      chip.textContent = p.name;
      chip.addEventListener("click", () => {
        const next = p.patch ? deepMerge(defaultSnapshot, p.patch) : clone(defaultSnapshot);
        persistAndApply(next);
        showToast(`Preset: ${p.name}`);
      });
      chips.appendChild(chip);
    }

    body.append(actTitle, actGrid, presetTitle, chips);
  }

  function renderBody() {
    body.innerHTML = "";
    const tab = TABS.find((t) => t.id === activeTab);
    if (!tab) return;
    if (tab.id === "qa") {
      renderQaTab();
      return;
    }
    const cfg = getConfig();
    for (const sec of tab.sections) {
      const title = document.createElement("div");
      title.className = "dq-admin-section";
      title.textContent = sec.title;
      body.appendChild(title);
      for (const ctrl of sec.controls) {
        body.appendChild(renderControl(ctrl, cfg));
      }
    }
  }

  const footerActions = [
    {
      label: "Copy config.json",
      onClick: async () => {
        await copyText(JSON.stringify(getConfig(), null, 2));
        showToast("Copied config.json");
      },
    },
    {
      label: "Download config.json",
      onClick: () => {
        const blob = new Blob([JSON.stringify(getConfig(), null, 2) + "\n"], { type: "application/json" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = "config.json";
        a.click();
        URL.revokeObjectURL(url);
        showToast("Downloaded config.json");
      },
    },
    {
      label: "Share Tuning Link",
      onClick: async () => {
        const encoded = encodeBase64Url(JSON.stringify(getConfig()));
        const url = new URL(window.location.href);
        url.searchParams.set("tune", encoded);
        await copyText(url.toString());
        showToast("Copied ?tune= link");
      },
    },
    {
      label: "Reset Defaults",
      danger: true,
      onClick: async () => {
        localStorage.removeItem(STORAGE_KEY);
        if (resetConfig) {
          await resetConfig();
        } else {
          applyRuntimeConfig(clone(defaultSnapshot));
        }
        renderBody();
        showToast("Reset to defaults");
      },
    },
  ];

  for (const fa of footerActions) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `dq-admin-btn${fa.danger ? " dq-admin-btn-danger" : ""}`;
    btn.textContent = fa.label;
    btn.addEventListener("click", () => {
      Promise.resolve(fa.onClick()).catch(() => showToast("Action failed"));
    });
    footer.appendChild(btn);
  }

  pill.addEventListener("click", () => setOpen(!isOpen));

  // Prevent panel pointer events from triggering game canvas clicks/touches
  panel.addEventListener("pointerdown", (e) => e.stopPropagation());
  pill.addEventListener("pointerdown", (e) => e.stopPropagation());

  window.addEventListener("keydown", (e) => {
    if ((e.ctrlKey && e.shiftKey && e.code === "KeyD") || e.code === "F9") {
      e.preventDefault();
      setOpen(!isOpen);
    }
  });

  renderTabs();
  return { open: () => setOpen(true), close: () => setOpen(false), refresh: renderBody };
}
