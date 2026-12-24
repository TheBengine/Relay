// Tells Relay whether the interface is really on screen.
//
// A fault while the page starts can leave an empty window that only a new
// installer would get rid of. This part comes from the program itself, not
// from the page's files, so it also works when those files are what is broken.
// Page to host: op page.up, page.down and page.error.
(() => {
  'use strict';
  if (window.top !== window || window.__relayHealth) return;
  window.__relayHealth = true;
  const post = (message) => {
    try {
      window.ipc.postMessage(JSON.stringify(message));
    } catch {
      // Nothing to tell it to.
    }
  };

  // The interface's own "Failed to start" and "The app crashed" screens. They
  // have buttons, but none of them gets a person a working version.
  const FAILED = ['app.bootstrap-error-screen', 'index.bootstrap-error-screen', 'app.error-fallback']
    .map((mark) => `[data-flx^="${mark}"]`).join(',');
  const failed = () => document.querySelector(FAILED) !== null;

  // Something a person can use: a button, a link or a field with a size.
  // An empty page and a page that only waits have none. The picture of the last
  // screen, which stands there until the interface starts, has all of them and
  // none works: it must not count.
  const PICTURE = '#fluxer-boot-frame, #fluxer-boot-shell';
  const usable = () => {
    const found = document.querySelectorAll('button, a[href], input, textarea, [role="button"], [role="textbox"], [role="treeitem"], [role="link"]');
    let looked = 0;
    for (const element of found) {
      if (element.closest(PICTURE)) continue;
      const box = element.getBoundingClientRect();
      if (box.width > 0 && box.height > 0) return true;
      if (++looked >= 200) break;
    }
    return false;
  };

  let up = false;
  let same = 0;
  let broken = 0;
  const look = () => {
    broken = failed() ? broken + 1 : 0;
    if (broken > 0) {
      same = 0;
      // Seen three times in a row it stays. Said once.
      if (broken === 3) {
        up = false;
        post({ op: 'page.down' });
      }
      return;
    }
    const now = usable();
    same = now === up ? 0 : same + 1;
    // Seen twice in a row it is up; gone for six looks it is down. A window
    // of its own size zero (hidden) has no boxes and says nothing.
    if (innerWidth > 1 && innerHeight > 1 && same >= (up ? 6 : 2)) {
      up = now;
      same = 0;
      post({ op: up ? 'page.up' : 'page.down' });
    }
  };
  setInterval(look, 1000);

  // Faults: Relay keeps the kind and the place, never free text.
  let told = 0;
  const tell = (error) => {
    if (told >= 20 || !(error instanceof Error)) return;
    told += 1;
    const place = /(https?:\/\/[^\s)]+:\d+:\d+)/.exec(String(error.stack || ''));
    post({
      op: 'page.error',
      kind: String(error.name || 'Error').slice(0, 60),
      message: String(error.message || '').slice(0, 300),
      source: place ? place[1].slice(0, 300) : '',
    });
  };
  addEventListener('error', (event) => tell(event.error));
  addEventListener('unhandledrejection', (event) => tell(event.reason));
  // React reports a part that failed to draw only here.
  const logged = console.error;
  console.error = function (...parts) {
    for (const part of parts) tell(part);
    return logged.apply(this, parts);
  };
})();
