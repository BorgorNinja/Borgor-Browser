(function(g) {
    const cfg = g.__BORGOR_CFG || {};
    g.window = g;
    g.self = g;
    g.globalThis = g;
    g.innerWidth = __borgor_viewport_w();
    g.innerHeight = __borgor_viewport_h();
    g.devicePixelRatio = 1;
    g.scrollX = 0;
    g.scrollY = 0;
    g.pageXOffset = 0;
    g.pageYOffset = 0;

    g.console = {
        log: function() { __borgor_console(0, Array.prototype.slice.call(arguments).map(String).join(" ")); },
        info: function() { __borgor_console(1, Array.prototype.slice.call(arguments).map(String).join(" ")); },
        warn: function() { __borgor_console(2, Array.prototype.slice.call(arguments).map(String).join(" ")); },
        error: function() { __borgor_console(3, Array.prototype.slice.call(arguments).map(String).join(" ")); },
        debug: function() { __borgor_console(0, Array.prototype.slice.call(arguments).map(String).join(" ")); },
    };

    const _t0 = Date.now();
    g.performance = {
        now: function() { return Date.now() - _t0; },
        timeOrigin: _t0,
    };

    g.crypto = g.crypto || {
        getRandomValues: function(arr) {
            for (var i = 0; i < arr.length; i++) {
                arr[i] = Math.floor(Math.random() * 256);
            }
            return arr;
        },
        randomUUID: function() {
            return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, function(c) {
                var r = Math.random() * 16 | 0;
                var v = c === "x" ? r : (r & 0x3 | 0x8);
                return v.toString(16);
            });
        }
    };

    g.btoa = g.btoa || function(str) {
        const chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=";
        let output = "";
        for (let block = 0, charCode, i = 0, map = chars;
             str.charAt(i | 0) || (map = "=", i % 1);
             output += map.charAt(63 & block >> 8 - i % 1 * 8)) {
            charCode = str.charCodeAt(i += 3 / 4);
            block = block << 8 | charCode;
        }
        return output;
    };
    g.atob = g.atob || function(input) {
        const chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=";
        const str = String(input).replace(/=+$/, "");
        let output = "";
        for (let bc = 0, bs = 0, buffer, i = 0; buffer = str.charAt(i++);
             ~buffer && (bs = bc % 4 ? bs * 64 + buffer : buffer, bc++ % 4)
             ? output += String.fromCharCode(255 & bs >> (-2 * bc & 6)) : 0) {
            buffer = chars.indexOf(buffer);
        }
        return output;
    };

    g.__borgor_microtasks = [];
    g.queueMicrotask = function(cb) {
        if (typeof cb === "function") g.__borgor_microtasks.push(cb);
    };
    g.__borgor_drain_microtasks = function() {
        var guard = 0;
        while (g.__borgor_microtasks.length > 0 && guard < 1024) {
            guard++;
            var batch = g.__borgor_microtasks.splice(0, g.__borgor_microtasks.length);
            for (var i = 0; i < batch.length; i++) {
                try { batch[i](); } catch (e) { if (g.console) g.console.error("Microtask error:", e); }
            }
        }
    };

    function BorgorPromise(executor) {
        var self = this;
        self._state = 0; // 0 = pending, 1 = fulfilled, 2 = rejected
        self._value = undefined;
        self._handlers = [];
        function schedule(fn) {
            g.queueMicrotask(fn);
        }
        function handle(handler) {
            if (self._state === 0) {
                self._handlers.push(handler);
                return;
            }
            schedule(function() {
                var cb = self._state === 1 ? handler.onFulfilled : handler.onRejected;
                if (typeof cb !== "function") {
                    if (self._state === 1) handler.resolve(self._value);
                    else handler.reject(self._value);
                    return;
                }
                try {
                    handler.resolve(cb(self._value));
                } catch (err) {
                    handler.reject(err);
                }
            });
        }
        function resolve(val) {
            if (self._state !== 0) return;
            if (val && (typeof val === "object" || typeof val === "function") && typeof val.then === "function") {
                try {
                    val.then(resolve, reject);
                } catch (err) {
                    reject(err);
                }
                return;
            }
            self._state = 1;
            self._value = val;
            var list = self._handlers.splice(0);
            for (var i = 0; i < list.length; i++) handle(list[i]);
        }
        function reject(err) {
            if (self._state !== 0) return;
            self._state = 2;
            self._value = err;
            var list = self._handlers.splice(0);
            for (var i = 0; i < list.length; i++) handle(list[i]);
        }
        self._handle = handle;
        try {
            executor(resolve, reject);
        } catch (err) {
            reject(err);
        }
    }
    BorgorPromise.prototype.then = function(onFulfilled, onRejected) {
        var self = this;
        return new BorgorPromise(function(resolve, reject) {
            self._handle({ onFulfilled: onFulfilled, onRejected: onRejected, resolve: resolve, reject: reject });
        });
    };
    BorgorPromise.prototype.catch = function(onRejected) {
        return this.then(undefined, onRejected);
    };
    BorgorPromise.prototype.finally = function(onFinally) {
        return this.then(
            function(v) { return BorgorPromise.resolve(onFinally()).then(function() { return v; }); },
            function(r) { return BorgorPromise.resolve(onFinally()).then(function() { throw r; }); }
        );
    };
    BorgorPromise.resolve = function(v) {
        if (v instanceof BorgorPromise) return v;
        return new BorgorPromise(function(resolve) { resolve(v); });
    };
    BorgorPromise.reject = function(r) {
        return new BorgorPromise(function(_resolve, reject) { reject(r); });
    };
    BorgorPromise.all = function(iter) {
        var arr = Array.from(iter || []);
        return new BorgorPromise(function(resolve, reject) {
            if (arr.length === 0) { resolve([]); return; }
            var out = new Array(arr.length);
            var rem = arr.length;
            arr.forEach(function(item, idx) {
                BorgorPromise.resolve(item).then(function(v) {
                    out[idx] = v;
                    rem--;
                    if (rem === 0) resolve(out);
                }, reject);
            });
        });
    };
    BorgorPromise.race = function(iter) {
        var arr = Array.from(iter || []);
        return new BorgorPromise(function(resolve, reject) {
            arr.forEach(function(item) { BorgorPromise.resolve(item).then(resolve, reject); });
        });
    };
    BorgorPromise.allSettled = function(iter) {
        var arr = Array.from(iter || []);
        return BorgorPromise.all(arr.map(function(p) {
            return BorgorPromise.resolve(p).then(
                function(value) { return { status: "fulfilled", value: value }; },
                function(reason) { return { status: "rejected", reason: reason }; }
            );
        }));
    };
    g.Promise = BorgorPromise;

    g.navigator = {
        userAgent: cfg.ua || "BorgorBrowser",
        appVersion: cfg.ua || "BorgorBrowser",
        platform: "Linux x86_64",
        language: "en-US",
        languages: ["en-US", "en"],
        webdriver: false,
        hardwareConcurrency: 8,
        cookieEnabled: true,
        onLine: true,
        vendor: "BorgorBrowser",
        mediaDevices: {
            enumerateDevices: function() { return Promise.resolve([]); }
        }
    };

    // URL & URLSearchParams
    function URLSearchParams(init) {
        this._pairs = [];
        if (typeof init === "string") {
            const s = init.startsWith("?") ? init.slice(1) : init;
            if (s) {
                for (const part of s.split("&")) {
                    const idx = part.indexOf("=");
                    const k = decodeURIComponent((idx >= 0 ? part.slice(0, idx) : part).replace(/\+/g, " "));
                    const v = decodeURIComponent((idx >= 0 ? part.slice(idx + 1) : "").replace(/\+/g, " "));
                    this._pairs.push([k, v]);
                }
            }
        } else if (init && typeof init === "object") {
            if (Array.isArray(init)) {
                for (const row of init) this._pairs.push([String(row[0]), String(row[1])]);
            } else {
                for (const k of Object.keys(init)) this._pairs.push([k, String(init[k])]);
            }
        }
    }
    URLSearchParams.prototype.append = function(k, v) { this._pairs.push([String(k), String(v)]); };
    URLSearchParams.prototype.delete = function(k) { const ks = String(k); this._pairs = this._pairs.filter(p => p[0] !== ks); };
    URLSearchParams.prototype.get = function(k) { const ks = String(k); const f = this._pairs.find(p => p[0] === ks); return f ? f[1] : null; };
    URLSearchParams.prototype.getAll = function(k) { const ks = String(k); return this._pairs.filter(p => p[0] === ks).map(p => p[1]); };
    URLSearchParams.prototype.has = function(k) { const ks = String(k); return this._pairs.some(p => p[0] === ks); };
    URLSearchParams.prototype.set = function(k, v) {
        const ks = String(k), vs = String(v);
        this.delete(ks);
        this._pairs.push([ks, vs]);
    };
    URLSearchParams.prototype.toString = function() {
        return this._pairs.map(p => encodeURIComponent(p[0]) + "=" + encodeURIComponent(p[1])).join("&");
    };
    URLSearchParams.prototype.forEach = function(cb, thisArg) {
        for (const p of this._pairs) cb.call(thisArg, p[1], p[0], this);
    };
    g.URLSearchParams = URLSearchParams;

    function BorgorURL(input, base) {
        let raw = String(input);
        if (base !== undefined) {
            const b = String(base);
            if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(raw)) {
                const mB = b.match(/^([a-zA-Z][a-zA-Z0-9+.-]*:\/\/[^/?#]*)([^?#]*)/);
                if (mB) {
                    if (raw.startsWith("//")) raw = mB[1].split("://")[0] + ":" + raw;
                    else if (raw.startsWith("/")) raw = mB[1] + raw;
                    else {
                        const dir = (mB[2] || "/").replace(/[^/]*$/, "");
                        raw = mB[1] + dir + raw;
                    }
                }
            }
        }
        const m = raw.match(/^([a-zA-Z][a-zA-Z0-9+.-]*:)\/\/([^\/?#:]*)?(?::(\d+))?([^?#]*)(\?[^#]*)?(#.*)?$/);
        if (!m) {
            this.protocol = "about:";
            this.hostname = "";
            this.port = "";
            this.host = "";
            this.pathname = raw;
            this.search = "";
            this.hash = "";
            this.origin = "null";
            this.href = raw;
        } else {
            this.protocol = m[1];
            this.hostname = m[2] || "";
            this.port = m[3] || "";
            this.host = this.port ? (this.hostname + ":" + this.port) : this.hostname;
            this.pathname = m[4] || "/";
            this.search = m[5] || "";
            this.hash = m[6] || "";
            this.origin = this.protocol + "//" + this.host;
            this.href = this.origin + this.pathname + this.search + this.hash;
        }
        this.searchParams = new URLSearchParams(this.search);
    }
    BorgorURL.prototype.toString = function() {
        const q = this.searchParams.toString();
        const srch = q ? ("?" + q) : "";
        return (this.origin !== "null" ? this.origin : "") + this.pathname + srch + this.hash;
    };
    g.URL = BorgorURL;

    g.location = {
        get href() { return __borgor_get_url(); },
        set href(v) { __borgor_navigate(String(v)); },
        protocol: cfg.protocol || "about:",
        host: cfg.host_with_port || "",
        hostname: cfg.host || "",
        port: cfg.port || "",
        pathname: cfg.pathname || "/",
        search: cfg.search || "",
        hash: cfg.hash || "",
        origin: cfg.origin || "null",
        assign: function(v) { __borgor_navigate(String(v)); },
        replace: function(v) { __borgor_navigate(String(v)); },
        reload: function() { __borgor_navigate(__borgor_get_url()); },
        toString: function() { return __borgor_get_url(); }
    };

    // History API
    const _historyStack = [{ state: null, url: __borgor_get_url() }];
    let _historyIdx = 0;
    g.history = {
        get length() { return _historyStack.length; },
        get state() { return _historyStack[_historyIdx] ? _historyStack[_historyIdx].state : null; },
        pushState: function(state, _title, url) {
            const nextUrl = url != null ? new BorgorURL(String(url), __borgor_get_url()).toString() : __borgor_get_url();
            _historyStack.splice(_historyIdx + 1);
            _historyStack.push({ state: state === undefined ? null : state, url: nextUrl });
            _historyIdx = _historyStack.length - 1;
            const parsed = new BorgorURL(nextUrl);
            g.location.pathname = parsed.pathname;
            g.location.search = parsed.search;
            g.location.hash = parsed.hash;
            __borgor_history_url(nextUrl);
        },
        replaceState: function(state, _title, url) {
            const nextUrl = url != null ? new BorgorURL(String(url), __borgor_get_url()).toString() : __borgor_get_url();
            _historyStack[_historyIdx] = { state: state === undefined ? null : state, url: nextUrl };
            const parsed = new BorgorURL(nextUrl);
            g.location.pathname = parsed.pathname;
            g.location.search = parsed.search;
            g.location.hash = parsed.hash;
            __borgor_history_url(nextUrl);
        },
        go: function(delta) {
            const d = Number(delta) || 0;
            const nextIdx = _historyIdx + d;
            if (nextIdx >= 0 && nextIdx < _historyStack.length) {
                _historyIdx = nextIdx;
                const entry = _historyStack[_historyIdx];
                const parsed = new BorgorURL(entry.url);
                g.location.pathname = parsed.pathname;
                g.location.search = parsed.search;
                g.location.hash = parsed.hash;
                __borgor_history_url(entry.url);
                const ev = new g.Event("popstate", { bubbles: false });
                ev.state = entry.state;
                g.dispatchEvent(ev);
            }
        },
        back: function() { g.history.go(-1); },
        forward: function() { g.history.go(1); }
    };

    g.scrollTo = function(xOrOpts, y) {
        if (typeof xOrOpts === "object" && xOrOpts) {
            __borgor_scroll_to(Number(xOrOpts.left) || 0, Number(xOrOpts.top) || 0);
        } else {
            __borgor_scroll_to(Number(xOrOpts) || 0, Number(y) || 0);
        }
    };
    g.scroll = g.scrollTo;
    g.open = function(url) {
        if (url != null) __borgor_open_popup(String(url));
        return null;
    };

    g.__borgor_timers = Object.create(null);
    g.setTimeout = function(cb, delay) {
        var ms = Number(delay) || 0;
        var extraArgs = Array.prototype.slice.call(arguments, 2);
        if (typeof cb === "function") {
            var slot = "__borgor_cb_" + Math.random().toString(36).slice(2);
            g.__borgor_timers[slot] = function() { cb.apply(g, extraArgs); };
            return __borgor_set_timer("globalThis.__borgor_timers['" + slot + "'](); delete globalThis.__borgor_timers['" + slot + "'];", ms, false);
        }
        return __borgor_set_timer(String(cb), ms, false);
    };
    g.clearTimeout = function(id) { __borgor_clear_timer(Number(id) || 0); };
    g.setInterval = function(cb, delay) {
        var ms = Math.max(16, Number(delay) || 16);
        var extraArgs = Array.prototype.slice.call(arguments, 2);
        if (typeof cb === "function") {
            var slot = "__borgor_iv_" + Math.random().toString(36).slice(2);
            g.__borgor_timers[slot] = function() { cb.apply(g, extraArgs); };
            return __borgor_set_timer("globalThis.__borgor_timers['" + slot + "']();", ms, true);
        }
        return __borgor_set_timer(String(cb), ms, true);
    };
    g.clearInterval = function(id) { __borgor_clear_timer(Number(id) || 0); };
    g.requestAnimationFrame = function(cb) { return g.setTimeout(function() { cb(g.performance.now()); }, 16); };
    g.cancelAnimationFrame = function(id) { g.clearTimeout(id); };

    function makeStorage(kind) {
        return {
            getItem: function(k) { return __borgor_storage_get(kind, String(k)); },
            setItem: function(k, v) { __borgor_storage_set(kind, String(k), String(v)); },
            removeItem: function(k) { __borgor_storage_remove(kind, String(k)); },
            clear: function() { __borgor_storage_clear(kind); }
        };
    }
    g.localStorage = makeStorage(0);
    g.sessionStorage = makeStorage(1);

    g.matchMedia = function(query) {
        var dark = __borgor_is_dark();
        var q = String(query).toLowerCase();
        var matches = q.indexOf("prefers-color-scheme: dark") !== -1 ? dark :
                      (q.indexOf("prefers-color-scheme: light") !== -1 ? !dark : false);
        return {
            media: query,
            matches: matches,
            addListener: function() {},
            removeListener: function() {},
            addEventListener: function() {},
            removeEventListener: function() {}
        };
    };

    // Events with capture/bubble support
    g.Event = function(type, opts) {
        this.type = String(type);
        this.bubbles = !!(opts && opts.bubbles);
        this.cancelable = !!(opts && opts.cancelable);
        this.defaultPrevented = false;
        this.cancelBubble = false;
        this._stopImmediate = false;
        this.target = null;
        this.currentTarget = null;
        this.eventPhase = 0;
    };
    g.Event.CAPTURING_PHASE = 1;
    g.Event.AT_TARGET = 2;
    g.Event.BUBBLING_PHASE = 3;
    g.Event.prototype.preventDefault = function() { if (this.cancelable) this.defaultPrevented = true; };
    g.Event.prototype.stopPropagation = function() { this.cancelBubble = true; };
    g.Event.prototype.stopImmediatePropagation = function() { this.cancelBubble = true; this._stopImmediate = true; };
    g.CustomEvent = function(type, opts) {
        g.Event.call(this, type, opts);
        this.detail = opts ? opts.detail : null;
    };
    g.CustomEvent.prototype = Object.create(g.Event.prototype);
    g.MouseEvent = function(type, opts) {
        g.Event.call(this, type, opts);
        this.clientX = (opts && opts.clientX) || 0;
        this.clientY = (opts && opts.clientY) || 0;
        this.button = (opts && opts.button) || 0;
    };
    g.MouseEvent.prototype = Object.create(g.Event.prototype);
    g.KeyboardEvent = function(type, opts) {
        g.Event.call(this, type, opts);
        this.key = (opts && opts.key) || "";
        this.code = (opts && opts.code) || "";
    };
    g.KeyboardEvent.prototype = Object.create(g.Event.prototype);

    g.__borgor_listeners = Object.create(null);
    function normalizeCapture(opts) {
        return typeof opts === "boolean" ? opts : !!(opts && opts.capture);
    }
    g.addEventListener = function(type, fn, opts) {
        if (typeof fn !== "function") return;
        if (!g.__borgor_listeners[type]) g.__borgor_listeners[type] = [];
        g.__borgor_listeners[type].push({ fn: fn, capture: normalizeCapture(opts) });
    };
    g.removeEventListener = function(type, fn, opts) {
        var list = g.__borgor_listeners[type];
        if (!list) return;
        var cap = normalizeCapture(opts);
        g.__borgor_listeners[type] = list.filter(function(x) { return !(x.fn === fn && x.capture === cap); });
    };
    g.dispatchEvent = function(ev) {
        if (!ev.target) ev.target = g;
        ev.currentTarget = g;
        var list = (g.__borgor_listeners[ev.type] || []).slice();
        for (var i = 0; i < list.length; i++) {
            list[i].fn.call(g, ev);
            if (ev._stopImmediate) break;
        }
        return !ev.defaultPrevented;
    };

    // Fetch / Headers / Request / Response / AbortController / XHR
    function Headers(init) {
        this._map = Object.create(null);
        if (init && typeof init === "object") {
            if (Array.isArray(init)) {
                for (const row of init) this.append(row[0], row[1]);
            } else if (init._map) {
                for (const k of Object.keys(init._map)) this._map[k] = init._map[k];
            } else {
                for (const k of Object.keys(init)) this.set(k, init[k]);
            }
        }
    }
    Headers.prototype.set = function(k, v) { this._map[String(k).toLowerCase()] = String(v); };
    Headers.prototype.append = function(k, v) {
        const key = String(k).toLowerCase();
        this._map[key] = this._map[key] ? (this._map[key] + ", " + String(v)) : String(v);
    };
    Headers.prototype.get = function(k) { const key = String(k).toLowerCase(); return key in this._map ? this._map[key] : null; };
    Headers.prototype.has = function(k) { return String(k).toLowerCase() in this._map; };
    Headers.prototype.delete = function(k) { delete this._map[String(k).toLowerCase()]; };
    Headers.prototype.forEach = function(cb, thisArg) {
        for (const k of Object.keys(this._map)) cb.call(thisArg, this._map[k], k, this);
    };
    Headers.prototype._toPairs = function() {
        return Object.keys(this._map).map(k => [k, this._map[k]]);
    };
    g.Headers = Headers;

    function AbortSignal() {
        this.aborted = false;
        this.reason = undefined;
        this._listeners = [];
    }
    AbortSignal.prototype.addEventListener = function(type, fn) {
        if (type === "abort" && typeof fn === "function") this._listeners.push(fn);
    };
    AbortSignal.prototype.removeEventListener = function(type, fn) {
        if (type === "abort") this._listeners = this._listeners.filter(f => f !== fn);
    };
    function AbortController() {
        this.signal = new AbortSignal();
    }
    AbortController.prototype.abort = function(reason) {
        if (this.signal.aborted) return;
        this.signal.aborted = true;
        this.signal.reason = reason === undefined ? new Error("AbortError") : reason;
        for (const fn of this.signal._listeners.slice()) fn.call(this.signal, new g.Event("abort"));
    };
    g.AbortController = AbortController;
    g.AbortSignal = AbortSignal;

    function Request(input, init) {
        if (input instanceof Request) {
            this.url = input.url;
            this.method = (init && init.method) || input.method;
            this.headers = new Headers((init && init.headers) || input.headers);
            this.body = (init && init.body !== undefined) ? init.body : input.body;
            this.signal = (init && init.signal) || input.signal || null;
        } else {
            this.url = String(input);
            this.method = String((init && init.method) || "GET").toUpperCase();
            this.headers = new Headers(init && init.headers);
            this.body = init && init.body !== undefined ? init.body : null;
            this.signal = (init && init.signal) || null;
        }
    }
    g.Request = Request;

    function Response(body, init) {
        this._bodyText = body == null ? "" : String(body);
        this.status = (init && init.status) || 200;
        this.statusText = (init && init.statusText) || "OK";
        this.ok = this.status >= 200 && this.status < 300;
        this.url = (init && init.url) || "";
        this.headers = new Headers(init && init.headers);
        this.bodyUsed = false;
    }
    Response.prototype.text = function() { this.bodyUsed = true; return Promise.resolve(this._bodyText); };
    Response.prototype.json = function() {
        this.bodyUsed = true;
        try { return Promise.resolve(JSON.parse(this._bodyText)); }
        catch (e) { return Promise.reject(e); }
    };
    Response.prototype.arrayBuffer = function() {
        this.bodyUsed = true;
        const buf = new ArrayBuffer(this._bodyText.length);
        const view = new Uint8Array(buf);
        for (let i = 0; i < this._bodyText.length; i++) view[i] = this._bodyText.charCodeAt(i) & 0xff;
        return Promise.resolve(buf);
    };
    Response.prototype.clone = function() {
        return new Response(this._bodyText, { status: this.status, statusText: this.statusText, url: this.url, headers: this.headers });
    };
    g.Response = Response;

    g.fetch = function(input, init) {
        const req = input instanceof Request ? input : new Request(input, init);
        if (req.signal && req.signal.aborted) {
            return Promise.reject(req.signal.reason || new Error("Aborted"));
        }
        return new Promise(function(resolve, reject) {
            try {
                const raw = __borgor_http_request(
                    req.method,
                    req.url,
                    JSON.stringify(req.headers._toPairs()),
                    req.body == null ? null : String(req.body)
                );
                const res = JSON.parse(raw);
                if (!res.ok_net) {
                    reject(new Error(res.error || "NetworkError"));
                    return;
                }
                resolve(new Response(res.body || "", {
                    status: res.status || 200,
                    statusText: res.statusText || "OK",
                    url: res.url || req.url,
                    headers: res.headers || []
                }));
            } catch (e) {
                reject(e);
            }
        });
    };

    function XMLHttpRequest() {
        this.readyState = 0;
        this.status = 0;
        this.statusText = "";
        this.responseText = "";
        this.response = "";
        this.responseURL = "";
        this._method = "GET";
        this._url = "";
        this._headers = new Headers();
        this._listeners = Object.create(null);
        this.onreadystatechange = null;
        this.onload = null;
        this.onerror = null;
    }
    XMLHttpRequest.prototype.open = function(method, url) {
        this._method = String(method || "GET").toUpperCase();
        this._url = String(url);
        this.readyState = 1;
        if (this.onreadystatechange) this.onreadystatechange();
    };
    XMLHttpRequest.prototype.setRequestHeader = function(k, v) { this._headers.set(k, v); };
    XMLHttpRequest.prototype.addEventListener = function(type, fn) {
        if (!this._listeners[type]) this._listeners[type] = [];
        this._listeners[type].push(fn);
    };
    XMLHttpRequest.prototype.getAllResponseHeaders = function() {
        return this._respHeaders ? this._respHeaders.map(p => p[0] + ": " + p[1]).join("\r\n") : "";
    };
    XMLHttpRequest.prototype.send = function(body) {
        const self = this;
        const raw = __borgor_http_request(
            this._method,
            this._url,
            JSON.stringify(this._headers._toPairs()),
            body == null ? null : String(body)
        );
        const res = JSON.parse(raw);
        if (!res.ok_net) {
            self.readyState = 4;
            self.status = 0;
            if (self.onreadystatechange) self.onreadystatechange();
            if (self.onerror) self.onerror(new g.Event("error"));
            return;
        }
        self.status = res.status || 200;
        self.statusText = res.statusText || "OK";
        self.responseURL = res.url || self._url;
        self.responseText = res.body || "";
        self.response = self.responseText;
        self._respHeaders = res.headers || [];
        self.readyState = 4;
        if (self.onreadystatechange) self.onreadystatechange();
        if (self.onload) self.onload(new g.Event("load"));
        for (const fn of (self._listeners.load || [])) fn.call(self, new g.Event("load"));
    };
    g.XMLHttpRequest = XMLHttpRequest;

    // WebSocket
    g.__borgor_ws_map = Object.create(null);
    function BorgorWebSocket(url) {
        this.url = String(url);
        this.readyState = 0;
        this.onopen = null;
        this.onmessage = null;
        this.onerror = null;
        this.onclose = null;
        this._listeners = Object.create(null);
        const res = JSON.parse(__borgor_ws_connect(this.url));
        if (!res.ok) {
            this.readyState = 3;
            const self = this;
            g.queueMicrotask(function() {
                if (self.onerror) self.onerror(new g.Event("error"));
            });
            this._id = -1;
        } else {
            this._id = res.id;
            g.__borgor_ws_map[this._id] = this;
        }
    }
    BorgorWebSocket.CONNECTING = 0;
    BorgorWebSocket.OPEN = 1;
    BorgorWebSocket.CLOSING = 2;
    BorgorWebSocket.CLOSED = 3;
    BorgorWebSocket.prototype.send = function(data) {
        if (this._id > 0) __borgor_ws_send(this._id, String(data));
    };
    BorgorWebSocket.prototype.close = function(code, reason) {
        if (this._id > 0) {
            this.readyState = 2;
            __borgor_ws_close(this._id, Number(code) || 1000, reason == null ? "" : String(reason));
        }
    };
    BorgorWebSocket.prototype.addEventListener = function(type, fn) {
        if (!this._listeners[type]) this._listeners[type] = [];
        this._listeners[type].push(fn);
    };
    g.__borgor_ws_dispatch = function(id, kind, payload, code) {
        const ws = g.__borgor_ws_map[id];
        if (!ws) return;
        const ev = new g.Event(kind);
        if (kind === "open") {
            ws.readyState = 1;
            if (ws.onopen) ws.onopen(ev);
        } else if (kind === "message") {
            ev.data = payload;
            if (ws.onmessage) ws.onmessage(ev);
        } else if (kind === "error") {
            ev.message = payload;
            if (ws.onerror) ws.onerror(ev);
        } else if (kind === "close") {
            ws.readyState = 3;
            ev.code = code || 1000;
            ev.reason = payload || "";
            if (ws.onclose) ws.onclose(ev);
            delete g.__borgor_ws_map[id];
        }
        for (const fn of (ws._listeners[kind] || [])) fn.call(ws, ev);
    };
    g.WebSocket = BorgorWebSocket;

    // IndexedDB
    function IDBRequest() {
        this.result = undefined;
        this.error = null;
        this.onsuccess = null;
        this.onerror = null;
    }
    function makeStoreWrapper(dbName, storeName) {
        function opReq(op, key, val) {
            const req = new IDBRequest();
            g.queueMicrotask(function() {
                const raw = __borgor_idb_op("", JSON.stringify({
                    op: op, db: dbName, store: storeName,
                    key: key == null ? "" : String(key),
                    value: val === undefined ? null : val
                }));
                const res = JSON.parse(raw);
                req.result = res.values !== undefined ? res.values : res.value;
                if (req.onsuccess) req.onsuccess({ target: req });
            });
            return req;
        }
        return {
            name: storeName,
            put: function(value, key) {
                const k = key != null ? key : (value && value.id != null ? value.id : "item");
                return opReq("put", k, value);
            },
            add: function(value, key) { return this.put(value, key); },
            get: function(key) { return opReq("get", key); },
            getAll: function() { return opReq("getAll", ""); },
            delete: function(key) { return opReq("delete", key); },
            clear: function() { return opReq("clear", ""); }
        };
    }
    g.indexedDB = {
        open: function(name, version) {
            const req = new IDBRequest();
            const dbName = String(name || "default");
            const ver = Number(version) || 1;
            g.queueMicrotask(function() {
                const raw = __borgor_idb_op("", JSON.stringify({ op: "open", db: dbName, version: ver }));
                const res = JSON.parse(raw);
                const db = {
                    name: dbName,
                    version: res.version || ver,
                    objectStoreNames: res.stores || [],
                    createObjectStore: function(storeName) {
                        __borgor_idb_op("", JSON.stringify({ op: "createStore", db: dbName, store: String(storeName) }));
                        if (!db.objectStoreNames.includes(String(storeName))) db.objectStoreNames.push(String(storeName));
                        return makeStoreWrapper(dbName, String(storeName));
                    },
                    transaction: function(storeNames) {
                        return {
                            objectStore: function(sn) {
                                return makeStoreWrapper(dbName, String(sn || (Array.isArray(storeNames) ? storeNames[0] : storeNames)));
                            },
                            oncomplete: null
                        };
                    },
                    close: function() {}
                };
                req.result = db;
                if (res.upgradeNeeded && req.onupgradeneeded) {
                    req.onupgradeneeded({ target: req });
                }
                if (req.onsuccess) req.onsuccess({ target: req });
            });
            return req;
        }
    };

    // CanvasRenderingContext2D
    function makeCanvas2D(nodeId) {
        return {
            canvas: wrapNode(nodeId),
            set fillStyle(v) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "fillStyle", v: String(v) }), 0, 0); },
            set strokeStyle(v) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "strokeStyle", v: String(v) }), 0, 0); },
            set lineWidth(v) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "lineWidth", v: Number(v) || 1 }), 0, 0); },
            set font(v) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "font", v: String(v) }), 0, 0); },
            save: function() { __borgor_canvas_op(nodeId, '{"op":"save"}', 0, 0); },
            restore: function() { __borgor_canvas_op(nodeId, '{"op":"restore"}', 0, 0); },
            translate: function(x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "translate", x: Number(x)||0, y: Number(y)||0 }), 0, 0); },
            scale: function(x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "scale", x: Number(x)||1, y: Number(y)||1 }), 0, 0); },
            rotate: function(a) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "rotate", angle: Number(a)||0 }), 0, 0); },
            fillRect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "fillRect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            strokeRect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "strokeRect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            clearRect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "clearRect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            beginPath: function() { __borgor_canvas_op(nodeId, '{"op":"beginPath"}', 0, 0); },
            closePath: function() { __borgor_canvas_op(nodeId, '{"op":"closePath"}', 0, 0); },
            moveTo: function(x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "moveTo", x: Number(x)||0, y: Number(y)||0 }), 0, 0); },
            lineTo: function(x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "lineTo", x: Number(x)||0, y: Number(y)||0 }), 0, 0); },
            rect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "rect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            arc: function(x, y, r, s, e, ccw) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "arc", x: Number(x)||0, y: Number(y)||0, r: Number(r)||0, start: Number(s)||0, end: Number(e)||0, ccw: !!ccw }), 0, 0); },
            fill: function() { __borgor_canvas_op(nodeId, '{"op":"fill"}', 0, 0); },
            stroke: function() { __borgor_canvas_op(nodeId, '{"op":"stroke"}', 0, 0); },
            fillText: function(t, x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "fillText", text: String(t), x: Number(x)||0, y: Number(y)||0 }), 0, 0); },
            getImageData: function(x, y, w, h) {
                const raw = __borgor_canvas_op(nodeId, JSON.stringify({ op: "getImageData", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0);
                const parsed = raw ? JSON.parse(raw) : { width: 0, height: 0, data: [] };
                return { width: parsed.width, height: parsed.height, data: new Uint8ClampedArray(parsed.data || []) };
            }
        };
    }

    // Observers & Custom Elements
    g.__borgor_mutation_observers = [];
    g.MutationObserver = function(cb) {
        this._cb = cb;
        this._targets = [];
        g.__borgor_mutation_observers.push(this);
    };
    g.MutationObserver.prototype.observe = function(target) {
        if (target && typeof target.__nodeId === "number") this._targets.push(target.__nodeId);
    };
    g.MutationObserver.prototype.disconnect = function() { this._targets = []; };
    g.MutationObserver.prototype.takeRecords = function() { return []; };
    g.__borgor_flush_mutations = function(records) {
        if (!records || !records.length) return;
        for (const obs of g.__borgor_mutation_observers) {
            if (!obs._targets.length) continue;
            const wrapped = records.map(r => ({
                type: r.type,
                target: wrapNode(r.target),
                attributeName: r.attribute_name || null,
                addedNodes: (r.added_nodes || []).map(wrapNode),
                removedNodes: (r.removed_nodes || []).map(wrapNode),
            }));
            if (wrapped.length) obs._cb(wrapped, obs);
        }
    };

    g.__borgor_resize_observers = [];
    g.ResizeObserver = function(cb) {
        this._cb = cb;
        this._targets = [];
        g.__borgor_resize_observers.push(this);
    };
    g.ResizeObserver.prototype.observe = function(target) {
        if (target && typeof target.__nodeId === "number") this._targets.push(target);
    };
    g.ResizeObserver.prototype.unobserve = function(target) {
        this._targets = this._targets.filter(t => t !== target);
    };
    g.ResizeObserver.prototype.disconnect = function() { this._targets = []; };
    g.__borgor_flush_resize_observers = function() {
        for (const obs of g.__borgor_resize_observers) {
            if (!obs._targets.length) continue;
            const entries = obs._targets.map(el => ({ target: el, contentRect: el.getBoundingClientRect() }));
            obs._cb(entries, obs);
        }
    };

    g.IntersectionObserver = function(cb) {
        this._cb = cb;
        this._targets = [];
    };
    g.IntersectionObserver.prototype.observe = function(target) {
        if (!target) return;
        this._targets.push(target);
        const self = this;
        g.queueMicrotask(function() {
            const rect = target.getBoundingClientRect ? target.getBoundingClientRect() : { top: 0, left: 0, width: 0, height: 0, right: 0, bottom: 0 };
            const visible = rect.bottom >= 0 && rect.top <= g.innerHeight && rect.width > 0 && rect.height > 0;
            self._cb([{ target: target, isIntersecting: visible, intersectionRatio: visible ? 1.0 : 0.0, boundingClientRect: rect }], self);
        });
    };
    g.IntersectionObserver.prototype.unobserve = function(t) { this._targets = this._targets.filter(x => x !== t); };
    g.IntersectionObserver.prototype.disconnect = function() { this._targets = []; };

    const _customRegistry = Object.create(null);
    g.customElements = {
        define: function(name, ctor) {
            _customRegistry[String(name).toLowerCase()] = ctor;
            g.customElements.upgrade(g.document.documentElement);
        },
        get: function(name) { return _customRegistry[String(name).toLowerCase()]; },
        upgrade: function(root) {
            if (!root) return;
            for (const tag of Object.keys(_customRegistry)) {
                const els = g.document.querySelectorAll(tag);
                for (const el of els) {
                    if (!el.__upgraded) {
                        el.__upgraded = true;
                        Object.setPrototypeOf(el, _customRegistry[tag].prototype);
                        if (typeof el.connectedCallback === "function") el.connectedCallback();
                    }
                }
            }
        }
    };

    // Media & Audio shims wired into native media_cmd log/GStreamer
    g.MediaSource = function() { this.readyState = "open"; this.sourceBuffers = []; };
    g.MediaSource.isTypeSupported = function(mime) {
        const m = String(mime || "").toLowerCase();
        return m.includes("mp4") || m.includes("webm") || m.includes("av1") || m.includes("vp9") || m.includes("avc1") || m.includes("hevc");
    };
    g.MediaSource.prototype.addSourceBuffer = function(mime) {
        const sb = { mimeType: mime, updating: false, appendBuffer: function() {}, remove: function() {}, addEventListener: function() {} };
        this.sourceBuffers.push(sb);
        return sb;
    };
    g.AudioContext = function() {
        this.state = "running";
        this.sampleRate = 48000;
        this.destination = { connect: function() {} };
    };
    g.AudioContext.prototype.createOscillator = function() {
        return { type: "sine", frequency: { value: 440 }, connect: function() {}, start: function() {}, stop: function() {} };
    };
    g.AudioContext.prototype.createGain = function() {
        return { gain: { value: 1 }, connect: function() {} };
    };
    g.AudioContext.prototype.resume = function() { return Promise.resolve(); };
    g.webkitAudioContext = g.AudioContext;
    g.RTCPeerConnection = function(cfg) {
        this.iceConnectionState = "new";
        this.connectionState = "new";
        this.localDescription = null;
        this.createOffer = function() { return Promise.resolve({ type: "offer", sdp: "v=0\r\n" }); };
        this.setLocalDescription = function(d) { this.localDescription = d; return Promise.resolve(); };
        this.createDataChannel = function(label) { return { label: label, readyState: "open", send: function() {}, close: function() {} }; };
        this.close = function() { this.connectionState = "closed"; };
    };

    // Full DOM Element implementation
    function BorgorElement(nodeId) {
        this.__nodeId = nodeId;
        this.__listeners = Object.create(null);
        this.shadowRoot = null;
        var self = this;
        this.classList = {
            add: function() {
                var cur = (__borgor_get_attr(self.__nodeId, "class") || "").split(/\s+/).filter(Boolean);
                for (var i = 0; i < arguments.length; i++) {
                    if (cur.indexOf(arguments[i]) === -1) cur.push(arguments[i]);
                }
                __borgor_set_attr(self.__nodeId, "class", cur.join(" "));
            },
            remove: function() {
                var cur = (__borgor_get_attr(self.__nodeId, "class") || "").split(/\s+/).filter(Boolean);
                for (var i = 0; i < arguments.length; i++) {
                    cur = cur.filter(function(c) { return c !== arguments[i]; });
                }
                __borgor_set_attr(self.__nodeId, "class", cur.join(" "));
            },
            contains: function(cls) {
                var cur = (__borgor_get_attr(self.__nodeId, "class") || "").split(/\s+/).filter(Boolean);
                return cur.indexOf(cls) !== -1;
            },
            toggle: function(cls) {
                if (this.contains(cls)) { this.remove(cls); return false; }
                this.add(cls); return true;
            }
        };
        this.dataset = new Proxy({}, {
            get: function(_t, prop) {
                const attr = "data-" + String(prop).replace(/[A-Z]/g, m => "-" + m.toLowerCase());
                return __borgor_get_attr(self.__nodeId, attr) || undefined;
            },
            set: function(_t, prop, val) {
                const attr = "data-" + String(prop).replace(/[A-Z]/g, m => "-" + m.toLowerCase());
                __borgor_set_attr(self.__nodeId, attr, String(val));
                return true;
            }
        });
        this.style = new Proxy({}, {
            get: function(_t, prop) {
                if (prop === "setProperty") {
                    return function(p, v) {
                        var existing = __borgor_get_attr(self.__nodeId, "style") || "";
                        var next = existing ? existing + "; " + p + ": " + v : p + ": " + v;
                        __borgor_set_attr(self.__nodeId, "style", next);
                    };
                }
                if (prop === "getPropertyValue") {
                    return function(p) {
                        var s = __borgor_get_attr(self.__nodeId, "style") || "";
                        var re = new RegExp("(?:^|;)\\s*" + String(p) + "\\s*:\\s*([^;]+)", "i");
                        var m = s.match(re);
                        return m ? m[1].trim() : "";
                    };
                }
                if (prop === "removeProperty") {
                    return function() {};
                }
                if (prop === "cssText") {
                    return __borgor_get_attr(self.__nodeId, "style") || "";
                }
                return "";
            },
            set: function(_t, prop, val) {
                if (prop === "cssText") {
                    __borgor_set_attr(self.__nodeId, "style", String(val));
                    return true;
                }
                var cssProp = String(prop).replace(/[A-Z]/g, function(m) { return "-" + m.toLowerCase(); });
                var existing = __borgor_get_attr(self.__nodeId, "style") || "";
                var next = existing ? existing + "; " + cssProp + ": " + val : cssProp + ": " + val;
                __borgor_set_attr(self.__nodeId, "style", next);
                return true;
            }
        });
    }

    function nodeInfo(id) {
        try { return JSON.parse(__borgor_node_info(id)); } catch (_e) { return { nodeType: 1, nodeName: "", tagName: "" }; }
    }

    Object.defineProperty(BorgorElement.prototype, "nodeType", { get: function() { return nodeInfo(this.__nodeId).nodeType; } });
    Object.defineProperty(BorgorElement.prototype, "nodeName", { get: function() { return nodeInfo(this.__nodeId).nodeName; } });
    Object.defineProperty(BorgorElement.prototype, "tagName", { get: function() { return nodeInfo(this.__nodeId).tagName; } });
    Object.defineProperty(BorgorElement.prototype, "parentNode", { get: function() { return wrapNode(__borgor_parent_node(this.__nodeId)); } });
    Object.defineProperty(BorgorElement.prototype, "parentElement", {
        get: function() {
            const p = wrapNode(__borgor_parent_node(this.__nodeId));
            return p && p.nodeType === 1 ? p : null;
        }
    });
    Object.defineProperty(BorgorElement.prototype, "childNodes", {
        get: function() {
            const raw = __borgor_children(this.__nodeId);
            return raw ? raw.split(",").filter(Boolean).map(n => wrapNode(Number(n))) : [];
        }
    });
    Object.defineProperty(BorgorElement.prototype, "children", {
        get: function() { return this.childNodes.filter(n => n && n.nodeType === 1); }
    });
    Object.defineProperty(BorgorElement.prototype, "firstChild", { get: function() { const c = this.childNodes; return c.length ? c[0] : null; } });
    Object.defineProperty(BorgorElement.prototype, "lastChild", { get: function() { const c = this.childNodes; return c.length ? c[c.length - 1] : null; } });
    Object.defineProperty(BorgorElement.prototype, "firstElementChild", { get: function() { const c = this.children; return c.length ? c[0] : null; } });
    Object.defineProperty(BorgorElement.prototype, "lastElementChild", { get: function() { const c = this.children; return c.length ? c[c.length - 1] : null; } });
    Object.defineProperty(BorgorElement.prototype, "previousSibling", { get: function() { return wrapNode(__borgor_sibling(this.__nodeId, -1)); } });
    Object.defineProperty(BorgorElement.prototype, "nextSibling", { get: function() { return wrapNode(__borgor_sibling(this.__nodeId, 1)); } });

    Object.defineProperty(BorgorElement.prototype, "textContent", {
        get: function() { return __borgor_get_text(this.__nodeId); },
        set: function(v) { __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "data", {
        get: function() { return __borgor_get_text(this.__nodeId); },
        set: function(v) { __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "nodeValue", {
        get: function() { return this.nodeType === 3 ? __borgor_get_text(this.__nodeId) : null; },
        set: function(v) { if (this.nodeType === 3) __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "innerText", {
        get: function() { return __borgor_get_text(this.__nodeId); },
        set: function(v) { __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "innerHTML", {
        get: function() { return __borgor_get_inner_html(this.__nodeId); },
        set: function(v) { __borgor_set_html(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "outerHTML", {
        get: function() { return __borgor_get_outer_html(this.__nodeId); }
    });
    Object.defineProperty(BorgorElement.prototype, "id", {
        get: function() { return __borgor_get_attr(this.__nodeId, "id") || ""; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "id", String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "className", {
        get: function() { return __borgor_get_attr(this.__nodeId, "class") || ""; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "class", String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "value", {
        get: function() { return __borgor_get_form_value(this.__nodeId); },
        set: function(v) { __borgor_set_form_value(this.__nodeId, String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "width", {
        get: function() { const v = __borgor_get_attr(this.__nodeId, "width"); return v ? Number(v) : 300; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "width", String(v)); }
    });
    Object.defineProperty(BorgorElement.prototype, "height", {
        get: function() { const v = __borgor_get_attr(this.__nodeId, "height"); return v ? Number(v) : 150; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "height", String(v)); }
    });
    BorgorElement.prototype.getAttribute = function(k) { return __borgor_get_attr(this.__nodeId, String(k)); };
    BorgorElement.prototype.setAttribute = function(k, v) { __borgor_set_attr(this.__nodeId, String(k), String(v)); };
    BorgorElement.prototype.removeAttribute = function(k) { __borgor_remove_attr(this.__nodeId, String(k)); };
    BorgorElement.prototype.hasAttribute = function(k) { return __borgor_get_attr(this.__nodeId, String(k)) !== null; };
    BorgorElement.prototype.appendChild = function(child) {
        if (child && typeof child.__nodeId === "number") {
            if (child.__isFragment) {
                for (const c of child.childNodes) __borgor_append_child(this.__nodeId, c.__nodeId);
            } else {
                __borgor_append_child(this.__nodeId, child.__nodeId);
            }
        }
        return child;
    };
    BorgorElement.prototype.insertBefore = function(newNode, refNode) {
        if (newNode && typeof newNode.__nodeId === "number") {
            const refId = refNode && typeof refNode.__nodeId === "number" ? refNode.__nodeId : -1;
            if (newNode.__isFragment) {
                for (const c of newNode.childNodes) __borgor_insert_before(this.__nodeId, c.__nodeId, refId);
            } else {
                __borgor_insert_before(this.__nodeId, newNode.__nodeId, refId);
            }
        }
        return newNode;
    };
    BorgorElement.prototype.replaceChild = function(newNode, oldNode) {
        this.insertBefore(newNode, oldNode);
        this.removeChild(oldNode);
        return oldNode;
    };
    BorgorElement.prototype.cloneNode = function(deep) {
        return wrapNode(__borgor_clone_node(this.__nodeId, !!deep));
    };
    BorgorElement.prototype.removeChild = function(child) {
        if (child && typeof child.__nodeId === "number") __borgor_remove_child(this.__nodeId, child.__nodeId);
        return child;
    };
    BorgorElement.prototype.remove = function() { __borgor_remove_self(this.__nodeId); };
    BorgorElement.prototype.focus = function() {};
    BorgorElement.prototype.blur = function() {};
    BorgorElement.prototype.contains = function(other) {
        if (!other || typeof other.__nodeId !== "number") return false;
        const chain = (__borgor_ancestor_chain(other.__nodeId) || "").split(",").filter(Boolean).map(Number);
        return chain.indexOf(this.__nodeId) !== -1;
    };
    BorgorElement.prototype.matches = function(sel) {
        const s = String(sel).trim();
        if (s.startsWith("#")) return this.id === s.slice(1);
        if (s.startsWith(".")) return this.classList.contains(s.slice(1));
        return this.tagName.toLowerCase() === s.toLowerCase();
    };
    BorgorElement.prototype.closest = function(sel) {
        let cur = this;
        while (cur && cur.nodeType === 1) {
            if (cur.matches(sel)) return cur;
            cur = cur.parentElement;
        }
        return null;
    };
    BorgorElement.prototype.querySelector = function(sel) {
        const matches = this.querySelectorAll(sel);
        return matches.length ? matches[0] : null;
    };
    BorgorElement.prototype.querySelectorAll = function(sel) {
        return __borgor_query_all(String(sel)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); }).filter(el => this === wrapNode(0) || this.contains(el));
    };
    BorgorElement.prototype.getBoundingClientRect = function() {
        try { return JSON.parse(__borgor_layout_rect(this.__nodeId)); }
        catch (_e) { return { x: 0, y: 0, left: 0, top: 0, right: 0, bottom: 0, width: 0, height: 0 }; }
    };
    Object.defineProperty(BorgorElement.prototype, "offsetWidth", { get: function() { return Math.round(this.getBoundingClientRect().width); } });
    Object.defineProperty(BorgorElement.prototype, "offsetHeight", { get: function() { return Math.round(this.getBoundingClientRect().height); } });
    Object.defineProperty(BorgorElement.prototype, "offsetLeft", { get: function() { return Math.round(this.getBoundingClientRect().x); } });
    Object.defineProperty(BorgorElement.prototype, "offsetTop", { get: function() { return Math.round(this.getBoundingClientRect().y); } });
    Object.defineProperty(BorgorElement.prototype, "clientWidth", { get: function() { return Math.round(this.getBoundingClientRect().width); } });
    Object.defineProperty(BorgorElement.prototype, "clientHeight", { get: function() { return Math.round(this.getBoundingClientRect().height); } });
    BorgorElement.prototype.scrollIntoView = function() {
        const r = this.getBoundingClientRect();
        __borgor_scroll_to(0, Math.max(0, r.top));
    };
    BorgorElement.prototype.getContext = function(kind) {
        if (String(kind).toLowerCase() === "2d") {
            const w = this.width || 300;
            const h = this.height || 150;
            __borgor_canvas_op(this.__nodeId, '{"op":"init"}', w, h);
            return makeCanvas2D(this.__nodeId);
        }
        return null;
    };
    BorgorElement.prototype.play = function() { __borgor_media_cmd(this.__nodeId, "play"); return Promise.resolve(); };
    BorgorElement.prototype.pause = function() { __borgor_media_cmd(this.__nodeId, "pause"); };
    BorgorElement.prototype.requestFullscreen = function() { __borgor_media_cmd(this.__nodeId, "fullscreen"); return Promise.resolve(); };
    BorgorElement.prototype.submit = function() { __borgor_submit_form(this.__nodeId); };
    BorgorElement.prototype.attachShadow = function(_opts) {
        if (!this.shadowRoot) {
            const root = g.document.createElement("shadow-root");
            this.shadowRoot = root;
            __borgor_append_child(this.__nodeId, root.__nodeId);
        }
        return this.shadowRoot;
    };
    BorgorElement.prototype.addEventListener = function(type, fn, opts) {
        if (typeof fn !== "function") return;
        if (!this.__listeners[type]) this.__listeners[type] = [];
        this.__listeners[type].push({ fn: fn, capture: normalizeCapture(opts) });
    };
    BorgorElement.prototype.removeEventListener = function(type, fn, opts) {
        var list = this.__listeners[type];
        if (!list) return;
        var cap = normalizeCapture(opts);
        this.__listeners[type] = list.filter(function(x) { return !(x.fn === fn && x.capture === cap); });
    };
    BorgorElement.prototype.dispatchEvent = function(ev) {
        ev.target = this;
        const chainIds = (__borgor_ancestor_chain(this.__nodeId) || "").split(",").filter(Boolean).map(Number);
        const path = chainIds.map(wrapNode).filter(Boolean);
        if (!path.length) path.push(this);

        // 1. Capture phase (root -> parent of target)
        ev.eventPhase = 1;
        for (let i = 0; i < path.length - 1 && !ev.cancelBubble; i++) {
            const el = path[i];
            ev.currentTarget = el;
            for (const entry of (el.__listeners[ev.type] || []).slice()) {
                if (entry.capture) {
                    entry.fn.call(el, ev);
                    if (ev._stopImmediate) break;
                }
            }
        }
        // 2. Target phase
        if (!ev.cancelBubble) {
            ev.eventPhase = 2;
            ev.currentTarget = this;
            for (const entry of (this.__listeners[ev.type] || []).slice()) {
                entry.fn.call(this, ev);
                if (ev._stopImmediate) break;
            }
        }
        // 3. Bubble phase (parent -> root -> document -> window)
        if (ev.bubbles && !ev.cancelBubble) {
            ev.eventPhase = 3;
            for (let i = path.length - 2; i >= 0 && !ev.cancelBubble; i--) {
                const el = path[i];
                ev.currentTarget = el;
                for (const entry of (el.__listeners[ev.type] || []).slice()) {
                    if (!entry.capture) {
                        entry.fn.call(el, ev);
                        if (ev._stopImmediate) break;
                    }
                }
            }
            if (!ev.cancelBubble) g.dispatchEvent(ev);
        }
        return !ev.defaultPrevented;
    };
    BorgorElement.prototype.click = function() {
        this.dispatchEvent(new g.MouseEvent("click", { bubbles: true, cancelable: true }));
    };

    g.Node = BorgorElement;
    g.Element = BorgorElement;
    g.HTMLElement = BorgorElement;
    g.SVGElement = BorgorElement;
    g.DocumentFragment = BorgorElement;
    g.Text = BorgorElement;
    g.Comment = BorgorElement;
    g.CharacterData = BorgorElement;
    g.EventTarget = BorgorElement;
    g.Document = Object;

    g.screen = g.screen || {
        width: Math.round(g.innerWidth || 1280),
        height: Math.round(g.innerHeight || 860),
        availWidth: Math.round(g.innerWidth || 1280),
        availHeight: Math.round(g.innerHeight || 860),
        colorDepth: 24,
        pixelDepth: 24
    };
    g.getComputedStyle = function(el) {
        return el && el.style ? el.style : { getPropertyValue: function() { return ""; } };
    };
    g.CSS = g.CSS || { supports: function() { return false; } };
    g.MessageChannel = g.MessageChannel || function() {
        var p1 = { onmessage: null, postMessage: function(d) { g.queueMicrotask(function() { if (p2.onmessage) p2.onmessage({ data: d }); }); } };
        var p2 = { onmessage: null, postMessage: function(d) { g.queueMicrotask(function() { if (p1.onmessage) p1.onmessage({ data: d }); }); } };
        this.port1 = p1;
        this.port2 = p2;
    };
    g.TextEncoder = g.TextEncoder || function() {
        this.encode = function(s) {
            var utf8 = unescape(encodeURIComponent(String(s || "")));
            var out = new Uint8Array(utf8.length);
            for (var i = 0; i < utf8.length; i++) out[i] = utf8.charCodeAt(i);
            return out;
        };
    };
    g.TextDecoder = g.TextDecoder || function() {
        this.decode = function(arr) {
            if (!arr) return "";
            var bytes = arr instanceof Uint8Array ? arr : new Uint8Array(arr);
            var s = "";
            for (var i = 0; i < bytes.length; i++) s += String.fromCharCode(bytes[i]);
            try { return decodeURIComponent(escape(s)); } catch (_e) { return s; }
        };
    };

    g.__borgor_elements = Object.create(null);
    function wrapNode(id) {
        if (id < 0) return null;
        if (!g.__borgor_elements[id]) g.__borgor_elements[id] = new BorgorElement(id);
        return g.__borgor_elements[id];
    }
    g.__borgor_wrap = wrapNode;
    g.__borgor_dispatch_node_event = function(nodeId, evType) {
        var el = wrapNode(nodeId);
        if (el) el.dispatchEvent(new g.Event(evType, { bubbles: true, cancelable: true }));
    };

    g.document = {
        readyState: "interactive",
        compatMode: "CSS1Compat",
        visibilityState: "visible",
        hidden: false,
        cookie: "",
        currentScript: null,
        get ownerDocument() { return g.document; },
        get title() { return __borgor_get_title(); },
        set title(v) { __borgor_set_title(String(v)); },
        get URL() { return __borgor_get_url(); },
        get body() { return wrapNode(__borgor_query("body")); },
        get head() { return wrapNode(__borgor_query("head")); },
        get documentElement() { return wrapNode(__borgor_query("html")); },
        get activeElement() { return wrapNode(__borgor_query("body")); },
        get scripts() { return g.document.querySelectorAll("script"); },
        hasFocus: function() { return true; },
        getElementById: function(id) { return wrapNode(__borgor_query("#" + id)); },
        querySelector: function(sel) { return wrapNode(__borgor_query(String(sel))); },
        querySelectorAll: function(sel) {
            return __borgor_query_all(String(sel)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); });
        },
        getElementsByTagName: function(tag) {
            return __borgor_query_all(String(tag)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); });
        },
        getElementsByClassName: function(cls) {
            return __borgor_query_all("." + String(cls)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); });
        },
        createElement: function(tag) { return wrapNode(__borgor_create_element(String(tag))); },
        createElementNS: function(_ns, tag) { return wrapNode(__borgor_create_element(String(tag))); },
        createTextNode: function(txt) { return wrapNode(__borgor_create_text(String(txt))); },
        createComment: function(_txt) {
            const c = wrapNode(__borgor_create_text(""));
            c.__isComment = true;
            return c;
        },
        createDocumentFragment: function() {
            const f = wrapNode(__borgor_create_element("borgor-fragment"));
            f.__isFragment = true;
            return f;
        },
        createEvent: function(kind) { return new g.Event(kind || "Event", { bubbles: true, cancelable: true }); },
        adoptNode: function(n) { return n; },
        importNode: function(n, deep) { return n && n.cloneNode ? n.cloneNode(deep) : n; },
        addEventListener: g.addEventListener,
        removeEventListener: g.removeEventListener,
        dispatchEvent: g.dispatchEvent
    };

    g.__borgor_modules = Object.create(null);
})(globalThis);
