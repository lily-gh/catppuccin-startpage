// Desktop-only launcher adapter.
//
// This script is loaded by index.html after the component bundle. In a normal
// browser the Tauri API is absent, so the whole module bails out immediately and
// the original page behaves exactly as before. Inside the Tauri WebView it
// intercepts external navigation (bookmark clicks and search submissions) and
// routes them through the narrow `open_link` Rust command, which spawns Zen in
// private browsing by default.
(() => {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) return; // Normal browser: leave the original page untouched.

  // Tag the document so desktop-only styles (e.g. rounded window corners for the
  // frameless, transparent window) apply without affecting the browser page.
  document.documentElement.setAttribute('data-tauri', '');

  let opening = false;

  /**
   * Dispatch a URL to the Rust `open_link` command, then hide the launcher.
   * A single reentrancy guard prevents a double-launch from rapid input.
   * @param {string} url - Fully-qualified http(s) URL.
   * @param {boolean} privateMode - true opens in Zen private browsing.
   * @returns {Promise<void>}
   */
  async function launchUrl(url, privateMode = true) {
    if (opening) return;
    opening = true;
    try {
      await invoke('open_link', { url, private: privateMode });
      await invoke('hide_launcher_command');
    } catch (error) {
      // Keep the launcher visible and surface the failure. Never fall back to
      // another browser; the Rust side already refuses that.
      showLauncherError(String(error));
    } finally {
      opening = false;
    }
  }

  // Search reuses the component's own engine/URL-building logic. The search
  // component calls this hook (only when present) instead of assigning
  // window.location, so the browser path stays byte-identical.
  window.__LAUNCHER_OPEN__ = (url, privateMode = true) => {
    void launchUrl(url, privateMode);
  };

  /**
   * Find the first anchor with an href in the event's composed path. Using
   * composedPath is essential because the links live inside nested open shadow
   * roots (tabs-list -> search-bar), which a light-DOM target would never reach.
   * @param {Event} event
   * @returns {HTMLAnchorElement|null}
   */
  function anchorFromEvent(event) {
    const path = typeof event.composedPath === 'function' ? event.composedPath() : [];
    for (const node of path) {
      if (node instanceof HTMLAnchorElement && node.href) return node;
    }
    return null;
  }

  // Capture phase so we see the click before the component's own handlers and
  // before the WebView attempts navigation.
  document.addEventListener(
    'click',
    (event) => {
      if (event.defaultPrevented || event.button !== 0) return;
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;

      const link = anchorFromEvent(event);
      if (!link) return;

      // Only external http(s) links are routed to Zen. Anything else
      // (in-page anchors, unsupported schemes) is left to the page.
      let resolved;
      try {
        resolved = new URL(link.href, window.location.href);
      } catch {
        return;
      }
      if (resolved.protocol !== 'http:' && resolved.protocol !== 'https:') return;

      event.preventDefault();
      const privateMode = link.dataset.private !== 'false';
      void launchUrl(resolved.href, privateMode);
    },
    true,
  );

  // Escape hides the launcher. The search overlay also uses Escape to close
  // itself; it stops propagation / is handled there, so this only fires when the
  // keystroke was not already consumed.
  document.addEventListener(
    'keydown',
    (event) => {
      if (event.key === 'Escape' && !event.defaultPrevented) {
        event.preventDefault();
        void invoke('hide_launcher_command');
      }
    },
    true,
  );

  /**
   * Render an error message to a small status element injected into the body.
   * Uses textContent (never innerHTML) so an error string can never inject markup.
   * @param {string} message
   */
  function showLauncherError(message) {
    let el = document.getElementById('launcher-error');
    if (!el) {
      el = document.createElement('div');
      el.id = 'launcher-error';
      el.setAttribute('role', 'alert');
      el.style.cssText = [
        'position:fixed',
        'left:50%',
        'bottom:24px',
        'transform:translateX(-50%)',
        'max-width:80%',
        'padding:10px 16px',
        'border-radius:8px',
        'background:rgba(24,24,37,0.95)',
        'color:#f38ba8',
        "font:500 14px 'Roboto',sans-serif",
        'box-shadow:0 10px 20px rgba(0,0,0,.35)',
        'z-index:2147483647',
        'pointer-events:none',
      ].join(';');
      document.body.appendChild(el);
    }
    el.textContent = message;
    el.style.opacity = '1';
    clearTimeout(showLauncherError._t);
    showLauncherError._t = setTimeout(() => {
      el.style.opacity = '0';
    }, 5000);
  }
})();
