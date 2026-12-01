(() => {
  const post = (message) => window.ipc.postMessage(JSON.stringify(message));
  const live = new Map();
  const nonce = crypto.randomUUID();
  const maxLive = 50;
  let nextId = 0;

  class WhatsAppNotification {
    static permission = "granted";

    static requestPermission(callback) {
      if (typeof callback === "function") {
        callback("granted");
      }
      return Promise.resolve("granted");
    }

    constructor(title, options = {}) {
      this.title = String(title);
      this.body = options.body === undefined ? "" : String(options.body);
      this.tag = options.tag === undefined ? "" : String(options.tag);
      this.onclick = null;
      this.onclose = null;
      this.onerror = null;
      this.onshow = null;
      this.listeners = {};
      this.id = nextId++;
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
        this.dispatchEvent(new Event("close"));
      }
    }
  }

  window.__whatsappTrayClick = (id, clickNonce) => {
    const notification = live.get(id);
    if (clickNonce === nonce && notification) {
      notification.dispatchEvent(new Event("click"));
      notification.close();
    }
  };

  Object.defineProperty(window, "Notification", {
    value: WhatsAppNotification,
    configurable: true,
    writable: true,
  });
})();
