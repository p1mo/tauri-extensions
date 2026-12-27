(() => {
  if (window !== window.top) return;
  const os = "__EXT_OS__";
  function setup() {
    document.documentElement.dataset.extPlatform = os;
    if (os === "android" || os === "ios") {
      const style = document.createElement("style");
      style.textContent = `
        [safe-area] { box-sizing:border-box; padding:env(safe-area-inset-top,0px)
          env(safe-area-inset-right,0px) env(safe-area-inset-bottom,0px) env(safe-area-inset-left,0px); }
        [window-drag] { touch-action:manipulation; }
        [snaplayouts],[data-snaplayouts],[window-action],.native-region { display:none!important; }
      `;
      document.head.append(style);
      // Android IMEs may shrink only the visual viewport.
      if (os === "android" && window.visualViewport) {
        const update = () => document.documentElement.style.setProperty(
          "--ext-visible-height", window.visualViewport.height + "px");
        window.visualViewport.addEventListener("resize",update);
        update();
      }
      return;
    }
    const invoke = (action) => window.__TAURI_INTERNALS__
      .invoke("plugin:tauri-extensions|window_action", {action}).catch(console.error);
    const snap = "[snaplayouts],[data-snaplayouts]";
    const controls = snap + ",[window-drag],[data-window-drag],[window-action]";
    let menu, anchor;
    function close() {
      menu?.remove();
      menu = anchor = null;
    }
    function position() {
      if (!menu) return;
      if (!anchor.isConnected) return close();
      const r = anchor.getBoundingClientRect();
      const x = r.left + (r.width - menu.offsetWidth) / 2;
      menu.style.left = Math.max(0, Math.min(x, innerWidth - menu.offsetWidth)) + "px";
      menu.style.top = Math.max(0, r.bottom + 6 + menu.offsetHeight <= innerHeight
        ? r.bottom + 6 : r.top - menu.offsetHeight - 6) + "px";
    }
    function show(target) {
      close();
      anchor = target;
      menu = document.createElement("div");
      menu.setAttribute("role","group");
      menu.setAttribute("aria-label","Window layouts");
      menu.style.cssText = "position:fixed;display:flex;gap:6px;max-width:100vw;box-sizing:border-box;padding:8px;background:#202733;border:1px solid #536073;border-radius:12px;box-shadow:0 6px 24px #0005;z-index:2147483647";
      for (const [action,label,icon] of [["left","Left half","◧"],["maximize","Maximize or restore","□"],["right","Right half","◨"]]) {
        const b = document.createElement("button");
        b.type = "button";
        b.title = label;
        b.setAttribute("aria-label",label);
        b.textContent = icon;
        b.style.cssText = "width:46px;height:40px;padding:0;border:0;border-radius:6px;background:#37475b;color:white;font:24px system-ui;cursor:pointer";
        b.onclick = () => { close(); invoke(action); };
        menu.append(b);
      }
      document.body.append(menu);
      position();
      menu.firstChild.focus();
    }
    document.addEventListener("pointerdown", e => {
      if (!e.isTrusted || e.button !== 0) return;
      if (menu?.contains(e.target)) return;
      close();
      const el = e.target.closest(controls);
      if (!el || el.matches(snap + ",[window-action]")) return;
      const child = e.target.closest("a,button,input,textarea,select,[contenteditable=true]");
      if (child && child !== el && el.contains(child)) return;
      e.preventDefault();
      invoke("drag");
    },true);
    document.addEventListener("click", e => {
      const control = e.target.closest("[window-action]");
      if (e.isTrusted && control) {
        const action = control.getAttribute("window-action");
        if (["minimize","maximize","close"].includes(action)) {
          e.preventDefault();
          invoke(action);
        }
        return;
      }
      const el = e.target.closest(snap);
      if (!e.isTrusted || !el) return;
      e.preventDefault();
      if (native && el.getAttribute("snaplayouts") !== "picker") invoke("maximize");
      else show(el);
    },true);
    document.addEventListener("dblclick",e => {
      if (e.isTrusted && e.target.closest(controls)?.matches("[window-drag],[data-window-drag]") &&
          !e.target.closest("button,a,input,textarea,select")) invoke("maximize");
    });
    document.addEventListener("keydown", e => {
      if (e.key === "Escape" && menu) { anchor.focus(); close(); }
    });
    addEventListener("blur",close);
    addEventListener("scroll",position,true);
    addEventListener("resize",position);
    // The optional Windows plugin installs a real HTMAXBUTTON child window.
    // Follow layout changes, including CSS transforms and scrolling.
    let native = false, previous = "", active;
    const selector = "[snaplayouts]:not([snaplayouts=picker]),[data-snaplayouts]";
    document.addEventListener("pointerover",e => {
      const el = e.target.closest(selector);
      if (el) active = el;
    });
    function sync() {
      if (!window.snapLayout || os !== "windows") return;
      if (!active?.isConnected || !active.matches(selector)) active = document.querySelector(selector);
      const r = active?.getBoundingClientRect();
      const bounds = r && r.width && r.height && r.bottom > 0 && r.right > 0 &&
        r.left < innerWidth && r.top < innerHeight && getComputedStyle(active).visibility === "visible"
        ? {x:Math.round(r.left),y:Math.round(r.top),width:Math.round(r.width),height:Math.round(r.height)} : null;
      const key = bounds ? JSON.stringify(bounds) : "";
      if (previous !== key) {
        previous = key;
        window.__TAURI_INTERNALS__.invoke("plugin:snap-layout|" +
          (bounds ? "update_snap_bounds" : "detach_snap_bounds"),bounds || {})
          .then(() => { native = !!bounds; }).catch(err => { native = false; console.warn(err); });
      }
      if (active) requestAnimationFrame(sync);
      else whenTargetAppears(sync);
    }
    function whenTargetAppears(callback) {
      if (document.querySelector(selector)) return callback();
      const observer = new MutationObserver(() => {
        if (!document.querySelector(selector)) return;
        observer.disconnect();
        callback();
      });
      observer.observe(document.documentElement,{subtree:true,childList:true,attributes:true,
        attributeFilter:["snaplayouts","data-snaplayouts"]});
    }
    if (os === "windows") addEventListener("load",() => {
      if (!window.snapLayout?.detach) return;
      // Disable the plugin's single-ID observer before managing dynamic attributes.
      whenTargetAppears(() => window.snapLayout.detach().then(sync).catch(console.warn));
    },{once:true});
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded",setup,{once:true});
  else setup();
})();
