let active = false;

export function openAuthPopup(url, accepts, reply) {
    if (active) {
        reply(3, "an authorization session is already open");
        return;
    }
    const width = 520, height = 680;
    let popup;
    try {
        const left = window.screenX + Math.round((window.outerWidth - width) / 2);
        const top = window.screenY + Math.round((window.outerHeight - height) / 2);
        popup = window.open(url, "_blank", `popup,width=${width},height=${height},left=${left},top=${top}`);
    } catch {
        reply(2, undefined);
        return;
    }
    if (!popup) {
        reply(2, undefined);
        return;
    }

    active = true;
    const origin = window.location.origin;
    let state;
    try { state = new URL(url).searchParams.get("state"); } catch { state = null; }
    const storageKey = state ? `hobel-auth:${state}` : null;
    const interval = window.setInterval(() => {
        if (popup.closed) finish(1);
    }, 250);

    function finish(status, value) {
        if (!active) return;
        active = false;
        window.clearInterval(interval);
        window.removeEventListener("message", onMessage);
        window.removeEventListener("storage", onStorage);
        window.removeEventListener("pagehide", onPageHide);
        try { popup.close(); } catch { /* The browser owns whether it can close. */ }
        reply(status, value);
    }

    function callback(value) {
        if (typeof value === "string" && accepts(value)) finish(0, value);
    }

    function onMessage(event) {
        if (event.origin === origin && event.source === popup && event.data?.type === "hobel-auth") {
            callback(event.data.url);
        }
    }

    function onStorage(event) {
        if (storageKey === null || event.key !== storageKey) return;
        const value = event.newValue;
        if (typeof value !== "string" || !accepts(value)) return;
        try {
            if (event.storageArea !== window.localStorage || new URL(value).searchParams.get("state") !== state) return;
            window.localStorage.removeItem(storageKey);
        } catch { return; }
        finish(0, value);
    }

    function onPageHide() { finish(1); }

    window.addEventListener("message", onMessage);
    window.addEventListener("storage", onStorage);
    window.addEventListener("pagehide", onPageHide);
}
