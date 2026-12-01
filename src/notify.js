(() => {
  const post = (message) => window.ipc.postMessage(JSON.stringify(message));
  const live = new Map();
  const nonce = crypto.randomUUID();
  const maxLive = 50;
  let nextId = 0;
  const wellFormed = (text) => (typeof text.toWellFormed === "function" ? text.toWellFormed() : text);

  class WhatsAppNotification {
    static permission = "granted";

    static requestPermission(callback) {
      if (typeof callback === "function") {
        callback("granted");
      }
      return Promise.resolve("granted");
    }

    constructor(title, options = {}) {
      this.title = wellFormed(String(title));
      this.body = options.body === undefined ? "" : wellFormed(String(options.body));
      this.tag = options.tag === undefined ? "" : wellFormed(String(options.tag));
      this.onclick = null;
      this.onclose = null;
      this.onerror = null;
      this.onshow = null;
      this.listeners = {};
      this.id = nextId++;
      if (this.tag !== "") {
        for (const [id, earlier] of live) {
          if (earlier.tag === this.tag) {
            live.delete(id);
          }
        }
      }
      live.set(this.id, this);
      if (live.size > maxLive) {
        live.delete(live.keys().next().value);
      }
      post({ type: "notification", nonce, id: this.id, title: this.title, body: this.body, tag: this.tag });
    }

    addEventListener(type, listener) {
      (this.listeners[type] ||= []).push(listener);
    }

    removeEventListener(type, listener) {
      this.listeners[type] = (this.listeners[type] || []).filter((item) => item !== listener);
    }

    dispatchEvent(event) {
      const handler = this["on" + event.type];
      if (typeof handler === "function") {
        handler.call(this, event);
      }
      (this.listeners[event.type] || []).slice().forEach((listener) => listener.call(this, event));
      return true;
    }

    close() {
      if (live.delete(this.id)) {
        post({ type: "close", nonce, id: this.id, tag: this.tag });
        this.dispatchEvent(new Event("close"));
      }
    }
  }

  window.__whatsappTrayClick = (id, clickNonce) => {
    const notification = live.get(id);
    if (clickNonce === nonce && notification) {
      try {
        notification.dispatchEvent(new Event("click"));
      } finally {
        notification.close();
      }
    }
  };

  Object.defineProperty(window, "Notification", {
    value: WhatsAppNotification,
    configurable: true,
    writable: true,
  });
})();
