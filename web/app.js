// Hinoki browser runtime demo.
// Build first:  ./web/build.ps1   (cargo build --target wasm32-unknown-unknown + wasm-bindgen)
// Serve:        python web/serve.py   then open http://127.0.0.1:8000/
import init, {
  hinoki_start, hinoki_set_tree, hinoki_load_font, hinoki_apply_patch, hinoki_events,
  hinoki_dump_tree, hinoki_ax_tree, hinoki_stats,
} from "./pkg/hinoki.js";

const status = (msg) => { document.getElementById("status").textContent = msg; };

// A small declarative tree: same Node schema as the Python / Rust API.
const tree = {
  id: "root", role: "column", padding: 24, gap: 12, bg: [0.957, 0.965, 0.980, 1],
  children: [
    { id: "title", role: "text", label: "Hinoki · 浏览器 wasm 运行时", font_size: 22,
      height: 34, fg: [0.078, 0.118, 0.200, 1] },
    { id: "sub", role: "text", label: "同一棵语义树 → 同一份显示列表 → WebGPU/WebGL canvas",
      font_size: 14, fg: [0.294, 0.345, 0.439, 1] },
    { id: "card", role: "column", padding: 16, gap: 10, bg: [1, 1, 1, 1], radius: 10,
      children: [
        { id: "count", role: "text", label: "点击次数：0", font_size: 16,
          fg: [0.122, 0.165, 0.251, 1] },
        { id: "actions", role: "row", gap: 10, children: [
          { id: "inc", role: "button", label: "点我 +1", width: 120, height: 36,
            radius: 8, bg: [0.129, 0.431, 0.918, 1], fg: [1, 1, 1, 1] },
          { id: "reset", role: "button", label: "重置", width: 100, height: 36,
            radius: 8, bg: [0.898, 0.914, 0.949, 1], fg: [0.2, 0.255, 0.361, 1] },
        ]},
        { id: "name", role: "input", value: "可直接键入文本", width: 280, height: 34 },
      ]},
    { id: "btns", role: "row", gap: 8, children: [
      { id: "b1", role: "checkbox", label: "启用某选项", value: "0", width: 160, height: 26 },
      { id: "b2", role: "switch", label: "开关", value: "1", width: 120, height: 26 },
    ]},
  ],
};

let count = 0;
let started = false;

async function pump() {
  const raw = hinoki_events();
  let events = [];
  try { events = JSON.parse(raw); } catch (_) {}
  for (const ev of events) {
    if (ev.type === "click" && ev.id === "inc") count += 1;
    if (ev.type === "click" && ev.id === "reset") count = 0;
    if (ev.type === "click" && ev.id === "b1") {
      ev.next = "1";
    }
  }
  if (events.some((e) => e.type === "click" && (e.id === "inc" || e.id === "reset"))) {
    await hinoki_apply_patch(JSON.stringify({
      tx: "counter",
      ops: [{ op: "set_label", id: "count", label: `点击次数：${count}` }],
    }));
  }
  status(`已连接 · 语义节点 ${JSON.parse(hinoki_dump_tree(true)).children.length}+ · 事件轮询中`);
  requestAnimationFrame(pump);
}

async function main() {
  try {
    await init();
    // Browsers have no system font directory: register a bundled Latin font
    // before starting so cosmic-text can shape text. Register a CJK font the
    // same way (hinoki_load_font) to render Chinese/Japanese/Korean glyphs.
    try {
      const resp = await fetch("./fonts/Roboto-Regular.ttf");
      if (resp.ok) hinoki_load_font(new Uint8Array(await resp.arrayBuffer()));
      else console.warn("font fetch failed:", resp.status);
    } catch (err) {
      console.warn("font fetch failed:", err);
    }
    await hinoki_start(JSON.stringify(tree));
    if (!started) { started = true; requestAnimationFrame(pump); }
    // Small automation hooks for the browser end-to-end test (web/e2e.py).
    // They wrap the same wasm exports the page itself uses.
    window.hinokiTest = {
      dumpTree: (compact = true) => JSON.parse(hinoki_dump_tree(compact)),
      axTree: () => JSON.parse(hinoki_ax_tree()),
      stats: () => JSON.parse(hinoki_stats()),
      events: () => JSON.parse(hinoki_events()),
      applyPatch: (req) => hinoki_apply_patch(typeof req === "string" ? req : JSON.stringify(req)),
      setTree: (tree) => hinoki_set_tree(typeof tree === "string" ? tree : JSON.stringify(tree)),
    };
  } catch (err) {
    console.error(err);
    status(`启动失败：${err}`);
  }
}

main();
