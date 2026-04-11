const WebSocket = require("ws");
const http = require("http");

async function fetchJ(url) {
  return new Promise((r, j) => {
    http.get(url, res => {
      let d = ""; res.on("data", c => d += c);
      res.on("end", () => { try { r(JSON.parse(d)); } catch(e) { r(null); } });
    }).on("error", j);
  });
}

async function main() {
  // Open Instacart H-E-B search
  const tab = await fetchJ("http://127.0.0.1:9222/json/new?url=" +
    encodeURIComponent("https://www.instacart.com/store/h-e-b/search/milk"));
  if (!tab) { console.log("NO TAB - Chrome not running?"); return; }

  console.log("Tab opened, waiting 10s for render...");
  await new Promise(r => setTimeout(r, 10000));

  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise(r => ws.on("open", r));

  let id = 1;
  function send(method, params = {}) {
    return new Promise(resolve => {
      const mid = id++;
      ws.send(JSON.stringify({ id: mid, method, params }));
      const handler = d => {
        const msg = JSON.parse(d.toString());
        if (msg.id === mid) { ws.removeListener("message", handler); resolve(msg.result); }
      };
      ws.on("message", handler);
      setTimeout(() => resolve(null), 10000);
    });
  }

  // Get page title
  const title = await send("Runtime.evaluate", { expression: "document.title", returnByValue: true });
  console.log("Title:", title?.result?.value);

  // Scroll down
  await send("Runtime.evaluate", { expression: "window.scrollTo(0, 2000)" });
  await new Promise(r => setTimeout(r, 3000));

  // Count all elements
  const bodyLen = await send("Runtime.evaluate", { expression: "document.body.innerHTML.length", returnByValue: true });
  console.log("Body HTML length:", bodyLen?.result?.value);

  // Try to find product elements with various selectors
  const selectors = [
    'a[href*="/products/"]',
    '[class*="product"]',
    '[class*="Product"]',
    '[class*="item"]',
    '[data-testid]',
    'img[src*="product"]',
    'img[src*="instacart"]',
    '[class*="card"]',
    'li',
  ];

  for (const sel of selectors) {
    const count = await send("Runtime.evaluate", {
      expression: `document.querySelectorAll('${sel}').length`,
      returnByValue: true
    });
    if (count?.result?.value > 0) {
      console.log(`  ${sel}: ${count.result.value}`);
    }
  }

  // Get body text sample
  const text = await send("Runtime.evaluate", {
    expression: "document.body.innerText.substring(0, 800)",
    returnByValue: true
  });
  console.log("\nBody text:", text?.result?.value?.substring(0, 500));

  ws.close();
  await fetchJ("http://127.0.0.1:9222/json/close/" + tab.id).catch(() => {});
}

main().catch(e => console.error("FATAL:", e.message));
