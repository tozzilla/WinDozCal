// Avvia l'app indicata, legge la finestra via DevTools Protocol e salva uno screenshot.
// Uso: node smoke.mjs <percorso di windozcal.exe> <screenshot.png>
import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

const [exe, shot] = process.argv.slice(2);
const PORT = 9333; // impostata dal workflow con la policy di WebView2
const app = spawn(exe, [], { stdio: "inherit" });
let exited = null;
app.on("exit", (code) => (exited = code ?? "signal"));
app.on("error", (e) => (exited = e.message));

async function main() {
  let page;
  for (let i = 0; i < 60 && !page; i++) {
    await sleep(1000);
    if (exited !== null) throw new Error(`the app exited early: ${exited}`);
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      page = list.find((p) => p.type === "page");
    } catch {
      // WebView2 non è ancora in ascolto
    }
  }
  if (!page) throw new Error("no WebView2 page after 60 s");

  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, ko) => ((ws.onopen = ok), (ws.onerror = ko)));
  let id = 0;
  const waiting = new Map();
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    waiting.get(msg.id)?.(msg);
    waiting.delete(msg.id);
  };
  const send = (method, params = {}) =>
    new Promise((ok) => {
      waiting.set(++id, ok);
      ws.send(JSON.stringify({ id, method, params }));
    });
  const evaluate = async (expression) =>
    (await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }))
      .result.result.value;

  let text = "";
  for (let i = 0; i < 30 && text.length < 50; i++) {
    await sleep(1000);
    text = (await evaluate("document.getElementById('root')?.innerText ?? ''")) ?? "";
  }
  console.log("User agent:", await evaluate("navigator.userAgent"));
  console.log("Window text:", text.slice(0, 400).replace(/\s+/g, " "));
  // Primo avvio: si entra nel calendario senza account (profilo nuovo, UI in inglese).
  const clicked = await evaluate(
    `(() => { const b = [...document.querySelectorAll("button")]
      .find((b) => b.innerText.includes("Use without an account")); b?.click(); return !!b; })()`,
  );
  let calendar = "";
  for (let i = 0; i < 15 && !/Today/.test(calendar); i++) {
    await sleep(1000);
    calendar = (await evaluate("document.getElementById('root')?.innerText ?? ''")) ?? "";
  }
  console.log("Calendar text:", calendar.slice(0, 300).replace(/\s+/g, " "));
  const png = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(shot, Buffer.from(png.result.data, "base64"));
  ws.close();
  if (text.length < 50) throw new Error("the window is empty");
  if (!clicked) throw new Error("the first-run button is missing");
  if (!/Today/.test(calendar)) throw new Error("the calendar did not open");
  if (exited !== null) throw new Error(`the app exited: ${exited}`);
}

let failed = false;
try {
  await main();
  console.log("Smoke test passed");
} catch (e) {
  failed = true;
  console.error("Smoke test failed:", e.message ?? e);
}
app.kill();
process.exit(failed ? 1 : 0);
