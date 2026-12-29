(function(g) {
    const cfg = g.__BORGOR_CFG || {};
    g.window = g;
    g.self = g;
    g.globalThis = g;
    g.top = g;
    g.parent = g;
    g.frames = g;
    g.innerWidth = __borgor_viewport_w();
    g.innerHeight = __borgor_viewport_h();
    g.devicePixelRatio = 1;
    g.scrollX = 0;
    g.scrollY = 0;
    g.pageXOffset = 0;
    g.pageYOffset = 0;

    function _fmtConsoleArg(a) {
        if (a && typeof a === "object" && a.stack) {
            return String(a) + "\n" + String(a.stack);
        }
        return String(a);
    }
    g.console = {
        log: function() { __borgor_console(0, Array.prototype.slice.call(arguments).map(String).join(" ")); },
        info: function() { __borgor_console(1, Array.prototype.slice.call(arguments).map(String).join(" ")); },
        warn: function() { __borgor_console(2, Array.prototype.slice.call(arguments).map(_fmtConsoleArg).join(" ")); },
        error: function() { __borgor_console(3, Array.prototype.slice.call(arguments).map(_fmtConsoleArg).join(" ")); },
        debug: function() { __borgor_console(0, Array.prototype.slice.call(arguments).map(String).join(" ")); },
    };
    g.reportError = g.reportError || function(err) {
        if (g.console && g.console.error) g.console.error(err);
    };

    const _t0 = Date.now();
    const _perfEntries = [];
    g.performance = {
        now: function() { return Date.now() - _t0; },
        timeOrigin: _t0,
        timing: {
            navigationStart: _t0,
            unloadEventStart: _t0,
            unloadEventEnd: _t0,
            redirectStart: 0,
            redirectEnd: 0,
            fetchStart: _t0,
            domainLookupStart: _t0,
            domainLookupEnd: _t0,
            connectStart: _t0,
            connectEnd: _t0,
            secureConnectionStart: _t0,
            requestStart: _t0,
            responseStart: _t0 + 1,
            responseEnd: _t0 + 2,
            domLoading: _t0 + 2,
            domInteractive: _t0 + 5,
            domContentLoadedEventStart: _t0 + 6,
            domContentLoadedEventEnd: _t0 + 6,
            domComplete: _t0 + 8,
            loadEventStart: _t0 + 8,
            loadEventEnd: _t0 + 8,
        },
        navigation: { type: 0, redirectCount: 0 },
        mark: function(name, opts) {
            var t = (opts && typeof opts.startTime === "number") ? opts.startTime : g.performance.now();
            var entry = { name: String(name), entryType: "mark", startTime: t, duration: 0, detail: opts ? opts.detail : null };
            _perfEntries.push(entry);
            return entry;
        },
        measure: function(name, startMark, endMark) {
            var s = 0, e = g.performance.now();
            if (typeof startMark === "string") {
                for (var i = _perfEntries.length - 1; i >= 0; i--) {
                    if (_perfEntries[i].name === startMark) { s = _perfEntries[i].startTime; break; }
                }
            }
            if (typeof endMark === "string") {
                for (var j = _perfEntries.length - 1; j >= 0; j--) {
                    if (_perfEntries[j].name === endMark) { e = _perfEntries[j].startTime; break; }
                }
            }
            var entry = { name: String(name), entryType: "measure", startTime: s, duration: Math.max(0, e - s) };
            _perfEntries.push(entry);
            return entry;
        },
        clearMarks: function(name) {
            for (var i = _perfEntries.length - 1; i >= 0; i--) {
                if (_perfEntries[i].entryType === "mark" && (!name || _perfEntries[i].name === name)) _perfEntries.splice(i, 1);
            }
        },
        clearMeasures: function(name) {
            for (var i = _perfEntries.length - 1; i >= 0; i--) {
                if (_perfEntries[i].entryType === "measure" && (!name || _perfEntries[i].name === name)) _perfEntries.splice(i, 1);
            }
        },
        getEntries: function() { return _perfEntries.slice(); },
        getEntriesByType: function(t) { return _perfEntries.filter(function(e) { return e.entryType === t; }); },
        getEntriesByName: function(n, t) { return _perfEntries.filter(function(e) { return e.name === n && (!t || e.entryType === t); }); },
        toJSON: function() { return { timing: g.performance.timing, navigation: g.performance.navigation }; },
    };
    g.PerformanceObserver = g.PerformanceObserver || function(cb) {
        this._cb = cb;
        this.observe = function() {};
        this.disconnect = function() {};
        this.takeRecords = function() { return []; };
    };
    g.PerformanceObserver.supportedEntryTypes = ["mark", "measure", "navigation", "resource"];
    g.requestIdleCallback = g.requestIdleCallback || function(cb) {
        return g.setTimeout(function() { cb({ didTimeout: false, timeRemaining: function() { return 16; } }); }, 0);
    };
    g.cancelIdleCallback = g.cancelIdleCallback || function(id) { g.clearTimeout(id); };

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

    g.queueMicrotask = function(cb) {
        if (typeof cb === "function") {
            Promise.resolve().then(function() {
                cb();
            }).catch(function(e) {
                if (g.console) g.console.error("Microtask error:", e && (e.stack || e));
            });
        }
    };
    g.__borgor_drain_microtasks = function() {};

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
        },
        permissions: {
            query: function(desc) {
                var name = (desc && desc.name) ? String(desc.name) : "";
                var st = {
                    name: name,
                    state: "prompt",
                    status: "prompt",
                    onchange: null,
                    addEventListener: function() {},
                    removeEventListener: function() {},
                    dispatchEvent: function() { return true; }
                };
                return Promise.resolve(st);
            }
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
    URLSearchParams.prototype.entries = function() {
        return this._pairs.map(function(p) { return [p[0], p[1]]; })[Symbol.iterator]();
    };
    URLSearchParams.prototype.keys = function() {
        return this._pairs.map(function(p) { return p[0]; })[Symbol.iterator]();
    };
    URLSearchParams.prototype.values = function() {
        return this._pairs.map(function(p) { return p[1]; })[Symbol.iterator]();
    };
    URLSearchParams.prototype[Symbol.iterator] = URLSearchParams.prototype.entries;
    URLSearchParams.prototype.sort = function() {
        this._pairs.sort(function(a, b) { return a[0] < b[0] ? -1 : (a[0] > b[0] ? 1 : 0); });
    };
    Object.defineProperty(URLSearchParams.prototype, "size", {
        configurable: true,
        get: function() { return this._pairs.length; }
    });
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
        this.type = type !== undefined ? String(type) : "";
        this.bubbles = !!(opts && opts.bubbles);
        this.cancelable = !!(opts && opts.cancelable);
        this.defaultPrevented = false;
        this.cancelBubble = false;
        this._stopImmediate = false;
        this.target = null;
        this.currentTarget = null;
        this.eventPhase = 0;
        this.timeStamp = g.performance ? g.performance.now() : 0;
    };
    g.Event.CAPTURING_PHASE = 1;
    g.Event.AT_TARGET = 2;
    g.Event.BUBBLING_PHASE = 3;
    g.Event.prototype.preventDefault = function() { if (this.cancelable) this.defaultPrevented = true; };
    g.Event.prototype.stopPropagation = function() { this.cancelBubble = true; };
    g.Event.prototype.stopImmediatePropagation = function() { this.cancelBubble = true; this._stopImmediate = true; };
    g.Event.prototype.initEvent = function(type, bubbles, cancelable) {
        this.type = String(type);
        this.bubbles = !!bubbles;
        this.cancelable = !!cancelable;
    };
    g.CustomEvent = function(type, opts) {
        g.Event.call(this, type, opts);
        this.detail = opts ? opts.detail : null;
    };
    g.CustomEvent.prototype = Object.create(g.Event.prototype);
    g.CustomEvent.prototype.constructor = g.CustomEvent;
    g.CustomEvent.prototype.initCustomEvent = function(type, bubbles, cancelable, detail) {
        this.initEvent(type, bubbles, cancelable);
        this.detail = detail === undefined ? null : detail;
    };
    g.UIEvent = function(type, opts) {
        g.Event.call(this, type, opts);
        this.detail = (opts && opts.detail) || 0;
        this.view = (opts && opts.view) || g;
    };
    g.UIEvent.prototype = Object.create(g.Event.prototype);
    g.UIEvent.prototype.constructor = g.UIEvent;
    g.MouseEvent = function(type, opts) {
        g.UIEvent.call(this, type, opts);
        this.clientX = (opts && opts.clientX) || 0;
        this.clientY = (opts && opts.clientY) || 0;
        this.button = (opts && opts.button) || 0;
    };
    g.MouseEvent.prototype = Object.create(g.UIEvent.prototype);
    g.MouseEvent.prototype.constructor = g.MouseEvent;
    g.KeyboardEvent = function(type, opts) {
        g.UIEvent.call(this, type, opts);
        this.key = (opts && opts.key) || "";
        this.code = (opts && opts.code) || "";
    };
    g.KeyboardEvent.prototype = Object.create(g.UIEvent.prototype);
    g.KeyboardEvent.prototype.constructor = g.KeyboardEvent;
    ["FocusEvent", "InputEvent", "MessageEvent", "ErrorEvent", "PromiseRejectionEvent", "HashChangeEvent", "PopStateEvent", "PageTransitionEvent", "AnimationEvent", "TransitionEvent", "WheelEvent", "PointerEvent", "TouchEvent", "DragEvent", "ClipboardEvent", "ProgressEvent", "StorageEvent", "CloseEvent", "SubmitEvent", "ToggleEvent", "CompositionEvent", "SecurityPolicyViolationEvent", "BeforeUnloadEvent", "MediaQueryListEvent"].forEach(function(name) {
        g[name] = function(type, opts) {
            g.Event.call(this, type, opts);
            if (opts && typeof opts === "object") Object.assign(this, opts);
        };
        g[name].prototype = Object.create(g.Event.prototype);
        g[name].prototype.constructor = g[name];
    });
    g.DOMException = g.DOMException || function(message, name) {
        this.message = message ? String(message) : "";
        this.name = name ? String(name) : "Error";
    };
    g.DOMException.prototype = Object.create(Error.prototype);
    g.DOMException.prototype.constructor = g.DOMException;

    g.__borgor_listeners = Object.create(null);
    function normalizeCapture(opts) {
        return typeof opts === "boolean" ? opts : !!(opts && opts.capture);
    }

    // Fetch / Headers / Request / Response / AbortController / XHR
    function Headers(init) {
        this._map = Object.create(null);
        if (init && typeof init === "object") {
            if (Array.isArray(init)) {
                for (const row of init) this.append(row[0], row[1]);
            } else if (init._map) {
                for (const k of Object.keys(init._map)) this._map[k] = init._map[k];
            } else if (typeof init[Symbol.iterator] === "function") {
                for (const row of init) this.append(row[0], row[1]);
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
    Headers.prototype.entries = function() {
        return this._toPairs()[Symbol.iterator]();
    };
    Headers.prototype.keys = function() {
        return Object.keys(this._map)[Symbol.iterator]();
    };
    Headers.prototype.values = function() {
        var m = this._map;
        return Object.keys(m).map(function(k) { return m[k]; })[Symbol.iterator]();
    };
    Headers.prototype[Symbol.iterator] = Headers.prototype.entries;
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

    function ReadableStream(underlyingSource) {
        var chunks = [];
        var closed = false;
        var errored = false;
        var errVal = undefined;
        var waitingResolvers = [];
        this.locked = false;
        var self = this;
        var controller = {
            desiredSize: 1,
            enqueue: function(chunk) {
                if (closed || errored) return;
                if (waitingResolvers.length > 0) {
                    var res = waitingResolvers.shift();
                    res.resolve({ value: chunk, done: false });
                } else {
                    chunks.push(chunk);
                }
            },
            close: function() {
                if (closed || errored) return;
                closed = true;
                while (waitingResolvers.length > 0) {
                    waitingResolvers.shift().resolve({ value: undefined, done: true });
                }
            },
            error: function(e) {
                if (closed || errored) return;
                errored = true;
                errVal = e;
                while (waitingResolvers.length > 0) {
                    waitingResolvers.shift().reject(e);
                }
            }
        };
        if (underlyingSource && typeof underlyingSource.start === "function") {
            try {
                var startRes = underlyingSource.start(controller);
                if (startRes && typeof startRes.then === "function") {
                    startRes.catch(function(e) { controller.error(e); });
                }
            } catch (e) {
                controller.error(e);
            }
        }
        function pullNext() {
            if (errored) return Promise.reject(errVal);
            if (chunks.length > 0) {
                return Promise.resolve({ value: chunks.shift(), done: false });
            }
            if (closed) return Promise.resolve({ value: undefined, done: true });
            if (underlyingSource && typeof underlyingSource.pull === "function") {
                try {
                    var pr = underlyingSource.pull(controller);
                    if (pr && typeof pr.then === "function") {
                        return pr.then(function() {
                            if (errored) return Promise.reject(errVal);
                            if (chunks.length > 0) return { value: chunks.shift(), done: false };
                            if (closed) return { value: undefined, done: true };
                            return new Promise(function(resolve, reject) {
                                waitingResolvers.push({ resolve: resolve, reject: reject });
                            });
                        });
                    }
                } catch (e) {
                    controller.error(e);
                    return Promise.reject(e);
                }
            }
            if (chunks.length > 0) return Promise.resolve({ value: chunks.shift(), done: false });
            if (closed) return Promise.resolve({ value: undefined, done: true });
            return new Promise(function(resolve, reject) {
                waitingResolvers.push({ resolve: resolve, reject: reject });
            });
        }
        this.cancel = function(reason) {
            closed = true;
            chunks.length = 0;
            while (waitingResolvers.length > 0) {
                waitingResolvers.shift().resolve({ value: undefined, done: true });
            }
            if (underlyingSource && typeof underlyingSource.cancel === "function") {
                return Promise.resolve(underlyingSource.cancel(reason));
            }
            return Promise.resolve();
        };
        this.getReader = function() {
            self.locked = true;
            return {
                closed: Promise.resolve(),
                read: function() { return pullNext(); },
                releaseLock: function() { self.locked = false; },
                cancel: function(reason) { self.locked = false; return self.cancel(reason); }
            };
        };
        this[Symbol.asyncIterator] = function() {
            var r = self.getReader();
            return {
                next: function() { return r.read(); },
                return: function() { return r.cancel().then(function() { return { value: undefined, done: true }; }); }
            };
        };
    }
    ReadableStream.from = function(asyncIterable) {
        var it = null;
        return new ReadableStream({
            pull: function(ctrl) {
                if (!it) {
                    it = asyncIterable[Symbol.asyncIterator]
                        ? asyncIterable[Symbol.asyncIterator]()
                        : asyncIterable[Symbol.iterator]();
                }
                return Promise.resolve(it.next()).then(function(step) {
                    if (step.done) ctrl.close();
                    else ctrl.enqueue(step.value);
                });
            },
            cancel: function() {
                if (it && typeof it.return === "function") return it.return();
            }
        });
    };
    g.ReadableStream = g.ReadableStream || ReadableStream;
    g.WritableStream = g.WritableStream || function(sink) {
        this.locked = false;
        this.getWriter = function() {
            return {
                write: function(c) { return Promise.resolve(sink && sink.write ? sink.write(c) : undefined); },
                close: function() { return Promise.resolve(sink && sink.close ? sink.close() : undefined); },
                abort: function(r) { return Promise.resolve(sink && sink.abort ? sink.abort(r) : undefined); },
                releaseLock: function() {}
            };
        };
    };
    g.TransformStream = g.TransformStream || function() {
        this.readable = new g.ReadableStream();
        this.writable = new g.WritableStream();
    };

    function Response(body, init) {
        if (body instanceof Uint8Array) {
            this._bodyBytes = body;
            this._bodyText = g.TextDecoder ? new g.TextDecoder().decode(body) : "";
        } else {
            this._bodyBytes = null;
            this._bodyText = body == null ? "" : String(body);
        }
        this.status = (init && init.status) || 200;
        this.statusText = (init && init.statusText) || "OK";
        this.ok = this.status >= 200 && this.status < 300;
        this.url = (init && init.url) || "";
        this.headers = new Headers(init && init.headers);
        this.bodyUsed = false;
        var self = this;
        var sent = false;
        this.body = new g.ReadableStream({
            pull: function(ctrl) {
                if (!sent) {
                    sent = true;
                    self.bodyUsed = true;
                    var bytes = self._bodyBytes || (g.TextEncoder ? new g.TextEncoder().encode(self._bodyText) : new Uint8Array(0));
                    if (bytes.length > 0) ctrl.enqueue(bytes);
                }
                ctrl.close();
            }
        });
    }
    Response.prototype.text = function() { this.bodyUsed = true; return Promise.resolve(this._bodyText); };
    Response.prototype.json = function() {
        this.bodyUsed = true;
        try { return Promise.resolve(JSON.parse(this._bodyText)); }
        catch (e) { return Promise.reject(e); }
    };
    Response.prototype.bytes = function() {
        this.bodyUsed = true;
        if (this._bodyBytes) return Promise.resolve(this._bodyBytes.slice());
        if (g.TextEncoder) return Promise.resolve(new g.TextEncoder().encode(this._bodyText));
        var view = new Uint8Array(this._bodyText.length);
        for (var i = 0; i < this._bodyText.length; i++) view[i] = this._bodyText.charCodeAt(i) & 0xff;
        return Promise.resolve(view);
    };
    Response.prototype.arrayBuffer = function() {
        return this.bytes().then(function(u8) { return u8.buffer; });
    };
    Response.prototype.blob = function() {
        this.bodyUsed = true;
        return Promise.resolve(new g.Blob([this._bodyText], { type: this.headers.get("content-type") || "" }));
    };
    Response.prototype.clone = function() {
        return new Response(this._bodyBytes || this._bodyText, { status: this.status, statusText: this.statusText, url: this.url, headers: this.headers });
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
    function makeIdbEventTarget(obj) {
        obj._listeners = {};
        obj.addEventListener = function(type, fn) {
            if (typeof fn !== "function") return;
            if (!obj._listeners[type]) obj._listeners[type] = [];
            obj._listeners[type].push(fn);
        };
        obj.removeEventListener = function(type, fn) {
            if (!obj._listeners[type]) return;
            obj._listeners[type] = obj._listeners[type].filter(function(f) { return f !== fn; });
        };
        obj.dispatchEvent = function(ev) {
            var h = obj["on" + ev.type];
            if (typeof h === "function") h.call(obj, ev);
            var list = obj._listeners[ev.type] || [];
            for (var i = 0; i < list.length; i++) list[i].call(obj, ev);
            return true;
        };
        return obj;
    }
    function IDBRequest() {
        this.result = undefined;
        this.error = null;
        this.readyState = "pending";
        this.source = null;
        this.transaction = null;
        this.onsuccess = null;
        this.onerror = null;
        makeIdbEventTarget(this);
    }
    function domStringList(arr) {
        arr = Array.isArray(arr) ? arr : [];
        Object.defineProperty(arr, "contains", { value: function(x) { return this.indexOf(String(x)) >= 0; }, enumerable: false, configurable: true });
        Object.defineProperty(arr, "item", { value: function(i) { return this[i] === undefined ? null : this[i]; }, enumerable: false, configurable: true });
        return arr;
    }
    function makeStoreWrapper(dbName, storeName, tx) {
        function opReq(op, key, val) {
            const req = new IDBRequest();
            req.transaction = tx || null;
            if (tx) tx._pending += 1;
            g.queueMicrotask(function() {
                try {
                    const raw = __borgor_idb_op("", JSON.stringify({
                        op: op, db: dbName, store: storeName,
                        key: key == null ? "" : String(key),
                        value: val === undefined ? null : val
                    }));
                    const res = JSON.parse(raw);
                    req.result = res.values !== undefined ? res.values : res.value;
                    req.readyState = "done";
                    req.dispatchEvent({ type: "success", target: req });
                } catch (e) {
                    req.error = e;
                    req.readyState = "done";
                    req.dispatchEvent({ type: "error", target: req });
                    if (tx) {
                        tx.error = e;
                        tx.dispatchEvent({ type: "error", target: tx });
                    }
                } finally {
                    if (tx) {
                        tx._pending -= 1;
                        tx._scheduleComplete();
                    }
                }
            });
            return req;
        }
        function makeIndex(idxName) {
            return {
                name: idxName,
                get: function(k) { return opReq("get", k); },
                getKey: function(k) { return opReq("get", k); },
                getAll: function() { return opReq("getAll", ""); },
                getAllKeys: function() { return opReq("getAllKeys", ""); },
                count: function() { return opReq("count", ""); },
                openCursor: function() { return opReq("getAll", ""); },
                openKeyCursor: function() { return opReq("getAll", ""); }
            };
        }
        var store = {
            name: storeName,
            transaction: tx || null,
            indexNames: domStringList([]),
            put: function(value, key) {
                const k = key != null ? key : (value && value.id != null ? value.id : "item");
                return opReq("put", k, value);
            },
            add: function(value, key) { return this.put(value, key); },
            get: function(key) { return opReq("get", key); },
            getKey: function(key) { return opReq("get", key); },
            getAll: function() { return opReq("getAll", ""); },
            getAllKeys: function() { return opReq("getAllKeys", ""); },
            count: function() { return opReq("count", ""); },
            delete: function(key) { return opReq("delete", key); },
            clear: function() { return opReq("clear", ""); },
            createIndex: function(name) {
                if (store.indexNames.indexOf(String(name)) < 0) store.indexNames.push(String(name));
                return makeIndex(String(name));
            },
            index: function(name) {
                return makeIndex(String(name));
            },
            openCursor: function() { return opReq("getAll", ""); },
            openKeyCursor: function() { return opReq("getAll", ""); }
        };
        return store;
    }
    function makeIdbTransaction(db, dbName, storeNames, mode) {
        var tx = makeIdbEventTarget({
            db: db,
            mode: mode || "readonly",
            error: null,
            oncomplete: null,
            onerror: null,
            onabort: null,
            _pending: 0,
            _completed: false,
            _scheduled: false,
            objectStoreNames: domStringList(Array.isArray(storeNames) ? storeNames.slice() : [String(storeNames)]),
            objectStore: function(sn) {
                var targetName = String(sn || (Array.isArray(storeNames) ? storeNames[0] : storeNames));
                return makeStoreWrapper(dbName, targetName, tx);
            },
            abort: function() {
                tx._completed = true;
                tx.dispatchEvent({ type: "abort", target: tx });
            },
            _scheduleComplete: function() {
                if (tx._completed || tx._scheduled || tx._pending > 0) return;
                tx._scheduled = true;
                g.queueMicrotask(function() {
                    tx._scheduled = false;
                    if (!tx._completed && tx._pending === 0) {
                        tx._completed = true;
                        tx.dispatchEvent({ type: "complete", target: tx });
                    }
                });
            }
        });
        if (tx.objectStoreNames.length === 1) {
            Object.defineProperty(tx, "store", { get: function() { return tx.objectStore(tx.objectStoreNames[0]); }, configurable: true });
        }
        tx._scheduleComplete();
        return tx;
    }
    g.indexedDB = {
        open: function(name, version) {
            const req = new IDBRequest();
            const dbName = String(name || "default");
            const ver = Number(version) || 1;
            g.queueMicrotask(function() {
                const raw = __borgor_idb_op("", JSON.stringify({ op: "open", db: dbName, version: ver }));
                const res = JSON.parse(raw);
                const db = makeIdbEventTarget({
                    name: dbName,
                    version: res.version || ver,
                    objectStoreNames: domStringList(res.stores || []),
                    onclose: null,
                    onversionchange: null,
                    createObjectStore: function(storeName) {
                        __borgor_idb_op("", JSON.stringify({ op: "createStore", db: dbName, store: String(storeName) }));
                        if (!db.objectStoreNames.includes(String(storeName))) db.objectStoreNames.push(String(storeName));
                        return makeStoreWrapper(dbName, String(storeName), req.transaction);
                    },
                    deleteObjectStore: function(storeName) {
                        db.objectStoreNames = domStringList(db.objectStoreNames.filter(function(s) { return s !== String(storeName); }));
                    },
                    transaction: function(storeNames, mode) {
                        return makeIdbTransaction(db, dbName, storeNames, mode);
                    },
                    close: function() {}
                });
                ["getFromIndex", "getAllFromIndex", "getKeyFromIndex", "getAllKeysFromIndex", "countFromIndex"].forEach(function(m) {
                    var im = m.replace("FromIndex", "").replace(/^./, function(c) { return c.toLowerCase(); });
                    db[m] = function(storeName, indexName) {
                        var rest = Array.prototype.slice.call(arguments, 2);
                        var st = makeIdbTransaction(db, dbName, [String(storeName)], "readonly").objectStore(String(storeName));
                        var ix = st.index(String(indexName));
                        return ix[im].apply(ix, rest);
                    };
                });
                ["count", "get", "getKey", "getAll", "getAllKeys", "put", "add", "delete", "clear"].forEach(function(m) {
                    db[m] = function(storeName) {
                        var rest = Array.prototype.slice.call(arguments, 1);
                        var st = makeIdbTransaction(db, dbName, [String(storeName)], "readwrite").objectStore(String(storeName));
                        return st[m].apply(st, rest);
                    };
                });
                req.result = db;
                req.readyState = "done";
                if (res.upgradeNeeded && (req.onupgradeneeded || (req._listeners && req._listeners.upgradeneeded))) {
                    req.transaction = makeIdbTransaction(db, dbName, db.objectStoreNames, "versionchange");
                    req.dispatchEvent({ type: "upgradeneeded", target: req, oldVersion: 0, newVersion: db.version });
                    req.transaction = null;
                }
                req.dispatchEvent({ type: "success", target: req });
            });
            return req;
        },
        deleteDatabase: function(name) {
            const req = new IDBRequest();
            g.queueMicrotask(function() {
                req.result = undefined;
                req.readyState = "done";
                req.dispatchEvent({ type: "success", target: req });
            });
            return req;
        }
    };
    g.IDBRequest = IDBRequest;
    g.IDBOpenDBRequest = IDBRequest;
    g.IDBDatabase = function() {};
    g.IDBTransaction = function() {};
    g.IDBIndex = function() {};
    g.IDBIndex.prototype = Object.create(Object.prototype);
    g.IDBCursor = function() {};
    g.IDBCursor.prototype.advance = function() {};
    g.IDBCursor.prototype.continue = function() {};
    g.IDBCursor.prototype.continuePrimaryKey = function() {};
    g.IDBObjectStore = function() {};
    g.IDBObjectStore.prototype.createIndex = function() { return new g.IDBIndex(); };
    g.IDBObjectStore.prototype.index = function() { return new g.IDBIndex(); };
    g.IDBKeyRange = {
        only: function(v) { return { lower: v, upper: v }; },
        bound: function(l, u) { return { lower: l, upper: u }; },
        lowerBound: function(l) { return { lower: l }; },
        upperBound: function(u) { return { upper: u }; }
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
            createImageData: function(wOrImg, h) {
                var w = (wOrImg && typeof wOrImg === "object") ? (Number(wOrImg.width) || 1) : (Number(wOrImg) || 1);
                var hh = (wOrImg && typeof wOrImg === "object") ? (Number(wOrImg.height) || 1) : (Number(h) || 1);
                return { width: w, height: hh, data: new Uint8ClampedArray(w * hh * 4) };
            },
            putImageData: function(imgData, dx, dy) {
                if (!imgData || !imgData.data) return;
                __borgor_canvas_op(nodeId, JSON.stringify({
                    op: "putImageData",
                    x: Number(dx) || 0,
                    y: Number(dy) || 0,
                    w: Number(imgData.width) || 0,
                    h: Number(imgData.height) || 0,
                    data: Array.from(imgData.data)
                }), 0, 0);
            },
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

    g.__borgor_intersection_observers = [];
    g.IntersectionObserver = function(cb, options) {
        this._cb = cb;
        this._targets = [];
        this._state = new Map();
        this.root = (options && options.root) || null;
        this.rootMargin = (options && options.rootMargin) || "0px";
        this.thresholds = [0];
        g.__borgor_intersection_observers.push(this);
    };
    g.IntersectionObserver.prototype._margin = function() {
        var first = String(this.rootMargin).trim().split(/\s+/)[0] || "0px";
        var n = parseFloat(first) || 0;
        return first.indexOf("%") >= 0 ? (n / 100) * g.innerHeight : n;
    };
    g.IntersectionObserver.prototype._measure = function(target) {
        var rect = target.getBoundingClientRect ? target.getBoundingClientRect() : { top: 0, left: 0, width: 0, height: 0, right: 0, bottom: 0 };
        // Elements without a computed layout yet are reported as intersecting
        // so lazy-render wrappers do not permanently hide fresh content.
        var unlaid = rect.width === 0 && rect.height === 0;
        var m = this._margin();
        var visible = unlaid || (rect.bottom >= -m && rect.top <= g.innerHeight + m);
        return { rect: rect, visible: visible };
    };
    g.IntersectionObserver.prototype._check = function(target, force) {
        var r = this._measure(target);
        var prev = this._state.get(target);
        if (!force && prev === r.visible) return;
        this._state.set(target, r.visible);
        this._cb([{ target: target, isIntersecting: r.visible, intersectionRatio: r.visible ? 1.0 : 0.0, boundingClientRect: r.rect, intersectionRect: r.rect, rootBounds: null, time: g.performance ? g.performance.now() : 0 }], this);
    };
    g.IntersectionObserver.prototype.observe = function(target) {
        if (!target || this._targets.indexOf(target) >= 0) return;
        this._targets.push(target);
        var self = this;
        g.queueMicrotask(function() {
            if (self._targets.indexOf(target) >= 0) self._check(target, true);
        });
    };
    g.IntersectionObserver.prototype.unobserve = function(t) { this._targets = this._targets.filter(x => x !== t); this._state.delete(t); };
    g.IntersectionObserver.prototype.disconnect = function() { this._targets = []; this._state.clear(); };
    g.IntersectionObserver.prototype.takeRecords = function() { return []; };
    g.__borgor_flush_intersection_observers = function() {
        for (const obs of g.__borgor_intersection_observers) {
            for (const t of obs._targets.slice()) obs._check(t, false);
        }
    };

    const _customRegistry = Object.create(null);
    const _customWaiters = Object.create(null);
    function upgradeElement(el, ctor) {
        if (el.__upgraded) return;
        el.__upgraded = true;
        Object.setPrototypeOf(el, ctor.prototype);
        g.__borgor_upgrading = el;
        try {
            new ctor();
        } catch (e) {
            if (g.console && g.console.error) g.console.error("custom element upgrade failed:", e && (e.stack || e.message || e));
        }
        g.__borgor_upgrading = null;
        var observed = ctor.observedAttributes;
        if (observed && typeof el.attributeChangedCallback === "function") {
            for (var oi = 0; oi < observed.length; oi++) {
                var av = el.getAttribute(observed[oi]);
                if (av !== null) {
                    try { el.attributeChangedCallback(observed[oi], null, av); } catch (_e) {}
                }
            }
        }
        if (typeof el.connectedCallback === "function" && el.isConnected) {
            el.__connectedFired = true;
            try { el.connectedCallback(); } catch (e) {
                if (g.console && g.console.error) g.console.error("connectedCallback failed:", e && (e.stack || e.message || e));
            }
        }
    }
    function upgradeTag(tag) {
        const ctor = _customRegistry[tag];
        if (!ctor) return;
        const els = g.document.querySelectorAll(tag);
        for (const el of els) upgradeElement(el, ctor);
    }
    g.__borgor_upgrade_element = function(el, tag) {
        var ctor = _customRegistry[String(tag).toLowerCase()];
        if (ctor) upgradeElement(el, ctor);
        return el;
    };
    g.__borgor_custom_tag_for = function(ctor) {
        for (const k of Object.keys(_customRegistry)) if (_customRegistry[k] === ctor) return k;
        return null;
    };
    g.customElements = {
        define: function(name, ctor) {
            const key = String(name).toLowerCase();
            _customRegistry[key] = ctor;
            upgradeTag(key);
            const waiters = _customWaiters[key];
            if (waiters) {
                delete _customWaiters[key];
                waiters.forEach(function(res) { res(ctor); });
            }
        },
        get: function(name) { return _customRegistry[String(name).toLowerCase()]; },
        whenDefined: function(name) {
            const key = String(name).toLowerCase();
            if (_customRegistry[key]) return Promise.resolve(_customRegistry[key]);
            return new Promise(function(res) {
                (_customWaiters[key] = _customWaiters[key] || []).push(res);
            });
        },
        upgrade: function(root) {
            if (!root) return;
            for (const tag of Object.keys(_customRegistry)) upgradeTag(tag);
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

    // Distinct DOM prototype hierarchy (EventTarget -> Node -> Element -> HTMLElement / SVGElement / ShadowRoot / Document)
    function EventTarget() {}
    function Node() {}
    Node.prototype = Object.create(EventTarget.prototype);
    Node.prototype.constructor = Node;
    Node.ELEMENT_NODE = 1;
    Node.TEXT_NODE = 3;
    Node.COMMENT_NODE = 8;
    Node.DOCUMENT_NODE = 9;
    Node.DOCUMENT_FRAGMENT_NODE = 11;

    function CharacterData() {}
    CharacterData.prototype = Object.create(Node.prototype);
    CharacterData.prototype.constructor = CharacterData;
    function Text() {}
    Text.prototype = Object.create(CharacterData.prototype);
    Text.prototype.constructor = Text;
    function Comment() {}
    Comment.prototype = Object.create(CharacterData.prototype);
    Comment.prototype.constructor = Comment;

    function DocumentFragment() {}
    DocumentFragment.prototype = Object.create(Node.prototype);
    DocumentFragment.prototype.constructor = DocumentFragment;

    function ShadowRoot() {}
    ShadowRoot.prototype = Object.create(DocumentFragment.prototype);
    ShadowRoot.prototype.constructor = ShadowRoot;

    function Element() {}
    Element.prototype = Object.create(Node.prototype);
    Element.prototype.constructor = Element;

    function HTMLElement() {
        if (g.__borgor_upgrading) {
            var up = g.__borgor_upgrading;
            g.__borgor_upgrading = null;
            return up;
        }
        var nt = new.target;
        if (nt && nt !== HTMLElement) {
            var tag = g.__borgor_custom_tag_for(nt);
            if (tag) {
                var made = g.document.createElement(tag);
                made.__upgraded = true;
                Object.setPrototypeOf(made, nt.prototype);
                return made;
            }
        }
    }
    HTMLElement.prototype = Object.create(Element.prototype);
    HTMLElement.prototype.constructor = HTMLElement;

    function SVGElement() {}
    SVGElement.prototype = Object.create(Element.prototype);
    SVGElement.prototype.constructor = SVGElement;

    function Document() {}
    Document.prototype = Object.create(Node.prototype);
    Document.prototype.constructor = Document;
    function HTMLDocument() {}
    HTMLDocument.prototype = Object.create(Document.prototype);
    HTMLDocument.prototype.constructor = HTMLDocument;

    function parseStyleString(raw) {
        var pairs = [];
        var parts = String(raw || "").split(";");
        for (var i = 0; i < parts.length; i++) {
            var part = parts[i].trim();
            if (!part) continue;
            var idx = part.indexOf(":");
            if (idx <= 0) continue;
            var k = part.slice(0, idx).trim().toLowerCase();
            var v = part.slice(idx + 1).trim();
            var found = false;
            for (var j = 0; j < pairs.length; j++) {
                if (pairs[j][0] === k) {
                    pairs[j][1] = v;
                    found = true;
                    break;
                }
            }
            if (!found) pairs.push([k, v]);
        }
        return pairs;
    }

    function camelToKebab(prop) {
        var s = String(prop);
        if (s === "cssFloat") return "float";
        if (s.indexOf("--") === 0) return s;
        return s.replace(/[A-Z]/g, function(m) { return "-" + m.toLowerCase(); }).toLowerCase();
    }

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
            toggle: function(cls, force) {
                if (force === true) { this.add(cls); return true; }
                if (force === false) { this.remove(cls); return false; }
                if (this.contains(cls)) { this.remove(cls); return false; }
                this.add(cls); return true;
            },
            replace: function(oldCls, newCls) {
                if (!this.contains(oldCls)) return false;
                this.remove(oldCls);
                this.add(newCls);
                return true;
            }
        };
        this.dataset = new Proxy({}, {
            get: function(_t, prop) {
                if (typeof prop === "symbol") return undefined;
                const attr = "data-" + String(prop).replace(/[A-Z]/g, function(m) { return "-" + m.toLowerCase(); });
                const v = __borgor_get_attr(self.__nodeId, attr);
                return v === null ? undefined : v;
            },
            set: function(_t, prop, val) {
                const attr = "data-" + String(prop).replace(/[A-Z]/g, function(m) { return "-" + m.toLowerCase(); });
                __borgor_set_attr(self.__nodeId, attr, String(val));
                return true;
            },
            deleteProperty: function(_t, prop) {
                const attr = "data-" + String(prop).replace(/[A-Z]/g, function(m) { return "-" + m.toLowerCase(); });
                __borgor_remove_attr(self.__nodeId, attr);
                return true;
            }
        });
        function getStyleProp(cssName) {
            var pairs = parseStyleString(__borgor_get_attr(self.__nodeId, "style"));
            var k = String(cssName).toLowerCase();
            for (var i = 0; i < pairs.length; i++) {
                if (pairs[i][0] === k) return pairs[i][1];
            }
            return "";
        }
        function setStyleProp(cssName, val) {
            var pairs = parseStyleString(__borgor_get_attr(self.__nodeId, "style"));
            var k = String(cssName).toLowerCase();
            var vs = val == null ? "" : String(val).trim();
            var out = [];
            var replaced = false;
            for (var i = 0; i < pairs.length; i++) {
                if (pairs[i][0] === k) {
                    if (vs !== "") { out.push([k, vs]); replaced = true; }
                } else {
                    out.push(pairs[i]);
                }
            }
            if (!replaced && vs !== "") out.push([k, vs]);
            var serialized = out.map(function(p) { return p[0] + ": " + p[1]; }).join("; ");
            if (serialized) __borgor_set_attr(self.__nodeId, "style", serialized);
            else __borgor_remove_attr(self.__nodeId, "style");
        }
        this.style = new Proxy({}, {
            get: function(_t, prop) {
                if (typeof prop === "symbol") return undefined;
                if (prop === "setProperty") {
                    return function(p, v) { setStyleProp(p, v); };
                }
                if (prop === "getPropertyValue") {
                    return function(p) { return getStyleProp(p); };
                }
                if (prop === "removeProperty") {
                    return function(p) { var old = getStyleProp(p); setStyleProp(p, ""); return old; };
                }
                if (prop === "cssText") {
                    return __borgor_get_attr(self.__nodeId, "style") || "";
                }
                if (prop === "length") {
                    return parseStyleString(__borgor_get_attr(self.__nodeId, "style")).length;
                }
                if (prop === "item") {
                    return function(i) {
                        var pairs = parseStyleString(__borgor_get_attr(self.__nodeId, "style"));
                        return pairs[i] ? pairs[i][0] : "";
                    };
                }
                return getStyleProp(camelToKebab(prop));
            },
            set: function(_t, prop, val) {
                if (prop === "cssText") {
                    var s = val == null ? "" : String(val);
                    if (s) __borgor_set_attr(self.__nodeId, "style", s);
                    else __borgor_remove_attr(self.__nodeId, "style");
                    return true;
                }
                setStyleProp(camelToKebab(prop), val);
                return true;
            }
        });
    }
    BorgorElement.prototype = HTMLElement.prototype;

    function nodeInfo(id) {
        try { return JSON.parse(__borgor_node_info(id)); } catch (_e) { return { nodeType: 1, nodeName: "", tagName: "" }; }
    }

    // EventTarget methods
    EventTarget.prototype.addEventListener = function(type, fn, opts) {
        if (typeof fn !== "function") return;
        var store = (this === g) ? g.__borgor_listeners : (this.__listeners || (this.__listeners = Object.create(null)));
        if (!store[type]) store[type] = [];
        store[type].push({ fn: fn, capture: normalizeCapture(opts) });
    };
    EventTarget.prototype.removeEventListener = function(type, fn, opts) {
        var store = (this === g) ? g.__borgor_listeners : this.__listeners;
        var list = store && store[type];
        if (!list) return;
        var cap = normalizeCapture(opts);
        store[type] = list.filter(function(x) { return !(x.fn === fn && x.capture === cap); });
    };
    EventTarget.prototype.dispatchEvent = function(ev) {
        if (!ev) return true;
        if (this === g) {
            if (!ev.target) ev.target = g;
            ev.currentTarget = g;
            var wlist = (g.__borgor_listeners[ev.type] || []).slice();
            for (var wi = 0; wi < wlist.length; wi++) {
                wlist[wi].fn.call(g, ev);
                if (ev._stopImmediate) break;
            }
            return !ev.defaultPrevented;
        }
        if (typeof this.__nodeId !== "number") {
            if (!ev.target) ev.target = this;
            ev.currentTarget = this;
            var h = this["on" + ev.type];
            if (typeof h === "function") h.call(this, ev);
            var list = ((this.__listeners && this.__listeners[ev.type]) || []).slice();
            for (var li = 0; li < list.length; li++) {
                list[li].fn.call(this, ev);
                if (ev._stopImmediate) break;
            }
            if (this === g.document && ev.bubbles && !ev.cancelBubble) {
                EventTarget.prototype.dispatchEvent.call(g, ev);
            }
            return !ev.defaultPrevented;
        }
        ev.target = this;
        const chainIds = (__borgor_ancestor_chain(this.__nodeId) || "").split(",").filter(Boolean).map(Number);
        const path = chainIds.map(wrapNode).filter(Boolean);
        if (!path.length) path.push(this);

        ev.eventPhase = 1;
        for (let i = 0; i < path.length - 1 && !ev.cancelBubble; i++) {
            const el = path[i];
            ev.currentTarget = el;
            for (const entry of ((el.__listeners && el.__listeners[ev.type]) || []).slice()) {
                if (entry.capture) {
                    entry.fn.call(el, ev);
                    if (ev._stopImmediate) break;
                }
            }
        }
        if (!ev.cancelBubble) {
            ev.eventPhase = 2;
            ev.currentTarget = this;
            var targetHandler = this["on" + ev.type];
            if (typeof targetHandler === "function") targetHandler.call(this, ev);
            for (const entry of ((this.__listeners && this.__listeners[ev.type]) || []).slice()) {
                entry.fn.call(this, ev);
                if (ev._stopImmediate) break;
            }
        }
        if (ev.bubbles && !ev.cancelBubble) {
            ev.eventPhase = 3;
            for (let i = path.length - 2; i >= 0 && !ev.cancelBubble; i--) {
                const el = path[i];
                ev.currentTarget = el;
                var bubHandler = el["on" + ev.type];
                if (typeof bubHandler === "function") bubHandler.call(el, ev);
                for (const entry of ((el.__listeners && el.__listeners[ev.type]) || []).slice()) {
                    if (!entry.capture) {
                        entry.fn.call(el, ev);
                        if (ev._stopImmediate) break;
                    }
                }
            }
            if (!ev.cancelBubble) EventTarget.prototype.dispatchEvent.call(g.document, ev);
        }
        return !ev.defaultPrevented;
    };

    // Node properties & methods
    Object.defineProperty(Node.prototype, "ownerDocument", { configurable: true, get: function() { return g.document; } });
    Object.defineProperty(Node.prototype, "nodeType", {
        configurable: true,
        get: function() {
            if (this.__isComment) return 8;
            if (this.__isFragment) return 11;
            return typeof this.__nodeId === "number" ? nodeInfo(this.__nodeId).nodeType : 9;
        }
    });
    Object.defineProperty(Node.prototype, "nodeName", {
        configurable: true,
        get: function() {
            if (this.__isComment) return "#comment";
            if (this.__isFragment) return "#document-fragment";
            return typeof this.__nodeId === "number" ? nodeInfo(this.__nodeId).nodeName : "#document";
        }
    });
    Object.defineProperty(Node.prototype, "parentNode", { configurable: true, get: function() { return typeof this.__nodeId === "number" ? wrapNode(__borgor_parent_node(this.__nodeId)) : null; } });
    Object.defineProperty(Node.prototype, "parentElement", {
        configurable: true,
        get: function() {
            const p = this.parentNode;
            return p && p.nodeType === 1 ? p : null;
        }
    });
    Object.defineProperty(Node.prototype, "isConnected", {
        configurable: true,
        get: function() {
            if (typeof this.__nodeId !== "number") return this === g.document;
            const chain = (__borgor_ancestor_chain(this.__nodeId) || "").split(",").filter(Boolean).map(Number);
            return chain.length > 0 && chain[0] === 0;
        }
    });
    Object.defineProperty(Node.prototype, "childNodes", {
        configurable: true,
        get: function() {
            if (typeof this.__nodeId !== "number") return [];
            const raw = __borgor_children(this.__nodeId);
            return raw ? raw.split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); }) : [];
        }
    });
    Object.defineProperty(Node.prototype, "firstChild", { configurable: true, get: function() { const c = this.childNodes; return c.length ? c[0] : null; } });
    Object.defineProperty(Node.prototype, "lastChild", { configurable: true, get: function() { const c = this.childNodes; return c.length ? c[c.length - 1] : null; } });
    Object.defineProperty(Node.prototype, "previousSibling", { configurable: true, get: function() { return typeof this.__nodeId === "number" ? wrapNode(__borgor_sibling(this.__nodeId, -1)) : null; } });
    Object.defineProperty(Node.prototype, "nextSibling", { configurable: true, get: function() { return typeof this.__nodeId === "number" ? wrapNode(__borgor_sibling(this.__nodeId, 1)) : null; } });
    Object.defineProperty(Node.prototype, "textContent", {
        configurable: true,
        get: function() { return typeof this.__nodeId === "number" ? __borgor_get_text(this.__nodeId) : ""; },
        set: function(v) { if (typeof this.__nodeId === "number") __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(Node.prototype, "nodeValue", {
        configurable: true,
        get: function() { return (this.nodeType === 3 || this.nodeType === 8) ? __borgor_get_text(this.__nodeId) : null; },
        set: function(v) { if (this.nodeType === 3 || this.nodeType === 8) __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(CharacterData.prototype, "data", {
        configurable: true,
        get: function() { return __borgor_get_text(this.__nodeId); },
        set: function(v) { __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(CharacterData.prototype, "length", {
        configurable: true,
        get: function() { return __borgor_get_text(this.__nodeId).length; }
    });
    function fireConnected(n) {
        if (n && n.__upgraded && !n.__connectedFired && typeof n.connectedCallback === "function" && n.isConnected) {
            n.__connectedFired = true;
            try { n.connectedCallback(); } catch (e) {
                if (g.console && g.console.error) g.console.error("connectedCallback failed:", e && (e.stack || e.message || e));
            }
        }
    }
    Node.prototype.appendChild = function(child) {
        if (child && typeof child.__nodeId === "number") {
            if (child.__isFragment) {
                for (const c of child.childNodes) { __borgor_append_child(this.__nodeId, c.__nodeId); fireConnected(c); }
            } else {
                __borgor_append_child(this.__nodeId, child.__nodeId);
                fireConnected(child);
            }
        }
        return child;
    };
    Node.prototype.insertBefore = function(newNode, refNode) {
        if (newNode && typeof newNode.__nodeId === "number") {
            const refId = refNode && typeof refNode.__nodeId === "number" ? refNode.__nodeId : -1;
            if (newNode.__isFragment) {
                for (const c of newNode.childNodes) { __borgor_insert_before(this.__nodeId, c.__nodeId, refId); fireConnected(c); }
            } else {
                __borgor_insert_before(this.__nodeId, newNode.__nodeId, refId);
                fireConnected(newNode);
            }
        }
        return newNode;
    };
    Node.prototype.replaceChild = function(newNode, oldNode) {
        this.insertBefore(newNode, oldNode);
        this.removeChild(oldNode);
        return oldNode;
    };
    Node.prototype.cloneNode = function(deep) {
        return typeof this.__nodeId === "number" ? wrapNode(__borgor_clone_node(this.__nodeId, !!deep)) : null;
    };
    Node.prototype.removeChild = function(child) {
        if (child && typeof child.__nodeId === "number") __borgor_remove_child(this.__nodeId, child.__nodeId);
        return child;
    };
    Node.prototype.hasChildNodes = function() { return this.childNodes.length > 0; };
    Node.prototype.contains = function(other) {
        if (!other || typeof other.__nodeId !== "number" || typeof this.__nodeId !== "number") return false;
        const chain = (__borgor_ancestor_chain(other.__nodeId) || "").split(",").filter(Boolean).map(Number);
        return chain.indexOf(this.__nodeId) !== -1;
    };
    Node.prototype.getRootNode = function() {
        return this.shadowRoot || g.document;
    };

    // Element + DocumentFragment shared query/children methods
    function installContainerMethods(proto) {
        Object.defineProperty(proto, "children", {
            get: function() { return this.childNodes.filter(function(n) { return n && n.nodeType === 1; }); }
        });
        Object.defineProperty(proto, "firstElementChild", { get: function() { const c = this.children; return c.length ? c[0] : null; } });
        Object.defineProperty(proto, "lastElementChild", { get: function() { const c = this.children; return c.length ? c[c.length - 1] : null; } });
        Object.defineProperty(proto, "childElementCount", { get: function() { return this.children.length; } });
        proto.querySelector = function(sel) {
            const matches = this.querySelectorAll(sel);
            return matches.length ? matches[0] : null;
        };
        proto.querySelectorAll = function(sel) {
            if (typeof this.__nodeId !== "number") return [];
            return __borgor_query_within(this.__nodeId, String(sel)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); });
        };
        proto.getElementById = function(id) {
            return this.querySelector("#" + String(id));
        };
        proto.append = function() {
            for (var i = 0; i < arguments.length; i++) {
                var arg = arguments[i];
                this.appendChild(typeof arg === "string" ? g.document.createTextNode(arg) : arg);
            }
        };
        proto.prepend = function() {
            var first = this.firstChild;
            for (var i = 0; i < arguments.length; i++) {
                var arg = arguments[i];
                this.insertBefore(typeof arg === "string" ? g.document.createTextNode(arg) : arg, first);
            }
        };
    }
    installContainerMethods(Element.prototype);
    installContainerMethods(DocumentFragment.prototype);
    installContainerMethods(Document.prototype);

    Object.defineProperty(ShadowRoot.prototype, "innerHTML", {
        configurable: true,
        get: function() { return __borgor_get_inner_html(this.__nodeId); },
        set: function(v) { __borgor_set_html(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(ShadowRoot.prototype, "host", {
        configurable: true,
        get: function() { return this.parentNode; }
    });
    ShadowRoot.prototype.mode = "open";
    ShadowRoot.prototype.adoptedStyleSheets = [];

    // Element properties & methods
    Object.defineProperty(Element.prototype, "tagName", { configurable: true, get: function() { return nodeInfo(this.__nodeId).tagName; } });
    Object.defineProperty(Element.prototype, "localName", { configurable: true, get: function() { return nodeInfo(this.__nodeId).tagName.toLowerCase(); } });
    Object.defineProperty(Element.prototype, "nextElementSibling", {
        configurable: true,
        get: function() {
            var cur = this.nextSibling;
            while (cur && cur.nodeType !== 1) cur = cur.nextSibling;
            return cur;
        }
    });
    Object.defineProperty(Element.prototype, "previousElementSibling", {
        configurable: true,
        get: function() {
            var cur = this.previousSibling;
            while (cur && cur.nodeType !== 1) cur = cur.previousSibling;
            return cur;
        }
    });
    Object.defineProperty(Element.prototype, "innerHTML", {
        configurable: true,
        get: function() { return __borgor_get_inner_html(this.__nodeId); },
        set: function(v) { __borgor_set_html(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(Element.prototype, "outerHTML", {
        configurable: true,
        get: function() { return __borgor_get_outer_html(this.__nodeId); }
    });
    Object.defineProperty(Element.prototype, "id", {
        configurable: true,
        get: function() { return __borgor_get_attr(this.__nodeId, "id") || ""; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "id", String(v)); }
    });
    Object.defineProperty(Element.prototype, "className", {
        configurable: true,
        get: function() { return __borgor_get_attr(this.__nodeId, "class") || ""; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "class", String(v)); }
    });
    Object.defineProperty(Element.prototype, "attributes", {
        configurable: true,
        get: function() {
            try {
                var obj = JSON.parse(__borgor_list_attrs(this.__nodeId));
                var arr = [];
                for (var k in obj) {
                    if (Object.prototype.hasOwnProperty.call(obj, k)) {
                        arr.push({ name: k, value: obj[k] });
                    }
                }
                return arr;
            } catch (_e) { return []; }
        }
    });
    Element.prototype.getAttributeNames = function() {
        return this.attributes.map(function(a) { return a.name; });
    };
    Element.prototype.getAttribute = function(k) { return __borgor_get_attr(this.__nodeId, String(k)); };
    Element.prototype.setAttribute = function(k, v) { __borgor_set_attr(this.__nodeId, String(k), String(v)); };
    Element.prototype.removeAttribute = function(k) { __borgor_remove_attr(this.__nodeId, String(k)); };
    Element.prototype.hasAttribute = function(k) { return __borgor_get_attr(this.__nodeId, String(k)) !== null; };
    Element.prototype.toggleAttribute = function(k, force) {
        var has = this.hasAttribute(k);
        if (force === true || (!has && force !== false)) { this.setAttribute(k, ""); return true; }
        this.removeAttribute(k);
        return false;
    };
    Element.prototype.remove = function() { __borgor_remove_self(this.__nodeId); };
    Element.prototype.before = function() {
        var p = this.parentNode;
        if (!p) return;
        for (var i = 0; i < arguments.length; i++) {
            var arg = arguments[i];
            p.insertBefore(typeof arg === "string" ? g.document.createTextNode(arg) : arg, this);
        }
    };
    Element.prototype.after = function() {
        var p = this.parentNode;
        if (!p) return;
        var next = this.nextSibling;
        for (var i = 0; i < arguments.length; i++) {
            var arg = arguments[i];
            p.insertBefore(typeof arg === "string" ? g.document.createTextNode(arg) : arg, next);
        }
    };
    Element.prototype.replaceWith = function() {
        this.before.apply(this, arguments);
        this.remove();
    };
    Element.prototype.insertAdjacentElement = function(position, element) {
        if (!element) return null;
        var pos = String(position || "").toLowerCase();
        if (pos === "beforebegin") {
            if (this.parentNode) this.parentNode.insertBefore(element, this);
        } else if (pos === "afterbegin") {
            this.insertBefore(element, this.firstChild);
        } else if (pos === "beforeend") {
            this.appendChild(element);
        } else if (pos === "afterend") {
            if (this.parentNode) this.parentNode.insertBefore(element, this.nextSibling);
        } else {
            return null;
        }
        return element;
    };
    Element.prototype.insertAdjacentText = function(position, data) {
        var txt = g.document.createTextNode(data == null ? "" : String(data));
        var pos = String(position || "").toLowerCase();
        if (pos === "beforebegin") {
            if (this.parentNode) this.parentNode.insertBefore(txt, this);
        } else if (pos === "afterbegin") {
            this.insertBefore(txt, this.firstChild);
        } else if (pos === "beforeend") {
            this.appendChild(txt);
        } else if (pos === "afterend") {
            if (this.parentNode) this.parentNode.insertBefore(txt, this.nextSibling);
        }
    };
    Element.prototype.insertAdjacentHTML = function(position, html) {
        var tmp = g.document.createElement("div");
        tmp.innerHTML = html == null ? "" : String(html);
        var frag = g.document.createDocumentFragment();
        while (tmp.firstChild) frag.appendChild(tmp.firstChild);
        this.insertAdjacentElement(position, frag);
    };
    Element.prototype.matches = function(sel) {
        return __borgor_matches(this.__nodeId, String(sel));
    };
    Element.prototype.closest = function(sel) {
        let cur = this;
        while (cur && cur.nodeType === 1) {
            if (cur.matches(sel)) return cur;
            cur = cur.parentElement;
        }
        return null;
    };
    Element.prototype.getElementsByTagName = function(tag) {
        return this.querySelectorAll(String(tag));
    };
    Element.prototype.getElementsByClassName = function(cls) {
        return this.querySelectorAll("." + String(cls).trim().replace(/\s+/g, "."));
    };
    Element.prototype.getBoundingClientRect = function() {
        try { return JSON.parse(__borgor_layout_rect(this.__nodeId)); }
        catch (_e) { return { x: 0, y: 0, left: 0, top: 0, right: 0, bottom: 0, width: 0, height: 0 }; }
    };
    Element.prototype.scrollIntoView = function() {
        const r = this.getBoundingClientRect();
        __borgor_scroll_to(0, Math.max(0, r.top));
    };
    Element.prototype.attachShadow = function(opts) {
        if (!this.shadowRoot) {
            const root = wrapNode(__borgor_create_element("shadow-root"));
            Object.setPrototypeOf(root, ShadowRoot.prototype);
            root.mode = (opts && opts.mode) || "open";
            root.adoptedStyleSheets = [];
            this.shadowRoot = root;
            __borgor_append_child(this.__nodeId, root.__nodeId);
        }
        return this.shadowRoot;
    };
    Element.prototype.animate = function(keyframes, options) {
        var dur = typeof options === "number" ? options : (options && typeof options.duration === "number" ? options.duration : 0);
        var delay = (options && typeof options.delay === "number") ? options.delay : 0;
        var waitMs = Math.max(0, Math.min(dur + delay, 250));
        var listeners = Object.create(null);
        var resolveFinished, rejectFinished;
        var finishedPromise = new Promise(function(res, rej) { resolveFinished = res; rejectFinished = rej; });
        finishedPromise.catch(function() {});
        var anim = {
            playState: "running",
            currentTime: 0,
            playbackRate: 1,
            onfinish: null,
            oncancel: null,
            finished: finishedPromise,
            effect: { getTiming: function() { return { duration: dur, delay: delay }; }, updateTiming: function() {} },
            addEventListener: function(t, fn) {
                if (typeof fn !== "function") return;
                if (!listeners[t]) listeners[t] = [];
                listeners[t].push(fn);
            },
            removeEventListener: function(t, fn) {
                if (listeners[t]) listeners[t] = listeners[t].filter(function(f) { return f !== fn; });
            },
            play: function() { anim.playState = "running"; },
            pause: function() { anim.playState = "paused"; },
            reverse: function() {},
            finish: function() {
                if (anim.playState === "finished" || anim.playState === "idle") return;
                anim.playState = "finished";
                anim.currentTime = dur;
                var ev = new g.Event("finish");
                if (typeof anim.onfinish === "function") anim.onfinish(ev);
                (listeners.finish || []).slice().forEach(function(fn) { fn.call(anim, ev); });
                resolveFinished(anim);
            },
            cancel: function() {
                if (anim.playState === "idle") return;
                anim.playState = "idle";
                g.clearTimeout(tid);
                var ev = new g.Event("cancel");
                if (typeof anim.oncancel === "function") anim.oncancel(ev);
                (listeners.cancel || []).slice().forEach(function(fn) { fn.call(anim, ev); });
                rejectFinished(new Error("AbortError"));
            }
        };
        var tid = g.setTimeout(function() { anim.finish(); }, waitMs);
        return anim;
    };
    Element.prototype.getAnimations = function() { return []; };
    Element.prototype.scrollTo = function(xOrOpts, y) {
        var nx = 0, ny = 0;
        if (xOrOpts && typeof xOrOpts === "object") {
            nx = Number(xOrOpts.left) || 0;
            ny = Number(xOrOpts.top) || 0;
        } else {
            nx = Number(xOrOpts) || 0;
            ny = Number(y) || 0;
        }
        this._scrollLeft = nx;
        this._scrollTop = ny;
        var tag = (this.tagName || "").toUpperCase();
        if (tag === "HTML" || tag === "BODY") {
            __borgor_scroll_to(nx, ny);
        }
    };
    Element.prototype.scroll = Element.prototype.scrollTo;
    Element.prototype.scrollBy = function(xOrOpts, y) {
        var dx = 0, dy = 0;
        if (xOrOpts && typeof xOrOpts === "object") {
            dx = Number(xOrOpts.left) || 0;
            dy = Number(xOrOpts.top) || 0;
        } else {
            dx = Number(xOrOpts) || 0;
            dy = Number(y) || 0;
        }
        this.scrollTo((this._scrollLeft || 0) + dx, (this._scrollTop || 0) + dy);
    };
    Object.defineProperty(Element.prototype, "scrollTop", {
        configurable: true,
        get: function() {
            var tag = (this.tagName || "").toUpperCase();
            if (tag === "HTML" || tag === "BODY") return g.scrollY || 0;
            return this._scrollTop || 0;
        },
        set: function(v) { this.scrollTo(this.scrollLeft, Number(v) || 0); }
    });
    Object.defineProperty(Element.prototype, "scrollLeft", {
        configurable: true,
        get: function() {
            var tag = (this.tagName || "").toUpperCase();
            if (tag === "HTML" || tag === "BODY") return g.scrollX || 0;
            return this._scrollLeft || 0;
        },
        set: function(v) { this.scrollTo(Number(v) || 0, this.scrollTop); }
    });
    Object.defineProperty(Element.prototype, "scrollWidth", {
        configurable: true,
        get: function() { return Math.round(this.getBoundingClientRect().width); }
    });
    Object.defineProperty(Element.prototype, "scrollHeight", {
        configurable: true,
        get: function() { return Math.round(this.getBoundingClientRect().height); }
    });
    Object.defineProperty(Element.prototype, "clientLeft", { configurable: true, get: function() { return 0; } });
    Object.defineProperty(Element.prototype, "clientTop", { configurable: true, get: function() { return 0; } });

    // HTMLElement specific properties & methods
    Object.defineProperty(HTMLElement.prototype, "innerText", {
        configurable: true,
        get: function() { return __borgor_get_text(this.__nodeId); },
        set: function(v) { __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }
    });
    Object.defineProperty(HTMLElement.prototype, "value", {
        configurable: true,
        get: function() { return __borgor_get_form_value(this.__nodeId); },
        set: function(v) { __borgor_set_form_value(this.__nodeId, String(v)); }
    });
    Object.defineProperty(HTMLElement.prototype, "width", {
        configurable: true,
        get: function() { const v = __borgor_get_attr(this.__nodeId, "width"); return v ? Number(v) : 300; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "width", String(v)); }
    });
    Object.defineProperty(HTMLElement.prototype, "height", {
        configurable: true,
        get: function() { const v = __borgor_get_attr(this.__nodeId, "height"); return v ? Number(v) : 150; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "height", String(v)); }
    });
    ["src", "href"].forEach(function(attrName) {
        Object.defineProperty(HTMLElement.prototype, attrName, {
            configurable: true,
            get: function() {
                var raw = __borgor_get_attr(this.__nodeId, attrName);
                if (!raw) return "";
                try { return new BorgorURL(raw, __borgor_get_url()).toString(); }
                catch (_e) { return raw; }
            },
            set: function(v) {
                if (v == null) __borgor_remove_attr(this.__nodeId, attrName);
                else __borgor_set_attr(this.__nodeId, attrName, String(v));
            }
        });
    });
    ["type", "rel", "name", "alt", "title", "placeholder", "target", "nonce"].forEach(function(attrName) {
        Object.defineProperty(HTMLElement.prototype, attrName, {
            configurable: true,
            get: function() { return __borgor_get_attr(this.__nodeId, attrName) || ""; },
            set: function(v) {
                if (v == null) __borgor_remove_attr(this.__nodeId, attrName);
                else __borgor_set_attr(this.__nodeId, attrName, String(v));
            }
        });
    });
    Object.defineProperty(HTMLElement.prototype, "crossOrigin", {
        configurable: true,
        get: function() { return __borgor_get_attr(this.__nodeId, "crossorigin"); },
        set: function(v) {
            if (v == null) __borgor_remove_attr(this.__nodeId, "crossorigin");
            else __borgor_set_attr(this.__nodeId, "crossorigin", String(v));
        }
    });
    ["disabled", "checked", "hidden", "async", "defer", "readOnly"].forEach(function(propName) {
        var attrLower = propName.toLowerCase();
        Object.defineProperty(HTMLElement.prototype, propName, {
            configurable: true,
            get: function() { return __borgor_get_attr(this.__nodeId, attrLower) !== null; },
            set: function(v) {
                if (v) __borgor_set_attr(this.__nodeId, attrLower, "");
                else __borgor_remove_attr(this.__nodeId, attrLower);
            }
        });
    });
    Object.defineProperty(HTMLElement.prototype, "tabIndex", {
        configurable: true,
        get: function() { var v = __borgor_get_attr(this.__nodeId, "tabindex"); return v != null ? Number(v) : -1; },
        set: function(v) { __borgor_set_attr(this.__nodeId, "tabindex", String(v)); }
    });
    Object.defineProperty(HTMLElement.prototype, "content", {
        configurable: true,
        get: function() {
            if (this.tagName === "TEMPLATE") {
                var frag = g.document.createDocumentFragment();
                var kids = this.childNodes;
                for (var i = 0; i < kids.length; i++) __borgor_append_child(frag.__nodeId, kids[i].__nodeId);
                return frag;
            }
            return undefined;
        }
    });
    Object.defineProperty(HTMLElement.prototype, "sheet", {
        configurable: true,
        get: function() {
            if (this.tagName === "STYLE" || this.tagName === "LINK") {
                if (!this.__sheet) {
                    var sh = new g.CSSStyleSheet();
                    if (this.tagName === "STYLE") {
                        sh.ownerNode = this;
                        var initialTxt = this.textContent || "";
                        if (initialTxt.trim()) {
                            sh.cssRules = [{ cssText: initialTxt }];
                        }
                    }
                    this.__sheet = sh;
                }
                return this.__sheet;
            }
            return null;
        }
    });
    Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: function() { return Math.round(this.getBoundingClientRect().width); } });
    Object.defineProperty(HTMLElement.prototype, "offsetHeight", { configurable: true, get: function() { return Math.round(this.getBoundingClientRect().height); } });
    Object.defineProperty(HTMLElement.prototype, "offsetLeft", { configurable: true, get: function() { return Math.round(this.getBoundingClientRect().x); } });
    Object.defineProperty(HTMLElement.prototype, "offsetTop", { configurable: true, get: function() { return Math.round(this.getBoundingClientRect().y); } });
    Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: function() { return Math.round(this.getBoundingClientRect().width); } });
    Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: function() { return Math.round(this.getBoundingClientRect().height); } });
    HTMLElement.prototype.focus = function() {};
    HTMLElement.prototype.blur = function() {};
    HTMLElement.prototype.click = function() {
        this.dispatchEvent(new g.MouseEvent("click", { bubbles: true, cancelable: true }));
    };
    HTMLElement.prototype.getContext = function(kind) {
        if (String(kind).toLowerCase() === "2d") {
            const w = this.width || 300;
            const h = this.height || 150;
            __borgor_canvas_op(this.__nodeId, '{"op":"init"}', w, h);
            return makeCanvas2D(this.__nodeId);
        }
        return null;
    };
    HTMLElement.prototype.play = function() { __borgor_media_cmd(this.__nodeId, "play"); return Promise.resolve(); };
    HTMLElement.prototype.pause = function() { __borgor_media_cmd(this.__nodeId, "pause"); };
    HTMLElement.prototype.canPlayType = function(type) {
        var t = String(type || "").toLowerCase();
        if (/^(video\/(mp4|webm|ogg)|audio\/(mpeg|mp3|mp4|ogg|webm|wav|flac|aac))/.test(t)) return "maybe";
        return "";
    };
    HTMLElement.prototype.load = function() {};
    HTMLElement.prototype.requestFullscreen = function() { __borgor_media_cmd(this.__nodeId, "fullscreen"); return Promise.resolve(); };
    HTMLElement.prototype.submit = function() { __borgor_submit_form(this.__nodeId); };

    function CDATASection() {}
    CDATASection.prototype = Object.create(Text.prototype);
    CDATASection.prototype.constructor = CDATASection;
    function ProcessingInstruction() {}
    ProcessingInstruction.prototype = Object.create(CharacterData.prototype);
    ProcessingInstruction.prototype.constructor = ProcessingInstruction;
    function DocumentType() {}
    DocumentType.prototype = Object.create(Node.prototype);
    DocumentType.prototype.constructor = DocumentType;
    function Attr() {}
    Attr.prototype = Object.create(Node.prototype);
    Attr.prototype.constructor = Attr;
    g.EventTarget = EventTarget;
    g.Node = Node;
    g.CharacterData = CharacterData;
    g.Text = Text;
    g.Comment = Comment;
    g.CDATASection = CDATASection;
    g.ProcessingInstruction = ProcessingInstruction;
    g.DocumentType = DocumentType;
    g.Attr = Attr;
    g.DocumentFragment = DocumentFragment;
    g.ShadowRoot = ShadowRoot;
    g.Element = Element;
    g.HTMLElement = HTMLElement;
    g.SVGElement = SVGElement;
    g.Document = Document;
    g.HTMLDocument = HTMLDocument;
    ["HTMLTemplateElement", "HTMLImageElement", "HTMLScriptElement", "HTMLLinkElement", "HTMLStyleElement",
     "HTMLCanvasElement", "HTMLMediaElement", "HTMLVideoElement", "HTMLAudioElement", "HTMLInputElement",
     "HTMLFormElement", "HTMLAnchorElement", "HTMLButtonElement", "HTMLDivElement", "HTMLSpanElement",
     "HTMLIFrameElement", "HTMLUnknownElement", "HTMLSlotElement", "HTMLMetaElement", "HTMLBodyElement",
     "HTMLHtmlElement", "HTMLHeadElement", "HTMLTitleElement", "HTMLHeadingElement", "HTMLParagraphElement",
     "HTMLPreElement", "HTMLUListElement", "HTMLOListElement", "HTMLLIElement", "HTMLDListElement",
     "HTMLTableElement", "HTMLTableRowElement", "HTMLTableCellElement", "HTMLTableSectionElement",
     "HTMLSelectElement", "HTMLOptionElement", "HTMLTextAreaElement", "HTMLLabelElement",
     "HTMLFieldSetElement", "HTMLLegendElement", "HTMLSourceElement", "HTMLTrackElement",
     "HTMLPictureElement", "HTMLObjectElement", "HTMLEmbedElement", "HTMLDetailsElement",
     "HTMLDialogElement", "HTMLTimeElement", "HTMLDataElement", "HTMLQuoteElement", "HTMLModElement",
     "HTMLBRElement", "HTMLHRElement"].forEach(function(name) {
        function SubEl() {}
        SubEl.prototype = Object.create(HTMLElement.prototype);
        SubEl.prototype.constructor = SubEl;
        g[name] = SubEl;
    });
    ["SVGSVGElement", "SVGPathElement", "SVGGElement", "SVGTextElement", "SVGCircleElement",
     "SVGRectElement", "SVGLineElement", "SVGPolygonElement", "SVGPolylineElement", "SVGUseElement",
     "SVGDefsElement"].forEach(function(name) {
        function SubSvg() {}
        SubSvg.prototype = Object.create(SVGElement.prototype);
        SubSvg.prototype.constructor = SubSvg;
        g[name] = SubSvg;
    });
    g.Image = function(w, h) {
        const img = g.document.createElement("img");
        if (w != null) img.width = w;
        if (h != null) img.height = h;
        return img;
    };
    g.Audio = function(src) {
        const a = g.document.createElement("audio");
        if (src != null) a.src = src;
        return a;
    };

    g.CSSStyleSheet = g.CSSStyleSheet || function() {
        this.cssRules = [];
        this.ownerNode = null;
        var self = this;
        function syncOwner() {
            if (self.ownerNode && self.ownerNode.tagName === "STYLE") {
                self.ownerNode.textContent = self.cssRules.map(function(r) { return r.cssText || ""; }).join("\n");
            }
        }
        this.insertRule = function(rule, idx) {
            var i = typeof idx === "number" ? idx : this.cssRules.length;
            this.cssRules.splice(i, 0, { cssText: String(rule) });
            syncOwner();
            return i;
        };
        this.deleteRule = function(idx) {
            this.cssRules.splice(idx, 1);
            syncOwner();
        };
        this.replaceSync = function(txt) {
            this.cssRules = [{ cssText: String(txt || "") }];
            syncOwner();
        };
        this.replace = function(txt) { this.replaceSync(txt); return Promise.resolve(this); };
    };
    g.Blob = g.Blob || function(parts, opts) {
        this._parts = Array.isArray(parts) ? parts : [];
        this.type = (opts && opts.type) || "";
        this._text = this._parts.map(function(p) { return typeof p === "string" ? p : ""; }).join("");
        this.size = this._text.length;
        this.text = function() { return Promise.resolve(this._text); };
        this.arrayBuffer = function() {
            var buf = new ArrayBuffer(this._text.length);
            var view = new Uint8Array(buf);
            for (var i = 0; i < this._text.length; i++) view[i] = this._text.charCodeAt(i) & 0xff;
            return Promise.resolve(buf);
        };
        this.slice = function(start, end, type) {
            return new g.Blob([this._text.slice(start, end)], { type: type || this.type });
        };
    };
    g.File = g.File || function(parts, name, opts) {
        g.Blob.call(this, parts, opts);
        this.name = String(name || "");
        this.lastModified = (opts && opts.lastModified) || Date.now();
    };
    g.File.prototype = Object.create(g.Blob.prototype);
    g.FormData = g.FormData || function() {
        this._entries = [];
        this.append = function(k, v) { this._entries.push([String(k), v]); };
        this.set = function(k, v) { this.delete(k); this.append(k, v); };
        this.delete = function(k) { this._entries = this._entries.filter(function(e) { return e[0] !== String(k); }); };
        this.get = function(k) { var f = this._entries.find(function(e) { return e[0] === String(k); }); return f ? f[1] : null; };
        this.getAll = function(k) { return this._entries.filter(function(e) { return e[0] === String(k); }).map(function(e) { return e[1]; }); };
        this.has = function(k) { return this._entries.some(function(e) { return e[0] === String(k); }); };
        this.forEach = function(cb, ctx) { for (var i = 0; i < this._entries.length; i++) cb.call(ctx, this._entries[i][1], this._entries[i][0], this); };
        this.entries = function() { return this._entries[Symbol.iterator](); };
    };
    if (!g.URL.createObjectURL) {
        var _blobMap = Object.create(null);
        g.URL.createObjectURL = function(blob) {
            var id = "blob:" + (g.location.origin || "null") + "/" + Math.random().toString(36).slice(2);
            _blobMap[id] = blob;
            return id;
        };
        g.URL.revokeObjectURL = function(url) { delete _blobMap[url]; };
    }
    g.Range = g.Range || function() {
        this.setStart = function() {};
        this.setEnd = function() {};
        this.selectNode = function() {};
        this.selectNodeContents = function() {};
        this.collapse = function() {};
        this.getBoundingClientRect = function() { return { x: 0, y: 0, left: 0, top: 0, right: 0, bottom: 0, width: 0, height: 0 }; };
        this.createContextualFragment = function(html) {
            var div = g.document.createElement("div");
            div.innerHTML = String(html || "");
            var frag = g.document.createDocumentFragment();
            while (div.firstChild) frag.appendChild(div.firstChild);
            return frag;
        };
    };
    g.getSelection = g.getSelection || function() {
        return { rangeCount: 0, removeAllRanges: function() {}, addRange: function() {}, toString: function() { return ""; } };
    };
    g.DOMParser = g.DOMParser || function() {
        this.parseFromString = function(str) {
            var container = g.document.createElement("html");
            container.innerHTML = String(str || "");
            return {
                documentElement: container,
                body: container.querySelector("body") || container,
                head: container.querySelector("head") || container,
                querySelector: function(s) { return container.querySelector(s); },
                querySelectorAll: function(s) { return container.querySelectorAll(s); },
                getElementById: function(id) { return container.getElementById(id); }
            };
        };
    };
    g.XMLSerializer = g.XMLSerializer || function() {
        this.serializeToString = function(node) { return (node && (node.outerHTML || node.textContent)) || ""; };
    };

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
    g.CSS = g.CSS || { supports: function() { return false; }, escape: function(s) { return String(s).replace(/([^\w-])/g, "\\$1"); } };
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

    const _svgTags = { svg: 1, path: 1, circle: 1, rect: 1, g: 1, polygon: 1, polyline: 1, line: 1, defs: 1, use: 1 };
    g.__borgor_elements = Object.create(null);
    function wrapNode(id) {
        if (id < 0) return null;
        if (!g.__borgor_elements[id]) {
            var el = new BorgorElement(id);
            var info = nodeInfo(id);
            if (info.nodeType === 3) Object.setPrototypeOf(el, Text.prototype);
            else if (info.nodeType === 8) Object.setPrototypeOf(el, Comment.prototype);
            else if (info.tagName === "SHADOW-ROOT") Object.setPrototypeOf(el, ShadowRoot.prototype);
            else if (info.tagName === "BORGOR-FRAGMENT") {
                el.__isFragment = true;
                Object.setPrototypeOf(el, DocumentFragment.prototype);
            } else if (_svgTags[info.tagName.toLowerCase()]) {
                Object.setPrototypeOf(el, SVGElement.prototype);
            }
            g.__borgor_elements[id] = el;
        }
        return g.__borgor_elements[id];
    }
    g.__borgor_wrap = wrapNode;
    g.__borgor_dispatch_node_event = function(nodeId, evType) {
        var el = wrapNode(nodeId);
        var shouldBubble = evType !== "load" && evType !== "error";
        if (el) el.dispatchEvent(new g.Event(evType, { bubbles: shouldBubble, cancelable: true }));
    };

    g.NodeFilter = {
        SHOW_ALL: -1,
        SHOW_ELEMENT: 1,
        SHOW_ATTRIBUTE: 2,
        SHOW_TEXT: 4,
        SHOW_CDATA_SECTION: 8,
        SHOW_ENTITY_REFERENCE: 16,
        SHOW_ENTITY: 32,
        SHOW_PROCESSING_INSTRUCTION: 64,
        SHOW_COMMENT: 128,
        SHOW_DOCUMENT: 256,
        SHOW_DOCUMENT_TYPE: 512,
        SHOW_DOCUMENT_FRAGMENT: 1024,
        FILTER_ACCEPT: 1,
        FILTER_REJECT: 2,
        FILTER_SKIP: 3
    };

    function makeTreeWalker(root, whatToShow, filter) {
        var nodes = [];
        var showMask = whatToShow === undefined ? -1 : Number(whatToShow);
        function visit(n) {
            if (!n) return;
            var nt = n.nodeType;
            var bit = nt === 1 ? 1 : (nt === 3 ? 4 : (nt === 8 ? 128 : (nt === 9 ? 256 : (nt === 11 ? 1024 : 0))));
            var accepted = (showMask === -1 || (showMask & bit) !== 0);
            if (accepted && filter) {
                var res = typeof filter === "function" ? filter(n) : (typeof filter.acceptNode === "function" ? filter.acceptNode(n) : 1);
                if (res === 2) return;
                accepted = (res === 1);
            }
            if (accepted && n !== root) nodes.push(n);
            var kids = n.childNodes || [];
            for (var i = 0; i < kids.length; i++) visit(kids[i]);
        }
        visit(root);
        var idx = -1;
        return {
            root: root,
            currentNode: root,
            whatToShow: showMask,
            filter: filter || null,
            nextNode: function() {
                if (idx + 1 < nodes.length) {
                    idx++;
                    this.currentNode = nodes[idx];
                    return this.currentNode;
                }
                return null;
            },
            previousNode: function() {
                if (idx - 1 >= 0) {
                    idx--;
                    this.currentNode = nodes[idx];
                    return this.currentNode;
                }
                return null;
            }
        };
    }

    g.document = Object.create(HTMLDocument.prototype);
    Object.assign(g.document, {
        readyState: "interactive",
        compatMode: "CSS1Compat",
        visibilityState: "visible",
        hidden: false,
        cookie: "",
        currentScript: null,
        styleSheets: [],
        adoptedStyleSheets: [],
        implementation: {
            createHTMLDocument: function(title) {
                var parser = new g.DOMParser();
                return parser.parseFromString("<html><head><title>" + String(title || "") + "</title></head><body></body></html>", "text/html");
            }
        },
        hasFocus: function() { return true; },
        execCommand: function() { return false; },
        getElementById: function(id) { return wrapNode(__borgor_query("#" + id)); },
        querySelector: function(sel) { return wrapNode(__borgor_query(String(sel))); },
        querySelectorAll: function(sel) {
            return __borgor_query_all(String(sel)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); });
        },
        getElementsByTagName: function(tag) {
            return __borgor_query_all(String(tag)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); });
        },
        getElementsByClassName: function(cls) {
            return __borgor_query_all("." + String(cls).trim().replace(/\s+/g, ".")).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); });
        },
        createElement: function(tag) {
            var created = wrapNode(__borgor_create_element(String(tag)));
            var lt = String(tag).toLowerCase();
            if (lt.indexOf("-") > 0 && g.__borgor_upgrade_element) g.__borgor_upgrade_element(created, lt);
            return created;
        },
        createElementNS: function(_ns, tag) { return wrapNode(__borgor_create_element(String(tag))); },
        createTextNode: function(txt) { return wrapNode(__borgor_create_text(String(txt))); },
        createComment: function(_txt) {
            const c = wrapNode(__borgor_create_text(""));
            c.__isComment = true;
            Object.setPrototypeOf(c, Comment.prototype);
            return c;
        },
        createDocumentFragment: function() {
            const f = wrapNode(__borgor_create_element("borgor-fragment"));
            f.__isFragment = true;
            Object.setPrototypeOf(f, DocumentFragment.prototype);
            return f;
        },
        createRange: function() { return new g.Range(); },
        createTreeWalker: function(root, whatToShow, filter) {
            return makeTreeWalker(root, whatToShow, filter);
        },
        createNodeIterator: function(root, whatToShow, filter) {
            return makeTreeWalker(root, whatToShow, filter);
        },
        createEvent: function(kind) {
            var k = String(kind || "Event").toLowerCase();
            if (k === "customevent") return new g.CustomEvent("", { bubbles: false, cancelable: false });
            if (k === "mouseevent" || k === "mouseevents") return new g.MouseEvent("", { bubbles: false, cancelable: false });
            if (k === "keyboardevent" || k === "keyboardevents") return new g.KeyboardEvent("", { bubbles: false, cancelable: false });
            if (k === "uievent" || k === "uievents") return new g.UIEvent("", { bubbles: false, cancelable: false });
            return new g.Event("", { bubbles: false, cancelable: false });
        },
        adoptNode: function(n) { return n; },
        importNode: function(n, deep) { return n && n.cloneNode ? n.cloneNode(deep) : n; }
    });
    Object.defineProperty(Node.prototype, "baseURI", {
        configurable: true,
        get: function() { return __borgor_get_url(); }
    });
    g.Window = g.Window || function() {};
    g.Window.prototype = Object.create(EventTarget.prototype);
    g.Window.prototype.constructor = g.Window;
    g.Window.prototype.addEventListener = EventTarget.prototype.addEventListener;
    g.Window.prototype.removeEventListener = EventTarget.prototype.removeEventListener;
    g.Window.prototype.dispatchEvent = EventTarget.prototype.dispatchEvent;
    try {
        Object.setPrototypeOf(g, g.Window.prototype);
    } catch (_e) {
        g.addEventListener = EventTarget.prototype.addEventListener;
        g.removeEventListener = EventTarget.prototype.removeEventListener;
        g.dispatchEvent = EventTarget.prototype.dispatchEvent;
    }
    g.Navigator = g.Navigator || function() {};
    g.Location = g.Location || function() {};
    g.History = g.History || function() {};
    g.NodeList = g.NodeList || Array;
    g.HTMLCollection = g.HTMLCollection || Array;

    Object.defineProperties(g.document, {
        ownerDocument: { configurable: true, get: function() { return g.document; } },
        title: { configurable: true, get: function() { return __borgor_get_title(); }, set: function(v) { __borgor_set_title(String(v)); } },
        URL: { configurable: true, get: function() { return __borgor_get_url(); } },
        documentURI: { configurable: true, get: function() { return __borgor_get_url(); } },
        baseURI: { configurable: true, get: function() { return __borgor_get_url(); } },
        domain: { configurable: true, get: function() { return g.location.hostname; } },
        referrer: { configurable: true, get: function() { return ""; } },
        body: { configurable: true, get: function() { return wrapNode(__borgor_query("body")); } },
        head: { configurable: true, get: function() { return wrapNode(__borgor_query("head")); } },
        documentElement: { configurable: true, get: function() { return wrapNode(__borgor_query("html")); } },
        scrollingElement: { configurable: true, get: function() { return wrapNode(__borgor_query("html")); } },
        activeElement: { configurable: true, get: function() { return wrapNode(__borgor_query("body")); } },
        scripts: { configurable: true, get: function() { return g.document.querySelectorAll("script"); } },
        children: { configurable: true, get: function() { var h = wrapNode(__borgor_query("html")); return h ? [h] : []; } },
        firstElementChild: { configurable: true, get: function() { return wrapNode(__borgor_query("html")); } },
        lastElementChild: { configurable: true, get: function() { return wrapNode(__borgor_query("html")); } },
        childElementCount: { configurable: true, get: function() { return __borgor_query("html") >= 0 ? 1 : 0; } },
        location: { configurable: true, get: function() { return g.location; } },
        defaultView: { configurable: true, get: function() { return g; } }
    });
    g.document.getElementsByName = function(name) {
        return g.document.querySelectorAll("[name=\"" + String(name).replace(/"/g, "\\\"") + "\"]");
    };
    g.document.getElementsByTagNameNS = function(_ns, tag) { return g.document.getElementsByTagName(tag); };

    g.__borgor_modules = Object.create(null);
})(globalThis);
