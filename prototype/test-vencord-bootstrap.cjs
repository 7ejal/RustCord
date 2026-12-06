const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const assert = require("node:assert/strict");
const source = fs.readFileSync(path.join(__dirname, "../apps/rustcord/src/vencord_bootstrap.js"), "utf8");
const fixture = 'var Vencord = { ready: true }; Object.defineProperty(unsafeWindow, "Vencord", {get: () => Vencord});';
const js = source.replace("__RUSTCORD_VENCORD_CSS__", JSON.stringify("body{}"))
    .replace("__RUSTCORD_VENCORD_SCRIPT__", fixture);
for (const [origin, top, expected] of [
    ["https://discord.com", true, true],
    ["https://evil.test", true, false],
    ["https://discord.com", false, false],
    ["http://discord.com", true, false],
]) {
    const window = {};
    window.top = top ? window : {};
    vm.runInNewContext(js, {window, location: {origin}});
    assert.equal(Boolean(window.Vencord?.ready), expected);
    assert.equal(window._vcUserScriptRendererCss, expected ? "body{}" : undefined);
}
console.log("4 bootstrap scope/origin/frame checks passed");
