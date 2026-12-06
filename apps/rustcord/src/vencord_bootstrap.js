// The official userscript gets its own lexical scope, not native IPC.
// This adapter deliberately does not bypass the web engine's CORS policy.
if (window.top === window && location.origin === "https://discord.com") {
    (() => {
    const unsafeWindow = window;
    function GM_xmlhttpRequest(options) {
        const controller = new AbortController();
        let timer;
        if (Number.isFinite(options.timeout) && options.timeout > 0) {
            timer = setTimeout(() => {
                controller.abort();
                if (options.ontimeout) options.ontimeout();
            }, Math.min(options.timeout, 60000));
        }
        Promise.resolve().then(async () => {
            const url = new URL(options.url, location.href);
            if (url.protocol !== "https:" || url.username || url.password)
                throw new Error("Only HTTPS web requests are allowed");
            const response = await fetch(url, {
                method: options.method || "GET",
                headers: options.headers,
                body: options.data,
                credentials: "omit",
                redirect: "error",
                signal: controller.signal
            });
            const body = await response.blob();
            const headers = Array.from(response.headers.entries()).map(pair => pair.join(": ")).join("\r\n");
            if (options.onload) options.onload({
                response: body, status: response.status,
                statusText: response.statusText, responseHeaders: headers,
                finalUrl: response.url
            });
        }).catch(error => {
            if (!controller.signal.aborted && options.onerror) options.onerror(error);
        }).finally(() => clearTimeout(timer));
        return { abort() { controller.abort(); if (options.onabort) options.onabort(); } };
    }
    window._vcUserScriptRendererCss = __RUSTCORD_VENCORD_CSS__;
    __RUSTCORD_VENCORD_SCRIPT__
    })();
}
