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
                if (g.console) g.console.error("Microtask error:", e && e.stack ? String(e) + "\n" + e.stack : e);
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
        var raw = String(query || "").trim();
        var q = raw.toLowerCase();
        function evalPart(part) {
            part = part.trim();
            if (!part || part === "all" || part === "screen") return true;
            if (part === "print") return false;
            var neg = false;
            if (part.indexOf("not ") === 0) { neg = true; part = part.slice(4).trim(); }
            if (part.indexOf("only ") === 0) { part = part.slice(5).trim(); }
            var clauses = part.split(/\s+and\s+/);
            var ok = true;
            for (var i = 0; i < clauses.length; i++) {
                var c = clauses[i].trim();
                if (!c || c === "all" || c === "screen") continue;
                if (c === "print") { ok = false; break; }
                var m = c.match(/^\(\s*([a-z-]+)\s*(?::\s*([^)]+))?\s*\)$/);
                if (!m) continue;
                var feat = m[1];
                var val = (m[2] || "").trim();
                if (feat === "prefers-color-scheme") {
                    if (val === "dark" && !dark) ok = false;
                    else if (val === "light" && dark) ok = false;
                } else if (feat === "prefers-reduced-motion") {
                    if (val === "reduce") ok = false;
                } else if (feat === "pointer" || feat === "any-pointer") {
                    if (val !== "fine") ok = false;
                } else if (feat === "hover" || feat === "any-hover") {
                    if (val !== "hover") ok = false;
                } else if (feat === "orientation") {
                    var isLand = g.innerWidth >= g.innerHeight;
                    if (val === "landscape" && !isLand) ok = false;
                    if (val === "portrait" && isLand) ok = false;
                } else if (feat === "min-width" || feat === "max-width" || feat === "min-height" || feat === "max-height") {
                    var num = parseFloat(val);
                    if (!isNaN(num)) {
                        var px = val.indexOf("em") >= 0 ? num * 16 : num;
                        var cur = (feat.indexOf("width") >= 0) ? g.innerWidth : g.innerHeight;
                        if (feat.indexOf("min-") === 0 && !(cur >= px)) ok = false;
                        if (feat.indexOf("max-") === 0 && !(cur <= px)) ok = false;
                    }
                }
                if (!ok) break;
            }
            return neg ? !ok : ok;
        }
        var groups = q.split(",");
        var matches = false;
        for (var gi = 0; gi < groups.length; gi++) {
            if (evalPart(groups[gi])) { matches = true; break; }
        }
        return {
            media: raw,
            matches: matches,
            onchange: null,
            addListener: function() {},
            removeListener: function() {},
            addEventListener: function() {},
            removeEventListener: function() {},
            dispatchEvent: function() { return true; }
        };
    };

    // Events with capture/bubble support
    function BorgorEvent(type, opts) {
        this.type = type !== undefined ? String(type) : "";
        this.bubbles = !!(opts && opts.bubbles);
        this.cancelable = !!(opts && opts.cancelable);
        this.composed = !!(opts && opts.composed);
        this.defaultPrevented = false;
        this.cancelBubble = false;
        this._stopImmediate = false;
        this._composedPath = null;
        this.target = null;
        this.currentTarget = null;
        this.eventPhase = 0;
        this.timeStamp = g.performance ? g.performance.now() : 0;
    }
    g.Event = BorgorEvent;
    g.Event.CAPTURING_PHASE = 1;
    g.Event.AT_TARGET = 2;
    g.Event.BUBBLING_PHASE = 3;
    Object.defineProperty(g.Event.prototype, "srcElement", {
        configurable: true,
        get: function() { return this.target; }
    });
    g.Event.prototype.composedPath = function() {
        if (this._composedPath) return this._composedPath.slice();
        return this.target ? [this.target] : [];
    };
    g.Event.prototype.preventDefault = function() { if (this.cancelable) this.defaultPrevented = true; };
    g.Event.prototype.stopPropagation = function() { this.cancelBubble = true; };
    g.Event.prototype.stopImmediatePropagation = function() { this.cancelBubble = true; this._stopImmediate = true; };
    g.Event.prototype.initEvent = function(type, bubbles, cancelable) {
        this.type = String(type);
        this.bubbles = !!bubbles;
        this.cancelable = !!cancelable;
    };
    function BorgorCustomEvent(type, opts) {
        BorgorEvent.call(this, type, opts);
        this.detail = opts ? opts.detail : null;
    }
    BorgorCustomEvent.prototype = Object.create(BorgorEvent.prototype);
    BorgorCustomEvent.prototype.constructor = BorgorCustomEvent;
    BorgorCustomEvent.prototype.initCustomEvent = function(type, bubbles, cancelable, detail) {
        this.initEvent(type, bubbles, cancelable);
        this.detail = detail === undefined ? null : detail;
    };
    g.CustomEvent = BorgorCustomEvent;
    function BorgorUIEvent(type, opts) {
        BorgorEvent.call(this, type, opts);
        this.detail = (opts && opts.detail) || 0;
        this.view = (opts && opts.view) || g;
    }
    BorgorUIEvent.prototype = Object.create(BorgorEvent.prototype);
    BorgorUIEvent.prototype.constructor = BorgorUIEvent;
    g.UIEvent = BorgorUIEvent;
    function BorgorMouseEvent(type, opts) {
        BorgorUIEvent.call(this, type, opts);
        this.clientX = (opts && opts.clientX) || 0;
        this.clientY = (opts && opts.clientY) || 0;
        this.button = (opts && opts.button) || 0;
    }
    BorgorMouseEvent.prototype = Object.create(BorgorUIEvent.prototype);
    BorgorMouseEvent.prototype.constructor = BorgorMouseEvent;
    g.MouseEvent = BorgorMouseEvent;
    function BorgorKeyboardEvent(type, opts) {
        BorgorUIEvent.call(this, type, opts);
        this.key = (opts && opts.key) || "";
        this.code = (opts && opts.code) || "";
    }
    BorgorKeyboardEvent.prototype = Object.create(BorgorUIEvent.prototype);
    BorgorKeyboardEvent.prototype.constructor = BorgorKeyboardEvent;
    g.KeyboardEvent = BorgorKeyboardEvent;
    ["FocusEvent", "InputEvent", "MessageEvent", "ErrorEvent", "PromiseRejectionEvent", "HashChangeEvent", "PopStateEvent", "PageTransitionEvent", "AnimationEvent", "TransitionEvent", "WheelEvent", "PointerEvent", "TouchEvent", "DragEvent", "ClipboardEvent", "ProgressEvent", "StorageEvent", "CloseEvent", "SubmitEvent", "ToggleEvent", "CompositionEvent", "SecurityPolicyViolationEvent", "BeforeUnloadEvent", "MediaQueryListEvent"].forEach(function(name) {
        g[name] = function(type, opts) {
            BorgorEvent.call(this, type, opts);
            if (opts && typeof opts === "object") Object.assign(this, opts);
        };
        g[name].prototype = Object.create(BorgorEvent.prototype);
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

    function bytesToBase64(bytes) {
        var bin = "";
        for (var i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
        return g.btoa(bin);
    }
    function base64ToBytes(b64) {
        var bin = g.atob(b64 || "");
        var out = new Uint8Array(bin.length);
        for (var i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i) & 0xff;
        return out;
    }
    function serializeHttpBody(body, headers) {
        if (body == null) return null;
        if (typeof body === "string") return body;
        if (body instanceof ArrayBuffer) {
            return "__BORGOR_B64__:" + bytesToBase64(new Uint8Array(body));
        }
        if (typeof ArrayBuffer !== "undefined" && ArrayBuffer.isView(body)) {
            return "__BORGOR_B64__:" + bytesToBase64(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
        }
        if (g.URLSearchParams && body instanceof g.URLSearchParams) {
            if (headers && !headers.has("content-type")) {
                headers.set("content-type", "application/x-www-form-urlencoded;charset=UTF-8");
            }
            return body.toString();
        }
        if (g.Blob && body instanceof g.Blob) {
            if (headers && body.type && !headers.has("content-type")) {
                headers.set("content-type", body.type);
            }
            return body._text !== undefined ? String(body._text) : String(body);
        }
        if (g.FormData && body instanceof g.FormData) {
            var pairs = [];
            if (body._entries) {
                for (var i = 0; i < body._entries.length; i++) {
                    pairs.push(encodeURIComponent(body._entries[i][0]) + "=" + encodeURIComponent(String(body._entries[i][1])));
                }
            }
            if (headers && !headers.has("content-type")) {
                headers.set("content-type", "application/x-www-form-urlencoded;charset=UTF-8");
            }
            return pairs.join("&");
        }
        return String(body);
    }

    g.fetch = function(input, init) {
        const req = input instanceof Request ? input : new Request(input, init);
        if (req.signal && req.signal.aborted) {
            return Promise.reject(req.signal.reason || new Error("Aborted"));
        }
        return new Promise(function(resolve, reject) {
            try {
                const bodyPayload = serializeHttpBody(req.body, req.headers);
                const raw = __borgor_http_request(
                    req.method,
                    req.url,
                    JSON.stringify(req.headers._toPairs()),
                    bodyPayload
                );
                const res = JSON.parse(raw);
                if (!res.ok_net) {
                    reject(new Error(res.error || "NetworkError"));
                    return;
                }
                const respBody = res.body_b64 !== undefined ? base64ToBytes(res.body_b64) : (res.body || "");
                resolve(new Response(respBody, {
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
        this.responseType = "";
        this.responseURL = "";
        this.withCredentials = false;
        this.timeout = 0;
        this._method = "GET";
        this._url = "";
        this._async = true;
        this._aborted = false;
        this._headers = new Headers();
        this._respHeaders = [];
        this._listeners = Object.create(null);
        this.onreadystatechange = null;
        this.onload = null;
        this.onloadend = null;
        this.onloadstart = null;
        this.onprogress = null;
        this.onerror = null;
        this.onabort = null;
        this.ontimeout = null;
        this.upload = {
            addEventListener: function() {},
            removeEventListener: function() {},
            dispatchEvent: function() { return true; }
        };
    }
    XMLHttpRequest.UNSENT = 0;
    XMLHttpRequest.OPENED = 1;
    XMLHttpRequest.HEADERS_RECEIVED = 2;
    XMLHttpRequest.LOADING = 3;
    XMLHttpRequest.DONE = 4;
    XMLHttpRequest.prototype.UNSENT = 0;
    XMLHttpRequest.prototype.OPENED = 1;
    XMLHttpRequest.prototype.HEADERS_RECEIVED = 2;
    XMLHttpRequest.prototype.LOADING = 3;
    XMLHttpRequest.prototype.DONE = 4;
    XMLHttpRequest.prototype._emit = function(type) {
        var ev = new g.Event(type);
        ev.target = this;
        ev.currentTarget = this;
        var prop = this["on" + type];
        if (typeof prop === "function") {
            try { prop.call(this, ev); } catch (e) { if (g.console && g.console.error) g.console.error(e); }
        }
        var list = (this._listeners[type] || []).slice();
        for (var i = 0; i < list.length; i++) {
            try { list[i].call(this, ev); } catch (e) { if (g.console && g.console.error) g.console.error(e); }
        }
    };
    XMLHttpRequest.prototype.open = function(method, url, asyncFlag) {
        this._method = String(method || "GET").toUpperCase();
        this._url = String(url);
        this._async = asyncFlag !== false;
        this._aborted = false;
        this._headers = new Headers();
        this.readyState = 1;
        this._emit("readystatechange");
    };
    XMLHttpRequest.prototype.setRequestHeader = function(k, v) { this._headers.set(k, v); };
    XMLHttpRequest.prototype.overrideMimeType = function() {};
    XMLHttpRequest.prototype.addEventListener = function(type, fn) {
        if (typeof fn !== "function") return;
        if (!this._listeners[type]) this._listeners[type] = [];
        this._listeners[type].push(fn);
    };
    XMLHttpRequest.prototype.removeEventListener = function(type, fn) {
        if (!this._listeners[type]) return;
        this._listeners[type] = this._listeners[type].filter(function(f) { return f !== fn; });
    };
    XMLHttpRequest.prototype.dispatchEvent = function(ev) {
        if (ev && ev.type) this._emit(ev.type);
        return true;
    };
    XMLHttpRequest.prototype.getAllResponseHeaders = function() {
        return this._respHeaders ? this._respHeaders.map(function(p) { return p[0] + ": " + p[1]; }).join("\r\n") : "";
    };
    XMLHttpRequest.prototype.getResponseHeader = function(name) {
        var target = String(name || "").toLowerCase();
        var vals = [];
        for (var i = 0; i < (this._respHeaders || []).length; i++) {
            if (String(this._respHeaders[i][0]).toLowerCase() === target) {
                vals.push(this._respHeaders[i][1]);
            }
        }
        return vals.length ? vals.join(", ") : null;
    };
    XMLHttpRequest.prototype.abort = function() {
        this._aborted = true;
        this.readyState = 0;
        this._emit("abort");
        this._emit("loadend");
    };
    XMLHttpRequest.prototype.send = function(body) {
        const self = this;
        const bodyPayload = serializeHttpBody(body, this._headers);
        function finish() {
            if (self._aborted) return;
            const raw = __borgor_http_request(
                self._method,
                self._url,
                JSON.stringify(self._headers._toPairs()),
                bodyPayload
            );
            const res = JSON.parse(raw);
            if (!res.ok_net) {
                self.readyState = 4;
                self.status = 0;
                self._emit("readystatechange");
                self._emit("error");
                self._emit("loadend");
                return;
            }
            self.status = res.status || 200;
            self.statusText = res.statusText || "OK";
            self.responseURL = res.url || self._url;
            self._respHeaders = res.headers || [];
            var rawBytes = res.body_b64 !== undefined ? base64ToBytes(res.body_b64) : null;
            var textBody = rawBytes
                ? (g.TextDecoder ? new g.TextDecoder().decode(rawBytes) : "")
                : (res.body || "");
            self.responseText = textBody;
            if (self.responseType === "json") {
                try { self.response = JSON.parse(textBody); } catch (_e) { self.response = null; }
            } else if (self.responseType === "arraybuffer") {
                var u8 = rawBytes || (g.TextEncoder ? new g.TextEncoder().encode(textBody) : new Uint8Array(0));
                self.response = u8.buffer;
            } else if (self.responseType === "blob") {
                self.response = new g.Blob([rawBytes || textBody], { type: self.getResponseHeader("content-type") || "" });
            } else {
                self.response = textBody;
            }
            self.readyState = 2;
            self._emit("readystatechange");
            self.readyState = 3;
            self._emit("readystatechange");
            self.readyState = 4;
            self._emit("readystatechange");
            self._emit("load");
            self._emit("loadend");
        }
        if (this._async) {
            g.queueMicrotask(finish);
        } else {
            finish();
        }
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
            if (!ev) return true;
            if (!ev.target) ev.target = obj;
            ev.currentTarget = obj;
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

    // Path2D & CanvasRenderingContext2D
    g.Path2D = function(pathOrD) {
        if (pathOrD && typeof pathOrD === "object" && typeof pathOrD._d === "string") {
            this._d = pathOrD._d;
        } else if (typeof pathOrD === "string") {
            this._d = pathOrD;
        } else {
            this._d = "";
        }
    };
    g.Path2D.prototype.addPath = function(p) {
        if (p && typeof p._d === "string") this._d += " " + p._d;
    };
    g.Path2D.prototype.moveTo = function(x, y) { this._d += " M " + (Number(x)||0) + " " + (Number(y)||0); };
    g.Path2D.prototype.lineTo = function(x, y) { this._d += " L " + (Number(x)||0) + " " + (Number(y)||0); };
    g.Path2D.prototype.closePath = function() { this._d += " Z"; };
    g.Path2D.prototype.rect = function(x, y, w, h) {
        var rx = Number(x)||0, ry = Number(y)||0, rw = Number(w)||0, rh = Number(h)||0;
        this._d += " M " + rx + " " + ry + " H " + (rx + rw) + " V " + (ry + rh) + " H " + rx + " Z";
    };
    function CanvasGradient(x0, y0, x1, y1) {
        this._x0 = Number(x0) || 0;
        this._y0 = Number(y0) || 0;
        this._x1 = Number(x1) || 0;
        this._y1 = Number(y1) || 0;
        this._stops = [];
    }
    CanvasGradient.prototype.addColorStop = function(offset, color) {
        this._stops.push({ o: Number(offset) || 0, c: String(color || "#000") });
    };
    g.CanvasGradient = CanvasGradient;
    function makeCanvas2D(nodeId) {
        var _fillStyle = "#000000";
        var _strokeStyle = "#000000";
        var _lineWidth = 1;
        var _font = "10px sans-serif";
        var _gco = "source-over";
        var _textAlign = "start";
        var _textBaseline = "alphabetic";
        return {
            canvas: wrapNode(nodeId),
            get fillStyle() { return _fillStyle; },
            set fillStyle(v) {
                _fillStyle = v;
                if (v && typeof v === "object" && Array.isArray(v._stops)) {
                    __borgor_canvas_op(nodeId, JSON.stringify({
                        op: "fillStyle",
                        grad: { x0: v._x0, y0: v._y0, x1: v._x1, y1: v._y1, stops: v._stops }
                    }), 0, 0);
                } else {
                    __borgor_canvas_op(nodeId, JSON.stringify({ op: "fillStyle", v: String(v) }), 0, 0);
                }
            },
            get strokeStyle() { return _strokeStyle; },
            set strokeStyle(v) {
                _strokeStyle = v;
                __borgor_canvas_op(nodeId, JSON.stringify({ op: "strokeStyle", v: String(v) }), 0, 0);
            },
            get lineWidth() { return _lineWidth; },
            set lineWidth(v) {
                _lineWidth = Number(v) || 1;
                __borgor_canvas_op(nodeId, JSON.stringify({ op: "lineWidth", v: _lineWidth }), 0, 0);
            },
            get font() { return _font; },
            set font(v) {
                _font = String(v);
                __borgor_canvas_op(nodeId, JSON.stringify({ op: "font", v: _font }), 0, 0);
            },
            get globalCompositeOperation() { return _gco; },
            set globalCompositeOperation(v) {
                _gco = String(v || "source-over");
                __borgor_canvas_op(nodeId, JSON.stringify({ op: "globalCompositeOperation", v: _gco }), 0, 0);
            },
            get textAlign() { return _textAlign; },
            set textAlign(v) { _textAlign = String(v || "start"); },
            get textBaseline() { return _textBaseline; },
            set textBaseline(v) { _textBaseline = String(v || "alphabetic"); },
            createLinearGradient: function(x0, y0, x1, y1) { return new CanvasGradient(x0, y0, x1, y1); },
            createRadialGradient: function(x0, y0, _r0, x1, y1, _r1) { return new CanvasGradient(x0, y0, x1, y1); },
            measureText: function(t) {
                var m = String(_font).match(/(\d+(?:\.\d+)?)px/);
                var sz = m ? Number(m[1]) : 12;
                return { width: String(t || "").length * sz * 0.6 };
            },
            save: function() { __borgor_canvas_op(nodeId, '{"op":"save"}', 0, 0); },
            restore: function() { __borgor_canvas_op(nodeId, '{"op":"restore"}', 0, 0); },
            translate: function(x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "translate", x: Number(x)||0, y: Number(y)||0 }), 0, 0); },
            scale: function(x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "scale", x: Number(x)||1, y: Number(y)||1 }), 0, 0); },
            rotate: function(a) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "rotate", angle: Number(a)||0 }), 0, 0); },
            setTransform: function(a, b, c, d, e, f) {
                if (a && typeof a === "object") {
                    __borgor_canvas_op(nodeId, JSON.stringify({ op: "setTransform", a: Number(a.a)||1, b: Number(a.b)||0, c: Number(a.c)||0, d: Number(a.d)||1, e: Number(a.e)||0, f: Number(a.f)||0 }), 0, 0);
                } else {
                    __borgor_canvas_op(nodeId, JSON.stringify({ op: "setTransform", a: Number(a)||1, b: Number(b)||0, c: Number(c)||0, d: Number(d)||1, e: Number(e)||0, f: Number(f)||0 }), 0, 0);
                }
            },
            resetTransform: function() { __borgor_canvas_op(nodeId, '{"op":"resetTransform"}', 0, 0); },
            fillRect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "fillRect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            strokeRect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "strokeRect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            clearRect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "clearRect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            beginPath: function() { __borgor_canvas_op(nodeId, '{"op":"beginPath"}', 0, 0); },
            closePath: function() { __borgor_canvas_op(nodeId, '{"op":"closePath"}', 0, 0); },
            moveTo: function(x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "moveTo", x: Number(x)||0, y: Number(y)||0 }), 0, 0); },
            lineTo: function(x, y) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "lineTo", x: Number(x)||0, y: Number(y)||0 }), 0, 0); },
            bezierCurveTo: function(cp1x, cp1y, cp2x, cp2y, x, y) {
                __borgor_canvas_op(nodeId, JSON.stringify({ op: "bezierCurveTo", cp1x: Number(cp1x)||0, cp1y: Number(cp1y)||0, cp2x: Number(cp2x)||0, cp2y: Number(cp2y)||0, x: Number(x)||0, y: Number(y)||0 }), 0, 0);
            },
            quadraticCurveTo: function(cpx, cpy, x, y) {
                __borgor_canvas_op(nodeId, JSON.stringify({ op: "quadraticCurveTo", cpx: Number(cpx)||0, cpy: Number(cpy)||0, x: Number(x)||0, y: Number(y)||0 }), 0, 0);
            },
            rect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "rect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            roundRect: function(x, y, w, h) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "rect", x: Number(x)||0, y: Number(y)||0, w: Number(w)||0, h: Number(h)||0 }), 0, 0); },
            arc: function(x, y, r, s, e, ccw) { __borgor_canvas_op(nodeId, JSON.stringify({ op: "arc", x: Number(x)||0, y: Number(y)||0, r: Number(r)||0, start: Number(s)||0, end: Number(e)||0, ccw: !!ccw }), 0, 0); },
            fill: function(pathOrRule, rule) {
                if (pathOrRule && typeof pathOrRule === "object" && typeof pathOrRule._d === "string") {
                    __borgor_canvas_op(nodeId, JSON.stringify({ op: "fill", path_d: pathOrRule._d, rule: typeof rule === "string" ? rule : "nonzero" }), 0, 0);
                } else {
                    __borgor_canvas_op(nodeId, JSON.stringify({ op: "fill", rule: typeof pathOrRule === "string" ? pathOrRule : "nonzero" }), 0, 0);
                }
            },
            stroke: function(path) {
                if (path && typeof path === "object" && typeof path._d === "string") {
                    __borgor_canvas_op(nodeId, JSON.stringify({ op: "stroke", path_d: path._d }), 0, 0);
                } else {
                    __borgor_canvas_op(nodeId, '{"op":"stroke"}', 0, 0);
                }
            },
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
    g.MutationObserver.prototype.observe = function(target, options) {
        if (target && typeof target.__nodeId === "number") {
            var opt = (options && typeof options === "object")
                ? options
                : { childList: true, attributes: true, characterData: true, subtree: true };
            this._targets = this._targets.filter(function(t) { return t.id !== target.__nodeId; });
            this._targets.push({
                id: target.__nodeId,
                childList: !!opt.childList,
                attributes: opt.attributes !== undefined ? !!opt.attributes : !!opt.attributeFilter,
                characterData: !!opt.characterData,
                subtree: !!opt.subtree,
                attributeFilter: Array.isArray(opt.attributeFilter) ? opt.attributeFilter : null
            });
        }
    };
    g.MutationObserver.prototype.disconnect = function() { this._targets = []; };
    g.MutationObserver.prototype.takeRecords = function() { return []; };
    g.__borgor_flush_mutations = function(records) {
        if (!records || !records.length) return;
        for (const obs of g.__borgor_mutation_observers) {
            if (!obs._targets.length) continue;
            var matched = [];
            for (var i = 0; i < records.length; i++) {
                var r = records[i];
                var ok = false;
                for (var j = 0; j < obs._targets.length; j++) {
                    var t = obs._targets[j];
                    if (r.type === "attributes") {
                        if (!t.attributes) continue;
                        if (t.attributeFilter && t.attributeFilter.indexOf(r.attribute_name) === -1) continue;
                    } else if (r.type === "childList") {
                        if (!t.childList) continue;
                    } else if (r.type === "characterData") {
                        if (!t.characterData) continue;
                    }
                    if (r.target === t.id) {
                        ok = true;
                        break;
                    }
                    if (t.subtree) {
                        var rNode = wrapNode(r.target);
                        if (t.id === 0) {
                            if (rNode && rNode.isConnected) {
                                ok = true;
                                break;
                            }
                        } else {
                            var tNode = wrapNode(t.id);
                            if (tNode && rNode && tNode.contains(rNode)) {
                                ok = true;
                                break;
                            }
                        }
                    }
                }
                if (ok) {
                    matched.push({
                        type: r.type,
                        target: wrapNode(r.target),
                        attributeName: r.attribute_name || null,
                        addedNodes: (r.added_nodes || []).map(wrapNode),
                        removedNodes: (r.removed_nodes || []).map(wrapNode),
                    });
                }
            }
            if (matched.length) {
                try { obs._cb(matched, obs); } catch (e) {
                    if (g.console && g.console.error) g.console.error("MutationObserver error:", e && e.message ? e.message : e);
                }
            }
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
        var rect = target.getBoundingClientRect ? target.getBoundingClientRect() : { x: 0, y: 0, top: 0, left: 0, width: 0, height: 0, right: 0, bottom: 0 };
        var sized = rect.width > 0 && rect.height > 0;
        var m = this._margin();
        var vw = g.innerWidth || 1280;
        var vh = g.innerHeight || 800;
        var visible = !sized || (rect.bottom >= -m && rect.top <= vh + m && rect.right >= -m && rect.left <= vw + m);
        var interRect = rect;
        if (sized && visible) {
            var il = Math.max(rect.left, -m);
            var it = Math.max(rect.top, -m);
            var ir = Math.min(rect.right, vw + m);
            var ib = Math.min(rect.bottom, vh + m);
            var iw = Math.max(0, ir - il);
            var ih = Math.max(0, ib - it);
            interRect = { x: il, y: it, left: il, top: it, right: il + iw, bottom: it + ih, width: iw, height: ih };
        } else if (!visible) {
            interRect = { x: 0, y: 0, left: 0, top: 0, right: 0, bottom: 0, width: 0, height: 0 };
        }
        return { rect: rect, interRect: interRect, visible: visible, sized: sized };
    };
    g.IntersectionObserver.prototype._check = function(target, force) {
        var r = this._measure(target);
        var prev = this._state.get(target);
        if (!force && prev && prev.visible === r.visible && (prev.sized || !r.sized)) return;
        this._state.set(target, { visible: r.visible, sized: r.sized });
        this._cb([{ target: target, isIntersecting: r.visible, intersectionRatio: r.visible ? 1.0 : 0.0, boundingClientRect: r.rect, intersectionRect: r.interRect, rootBounds: { x: 0, y: 0, left: 0, top: 0, right: g.innerWidth || 1280, bottom: g.innerHeight || 800, width: g.innerWidth || 1280, height: g.innerHeight || 800 }, time: g.performance ? g.performance.now() : 0 }], this);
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
    let _hasCustomElements = false;
    function upgradeElement(el, ctor) {
        if (el.__upgraded) return;
        el.__upgraded = true;
        Object.setPrototypeOf(el, ctor.prototype);
        g.__borgor_upgrading = el;
        try {
            new ctor();
        } catch (e) {
            if (g.console && g.console.error) g.console.error("custom element upgrade failed:", e && e.message ? (e.name || "Error") + ": " + e.message + (e.stack ? "\n" + e.stack : "") : (e && e.stack ? e.stack : e));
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
                if (g.console && g.console.error) g.console.error("connectedCallback failed:", e && e.message ? (e.name || "Error") + ": " + e.message + (e.stack ? "\n" + e.stack : "") : (e && e.stack ? e.stack : e));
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
    function upgradeSubtree(root) {
        if (!_hasCustomElements || !root) return;
        var stack = [root];
        while (stack.length > 0) {
            var n = stack.pop();
            if (!n) continue;
            var nt = n.nodeType;
            if (nt === 1) {
                var tag = n.localName;
                if (tag === "template") continue;
                var kids = nativeChildrenOf(n);
                if (tag && tag.indexOf("-") !== -1 && !n.__upgraded) {
                    var ctor = _customRegistry[tag];
                    if (ctor) upgradeElement(n, ctor);
                }
                for (var i = kids.length - 1; i >= 0; i--) stack.push(kids[i]);
            } else if (nt === 11 || nt === 9) {
                var fkids = nativeChildrenOf(n);
                for (var j = fkids.length - 1; j >= 0; j--) stack.push(fkids[j]);
            }
        }
    }
    g.customElements = {
        define: function(name, ctor) {
            const key = String(name).toLowerCase();
            _hasCustomElements = true;
            _customRegistry[key] = ctor;
            upgradeTag(key);
            const waiters = _customWaiters[key];
            if (waiters) {
                delete _customWaiters[key];
                waiters.forEach(function(res) { res(ctor); });
            }
        },
        get: function(name) { return _customRegistry[String(name).toLowerCase()]; },
        upgrade: function(root) { upgradeSubtree(root); },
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
    Node.prototype.ELEMENT_NODE = 1;
    Node.prototype.TEXT_NODE = 3;
    Node.prototype.COMMENT_NODE = 8;
    Node.prototype.DOCUMENT_NODE = 9;
    Node.prototype.DOCUMENT_FRAGMENT_NODE = 11;

    function CharacterData() {}
    CharacterData.prototype = Object.create(Node.prototype);
    CharacterData.prototype.constructor = CharacterData;
    function Text(data) {
        if (g.document && typeof g.document.createTextNode === "function") {
            return g.document.createTextNode(data == null ? "" : String(data));
        }
        this.__nodeType = 3;
        this.__nodeName = "#text";
    }
    Text.prototype = Object.create(CharacterData.prototype);
    Text.prototype.constructor = Text;
    function Comment(data) {
        if (g.document && typeof g.document.createComment === "function") {
            return g.document.createComment(data == null ? "" : String(data));
        }
        this.__isComment = true;
        this.__nodeType = 8;
        this.__nodeName = "#comment";
    }
    Comment.prototype = Object.create(CharacterData.prototype);
    Comment.prototype.constructor = Comment;

    function DocumentFragment() {
        if (g.document && typeof g.document.createDocumentFragment === "function") {
            return g.document.createDocumentFragment();
        }
        this.__isFragment = true;
        this.__nodeType = 11;
        this.__nodeName = "#document-fragment";
    }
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

    g.DOMStringMap = g.DOMStringMap || function DOMStringMap() {};
    g.DOMTokenList = g.DOMTokenList || function DOMTokenList() {};
    g.NamedNodeMap = g.NamedNodeMap || function NamedNodeMap() {};
    g.NodeList = g.NodeList || function NodeList() {};
    g.HTMLCollection = g.HTMLCollection || function HTMLCollection() {};
    g.CSSStyleDeclaration = g.CSSStyleDeclaration || function CSSStyleDeclaration() {};
    g.CSSRule = g.CSSRule || function CSSRule() {};
    var _cssRuleConsts = {
        STYLE_RULE: 1,
        CHARSET_RULE: 2,
        IMPORT_RULE: 3,
        MEDIA_RULE: 4,
        FONT_FACE_RULE: 5,
        PAGE_RULE: 6,
        KEYFRAMES_RULE: 7,
        KEYFRAME_RULE: 8,
        NAMESPACE_RULE: 10,
        SUPPORTS_RULE: 12
    };
    Object.assign(g.CSSRule, _cssRuleConsts);
    Object.assign(g.CSSRule.prototype, _cssRuleConsts);
    g.CSSStyleRule = function CSSStyleRule() {};
    g.CSSStyleRule.prototype = Object.create(g.CSSRule.prototype);
    g.CSSStyleRule.prototype.constructor = g.CSSStyleRule;
    g.CSSGroupingRule = function CSSGroupingRule() {};
    g.CSSGroupingRule.prototype = Object.create(g.CSSRule.prototype);
    g.CSSGroupingRule.prototype.constructor = g.CSSGroupingRule;
    g.CSSMediaRule = function CSSMediaRule() {};
    g.CSSMediaRule.prototype = Object.create(g.CSSGroupingRule.prototype);
    g.CSSMediaRule.prototype.constructor = g.CSSMediaRule;
    g.CSSSupportsRule = function CSSSupportsRule() {};
    g.CSSSupportsRule.prototype = Object.create(g.CSSGroupingRule.prototype);
    g.CSSSupportsRule.prototype.constructor = g.CSSSupportsRule;
    g.CSSFontFaceRule = function CSSFontFaceRule() {};
    g.CSSFontFaceRule.prototype = Object.create(g.CSSRule.prototype);
    g.CSSFontFaceRule.prototype.constructor = g.CSSFontFaceRule;
    g.CSSKeyframesRule = function CSSKeyframesRule() {};
    g.CSSKeyframesRule.prototype = Object.create(g.CSSRule.prototype);
    g.CSSKeyframesRule.prototype.constructor = g.CSSKeyframesRule;
    g.CSSKeyframeRule = function CSSKeyframeRule() {};
    g.CSSKeyframeRule.prototype = Object.create(g.CSSRule.prototype);
    g.CSSKeyframeRule.prototype.constructor = g.CSSKeyframeRule;
    g.CSSImportRule = function CSSImportRule() {};
    g.CSSImportRule.prototype = Object.create(g.CSSRule.prototype);
    g.CSSImportRule.prototype.constructor = g.CSSImportRule;
    g.CSSPageRule = function CSSPageRule() {};
    g.CSSPageRule.prototype = Object.create(g.CSSRule.prototype);
    g.CSSPageRule.prototype.constructor = g.CSSPageRule;
    g.StyleSheet = g.StyleSheet || function StyleSheet() {};
    g.StyleSheetList = g.StyleSheetList || function StyleSheetList() {};

    function BorgorElement(nodeId) {
        this.__nodeId = nodeId;
        this.__listeners = Object.create(null);
        var self = this;
        function getClasses() {
            return (__borgor_get_attr(self.__nodeId, "class") || "").split(/\s+/).filter(Boolean);
        }
        this.classList = Object.create(g.DOMTokenList.prototype);
        Object.defineProperties(this.classList, {
            length: { get: function() { return getClasses().length; }, configurable: true },
            value: {
                get: function() { return __borgor_get_attr(self.__nodeId, "class") || ""; },
                set: function(v) { __borgor_set_attr(self.__nodeId, "class", v == null ? "" : String(v)); },
                configurable: true
            }
        });
        this.classList.add = function() {
            var cur = getClasses();
            for (var i = 0; i < arguments.length; i++) {
                var tok = String(arguments[i]);
                if (tok && cur.indexOf(tok) === -1) cur.push(tok);
            }
            __borgor_set_attr(self.__nodeId, "class", cur.join(" "));
        };
        this.classList.remove = function() {
            var cur = getClasses();
            for (var i = 0; i < arguments.length; i++) {
                var tok = String(arguments[i]);
                cur = cur.filter(function(c) { return c !== tok; });
            }
            __borgor_set_attr(self.__nodeId, "class", cur.join(" "));
        };
        this.classList.contains = function(cls) {
            return getClasses().indexOf(String(cls)) !== -1;
        };
        this.classList.toggle = function(cls, force) {
            if (force === true) { this.add(cls); return true; }
            if (force === false) { this.remove(cls); return false; }
            if (this.contains(cls)) { this.remove(cls); return false; }
            this.add(cls); return true;
        };
        this.classList.replace = function(oldCls, newCls) {
            if (!this.contains(oldCls)) return false;
            this.remove(oldCls);
            this.add(newCls);
            return true;
        };
        this.classList.item = function(i) {
            var cur = getClasses();
            return i >= 0 && i < cur.length ? cur[i] : null;
        };
        this.classList.forEach = function(cb, thisArg) {
            var cur = getClasses();
            for (var i = 0; i < cur.length; i++) cb.call(thisArg, cur[i], i, this);
        };
        this.classList.values = function() { return getClasses()[Symbol.iterator](); };
        this.classList.keys = function() { return getClasses().keys(); };
        this.classList.entries = function() { return getClasses().entries(); };
        this.classList.toString = function() { return __borgor_get_attr(self.__nodeId, "class") || ""; };
        this.classList.supports = function() { return false; };
        this.classList[Symbol.iterator] = function() { return getClasses()[Symbol.iterator](); };
        this.dataset = new Proxy(Object.create(g.DOMStringMap.prototype), {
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
            if (!ev._composedPath) ev._composedPath = [g];
            ev.currentTarget = g;
            var wlist = (g.__borgor_listeners[ev.type] || []).slice();
            for (var wi = 0; wi < wlist.length; wi++) {
                wlist[wi].fn.call(g, ev);
                if (ev._stopImmediate) break;
            }
            return !ev.defaultPrevented;
        }
        if (typeof this.__nodeId !== "number" || this === g.document) {
            if (!ev.target) ev.target = this;
            if (!ev._composedPath) {
                ev._composedPath = this === g.document ? [g.document, g] : [this];
            }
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
        const chainIds = (__borgor_ancestor_chain(this.__nodeId) || "").split(",").filter(Boolean).map(Number).filter(function(id) { return id !== 0; });
        const path = chainIds.map(wrapNode).filter(Boolean);
        if (!path.length) path.push(this);
        ev._composedPath = path.slice().reverse().concat([g.document, g]);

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
            if (this.__nodeType !== undefined) return this.__nodeType;
            return typeof this.__nodeId === "number" ? (this.__nodeType = nodeInfo(this.__nodeId).nodeType) : 9;
        }
    });
    Object.defineProperty(Node.prototype, "nodeName", {
        configurable: true,
        get: function() {
            if (this.__isComment) return "#comment";
            if (this.__isFragment) return "#document-fragment";
            if (this.__nodeName !== undefined) return this.__nodeName;
            return typeof this.__nodeId === "number" ? (this.__nodeName = nodeInfo(this.__nodeId).nodeName) : "#document";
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
            if (typeof this.__nodeId !== "number") {
                if (this === g.document) return true;
                if (this && this.host) return !!this.host.isConnected;
                return false;
            }
            const chain = (__borgor_ancestor_chain(this.__nodeId) || "").split(",").filter(Boolean).map(Number);
            if (chain.length === 0) return false;
            if (chain[0] === 0) return true;
            var rootNode = wrapNode(chain[0]);
            if (rootNode && rootNode.host) return !!rootNode.host.isConnected;
            return false;
        }
    });
    function nativeChildNodesOf(node) {
        if (!node || typeof node.__nodeId !== "number") return makeDomList([]);
        var raw = __borgor_children(node.__nodeId);
        return makeDomList(raw ? raw.split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); }) : []);
    }
    Object.defineProperty(Node.prototype, "childNodes", {
        configurable: true,
        get: function() { return nativeChildNodesOf(this); }
    });
    Object.defineProperty(Node.prototype, "firstChild", { configurable: true, get: function() { const c = nativeChildNodesOf(this); return c.length ? c[0] : null; } });
    Object.defineProperty(Node.prototype, "lastChild", { configurable: true, get: function() { const c = nativeChildNodesOf(this); return c.length ? c[c.length - 1] : null; } });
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
    function fireConnected(rootNode) {
        if (!_hasCustomElements || !rootNode || rootNode.nodeType !== 1 || !rootNode.isConnected) return;
        var stack = [rootNode];
        while (stack.length > 0) {
            var n = stack.pop();
            if (!n || n.nodeType !== 1 || n.__connectedVisited) continue;
            var tag = n.localName;
            if (tag === "template") continue;
            n.__connectedVisited = true;
            // Snapshot pre-existing children BEFORE upgrade/connectedCallback, because
            // any nodes appended inside connectedCallback are handled by appendChild.
            var kids = nativeChildrenOf(n);
            if (tag && tag.indexOf("-") !== -1 && !n.__upgraded) {
                var ctor = _customRegistry[tag];
                if (ctor) upgradeElement(n, ctor);
            } else if (n.__upgraded && !n.__connectedFired && typeof n.connectedCallback === "function") {
                n.__connectedFired = true;
                try { n.connectedCallback(); } catch (e) {
                    if (g.console && g.console.error) g.console.error("connectedCallback failed:", e && e.message ? (e.name || "Error") + ": " + e.message + (e.stack ? "\n" + e.stack : "") : (e && e.stack ? e.stack : e));
                }
            }
            for (var i = kids.length - 1; i >= 0; i--) {
                if (kids[i] && !kids[i].__connectedVisited) stack.push(kids[i]);
            }
        }
    }
    Node.prototype.appendChild = function(child) {
        if (child && typeof child.__nodeId === "number") {
            if (child.__isFragment) {
                var kids = nativeChildNodesOf(child);
                for (var i = 0; i < kids.length; i++) {
                    __borgor_append_child(this.__nodeId, kids[i].__nodeId);
                    fireConnected(kids[i]);
                }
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
                var kids = nativeChildNodesOf(newNode);
                for (var i = 0; i < kids.length; i++) {
                    __borgor_insert_before(this.__nodeId, kids[i].__nodeId, refId);
                    fireConnected(kids[i]);
                }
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
        if (typeof this.__nodeId !== "number") return null;
        var cloned = wrapNode(__borgor_clone_node(this.__nodeId, !!deep));
        if (cloned && this.tagName === "TEMPLATE" && deep && this.__templateContent) {
            cloned.__templateContent = this.__templateContent.cloneNode(true);
        }
        return cloned;
    };
    Node.prototype.removeChild = function(child) {
        if (child && typeof child.__nodeId === "number") {
            child.__connectedVisited = false;
            __borgor_remove_child(this.__nodeId, child.__nodeId);
        }
        return child;
    };
    Node.prototype.hasChildNodes = function() { return this.childNodes.length > 0; };
    Node.DOCUMENT_POSITION_DISCONNECTED = 1;
    Node.DOCUMENT_POSITION_PRECEDING = 2;
    Node.DOCUMENT_POSITION_FOLLOWING = 4;
    Node.DOCUMENT_POSITION_CONTAINS = 8;
    Node.DOCUMENT_POSITION_CONTAINED_BY = 16;
    Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC = 32;
    Node.prototype.DOCUMENT_POSITION_DISCONNECTED = 1;
    Node.prototype.DOCUMENT_POSITION_PRECEDING = 2;
    Node.prototype.DOCUMENT_POSITION_FOLLOWING = 4;
    Node.prototype.DOCUMENT_POSITION_CONTAINS = 8;
    Node.prototype.DOCUMENT_POSITION_CONTAINED_BY = 16;
    Node.prototype.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC = 32;
    Node.prototype.contains = function(other) {
        if (!other || typeof other.__nodeId !== "number" || typeof this.__nodeId !== "number") return false;
        const chain = (__borgor_ancestor_chain(other.__nodeId) || "").split(",").filter(Boolean).map(Number);
        return chain.indexOf(this.__nodeId) !== -1;
    };
    Node.prototype.compareDocumentPosition = function(other) {
        if (this === other) return 0;
        if (!other || typeof other.__nodeId !== "number" || typeof this.__nodeId !== "number") {
            return 1 | 32;
        }
        var c1 = (__borgor_ancestor_chain(this.__nodeId) || "").split(",").filter(Boolean).map(Number);
        var c2 = (__borgor_ancestor_chain(other.__nodeId) || "").split(",").filter(Boolean).map(Number);
        if (!c1.length || !c2.length || c1[0] !== c2[0]) return 1 | 32;
        if (c2.indexOf(this.__nodeId) !== -1) return 16 | 4; // CONTAINED_BY | FOLLOWING
        if (c1.indexOf(other.__nodeId) !== -1) return 8 | 2; // CONTAINS | PRECEDING
        var i = 0;
        while (i < c1.length && i < c2.length && c1[i] === c2[i]) i++;
        if (i === 0) return 1 | 32;
        var parentId = c1[i - 1];
        var sibs = (__borgor_children(parentId) || "").split(",").filter(Boolean).map(Number);
        var idx1 = sibs.indexOf(c1[i]);
        var idx2 = sibs.indexOf(c2[i]);
        if (idx1 >= 0 && idx2 >= 0) return idx1 < idx2 ? 4 : 2;
        return this.__nodeId < other.__nodeId ? 4 : 2;
    };
    Node.prototype.getRootNode = function() {
        var cur = this;
        while (cur && cur.parentNode) cur = cur.parentNode;
        if (cur && cur.nodeType === 1 && cur.tagName === "HTML") return g.document;
        return cur || g.document;
    };
    Node.prototype.isSameNode = function(other) {
        return this === other;
    };
    Node.prototype.isEqualNode = function(other) {
        if (!other || typeof other !== "object") return false;
        if (this === other) return true;
        if (this.nodeType !== other.nodeType) return false;
        if (this.nodeName !== other.nodeName) return false;
        if (this.nodeType === 3 || this.nodeType === 8) {
            return (this.nodeValue || "") === (other.nodeValue || "");
        }
        if (this.nodeType === 1) {
            var a1 = this.attributes || [];
            var a2 = other.attributes || [];
            if (a1.length !== a2.length) return false;
            for (var i = 0; i < a1.length; i++) {
                var n = a1[i].name;
                if (other.getAttribute(n) !== a1[i].value) return false;
            }
        }
        var c1 = this.childNodes || [];
        var c2 = other.childNodes || [];
        if (c1.length !== c2.length) return false;
        for (var j = 0; j < c1.length; j++) {
            if (!c1[j] || !c1[j].isEqualNode || !c1[j].isEqualNode(c2[j])) return false;
        }
        return true;
    };
    Node.prototype.matches = function() { return false; };

    // Attach DOM NodeList / HTMLCollection / NamedNodeMap .item() & .namedItem() helpers
    function makeDomList(arr) {
        arr.item = function(idx) {
            var i = idx | 0;
            return i >= 0 && i < arr.length ? arr[i] : null;
        };
        arr.namedItem = function(name) {
            var target = String(name);
            for (var i = 0; i < arr.length; i++) {
                var el = arr[i];
                if (!el) continue;
                if (el.id === target || (el.getAttribute && (el.getAttribute("id") === target || el.getAttribute("name") === target)) || el.name === target) {
                    return el;
                }
            }
            return null;
        };
        return arr;
    }

    // Element + DocumentFragment shared query/children methods
    function nativeChildrenOf(node) {
        if (!node || typeof node.__nodeId !== "number") return makeDomList([]);
        var raw = __borgor_children(node.__nodeId);
        if (!raw) return makeDomList([]);
        var ids = raw.split(",");
        var out = [];
        for (var i = 0; i < ids.length; i++) {
            if (!ids[i]) continue;
            var w = wrapNode(Number(ids[i]));
            if (w && w.nodeType === 1) out.push(w);
        }
        return makeDomList(out);
    }
    function installContainerMethods(proto) {
        Object.defineProperty(proto, "children", {
            configurable: true,
            get: function() { return nativeChildrenOf(this); }
        });
        Object.defineProperty(proto, "firstElementChild", {
            configurable: true,
            get: function() { const c = nativeChildrenOf(this); return c.length ? c[0] : null; }
        });
        Object.defineProperty(proto, "lastElementChild", {
            configurable: true,
            get: function() { const c = nativeChildrenOf(this); return c.length ? c[c.length - 1] : null; }
        });
        Object.defineProperty(proto, "childElementCount", {
            configurable: true,
            get: function() { return nativeChildrenOf(this).length; }
        });
        proto.querySelector = function(sel) {
            if (!this || typeof this.__nodeId !== "number") return null;
            var raw = __borgor_query_within(this.__nodeId, String(sel));
            if (!raw) return null;
            var comma = raw.indexOf(",");
            return wrapNode(Number(comma >= 0 ? raw.slice(0, comma) : raw));
        };
        proto.querySelectorAll = function(sel) {
            if (!this || typeof this.__nodeId !== "number") return makeDomList([]);
            return makeDomList(__borgor_query_within(this.__nodeId, String(sel)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); }));
        };
        proto.getElementById = function(id) {
            if (!this || typeof this.__nodeId !== "number") return null;
            var raw = __borgor_query_within(this.__nodeId, "#" + String(id));
            if (!raw) return null;
            var comma = raw.indexOf(",");
            return wrapNode(Number(comma >= 0 ? raw.slice(0, comma) : raw));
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
    Object.defineProperty(Element.prototype, "tagName", { configurable: true, get: function() { return this.__tagName !== undefined ? this.__tagName : (this.__tagName = nodeInfo(this.__nodeId).tagName); } });
    Object.defineProperty(Element.prototype, "localName", { configurable: true, get: function() { return this.__localName !== undefined ? this.__localName : (this.__localName = this.tagName.toLowerCase()); } });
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
        get: function() {
            if (this.tagName === "TEMPLATE") return __borgor_get_inner_html(this.content.__nodeId);
            return __borgor_get_inner_html(this.__nodeId);
        },
        set: function(v) {
            var html = v == null ? "" : String(v);
            if (this.tagName === "TEMPLATE") {
                __borgor_set_html(this.content.__nodeId, html);
                return;
            }
            __borgor_set_html(this.__nodeId, html);
            if (_hasCustomElements && this.isConnected) {
                var kids = this.children;
                for (var i = 0; i < kids.length; i++) fireConnected(kids[i]);
            }
        }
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
            if (this.__attrsProxy) return this.__attrsProxy;
            var el = this;
            function readAttrs() {
                try {
                    var pairs = JSON.parse(__borgor_list_attrs(el.__nodeId));
                    var arr = [];
                    if (Array.isArray(pairs)) {
                        for (var i = 0; i < pairs.length; i++) {
                            arr.push({ name: pairs[i][0], localName: pairs[i][0], value: pairs[i][1], ownerElement: el });
                        }
                    }
                    return arr;
                } catch (_e) { return []; }
            }
            var target = {};
            this.__attrsProxy = new Proxy(target, {
                get: function(_t, prop) {
                    if (prop === "length") return readAttrs().length;
                    if (prop === "item") return function(i) { var a = readAttrs(); return i >= 0 && i < a.length ? a[i] : null; };
                    if (prop === "getNamedItem") return function(n) {
                        var low = String(n).toLowerCase();
                        var a = readAttrs();
                        for (var i = 0; i < a.length; i++) if (a[i].name.toLowerCase() === low) return a[i];
                        return null;
                    };
                    if (prop === "removeNamedItem") return function(n) {
                        var v = __borgor_get_attr(el.__nodeId, String(n));
                        __borgor_remove_attr(el.__nodeId, String(n));
                        return { name: String(n), value: v || "" };
                    };
                    if (prop === "setNamedItem") return function(attr) {
                        if (attr && attr.name != null) __borgor_set_attr(el.__nodeId, String(attr.name), String(attr.value || ""));
                        return attr;
                    };
                    if (prop === Symbol.iterator) return function() { return readAttrs()[Symbol.iterator](); };
                    if (typeof prop === "string") {
                        var idx = Number(prop);
                        if (idx >= 0 && String(idx) === prop) {
                            var a = readAttrs();
                            return idx < a.length ? a[idx] : undefined;
                        }
                        if (prop === "map" || prop === "forEach" || prop === "filter" || prop === "slice") {
                            return function() { return Array.prototype[prop].apply(readAttrs(), arguments); };
                        }
                        var a2 = readAttrs();
                        var low2 = prop.toLowerCase();
                        for (var j = 0; j < a2.length; j++) if (a2[j].name.toLowerCase() === low2) return a2[j];
                    }
                    return undefined;
                },
                has: function(_t, prop) {
                    if (prop === "length") return true;
                    var a = readAttrs();
                    if (typeof prop === "string") {
                        var idx = Number(prop);
                        if (idx >= 0 && String(idx) === prop) return idx < a.length;
                        var low = prop.toLowerCase();
                        for (var i = 0; i < a.length; i++) if (a[i].name.toLowerCase() === low) return true;
                    }
                    return false;
                },
                ownKeys: function() {
                    var a = readAttrs();
                    var keys = [];
                    for (var i = 0; i < a.length; i++) keys.push(String(i));
                    return keys;
                },
                getOwnPropertyDescriptor: function(_t, prop) {
                    var a = readAttrs();
                    var idx = Number(prop);
                    if (idx >= 0 && String(idx) === prop && idx < a.length) {
                        return { configurable: true, enumerable: true, value: a[idx] };
                    }
                    return undefined;
                }
            });
            return this.__attrsProxy;
        }
    });
    Element.prototype.getAttributeNames = function() {
        return this.attributes.map(function(a) { return a.name; });
    };
    Element.prototype.getAttribute = function(k) { return __borgor_get_attr(this.__nodeId, String(k)); };
    function _scheduleImgLoad(imgEl, val) {
        imgEl.__loadPending = true;
        g.setTimeout(function() {
            if (imgEl.getAttribute("src") === val) {
                imgEl.__loadPending = false;
                imgEl.__loadedSrc = val;
                imgEl.dispatchEvent(new g.Event("load", { bubbles: false, cancelable: false }));
            }
        }, 0);
    }
    Element.prototype.setAttribute = function(k, v) {
        var key = String(k);
        var val = String(v);
        var isImgSrc = this.tagName === "IMG" && key.toLowerCase() === "src";
        var prev = isImgSrc ? __borgor_get_attr(this.__nodeId, "src") : null;
        __borgor_set_attr(this.__nodeId, key, val);
        if (isImgSrc && val.trim() && val !== prev) {
            _scheduleImgLoad(this, val);
        }
    };
    Element.prototype.removeAttribute = function(k) {
        var key = String(k);
        if (this.tagName === "IMG" && key.toLowerCase() === "src") {
            this.__loadPending = false;
            this.__loadedSrc = null;
        }
        __borgor_remove_attr(this.__nodeId, key);
    };
    Element.prototype.hasAttribute = function(k) { return __borgor_get_attr(this.__nodeId, String(k)) !== null; };
    Element.prototype.getAttributeNode = function(k) {
        var key = String(k);
        var val = __borgor_get_attr(this.__nodeId, key);
        if (val === null) return null;
        return {
            nodeType: 2,
            nodeName: key,
            name: key,
            localName: key,
            value: val,
            nodeValue: val,
            textContent: val,
            ownerElement: this,
            specified: true
        };
    };
    Element.prototype.getAttributeNodeNS = function(_ns, k) { return this.getAttributeNode(k); };
    Element.prototype.setAttributeNode = function(attr) {
        if (!attr || attr.name == null) return null;
        var prev = this.getAttributeNode(attr.name);
        this.setAttribute(attr.name, attr.value == null ? "" : String(attr.value));
        attr.ownerElement = this;
        return prev;
    };
    Element.prototype.setAttributeNodeNS = function(attr) { return this.setAttributeNode(attr); };
    Element.prototype.removeAttributeNode = function(attr) {
        if (!attr || attr.name == null) return attr || null;
        this.removeAttribute(attr.name);
        try { attr.ownerElement = null; } catch (_e) {}
        return attr;
    };
    Element.prototype.hasAttributes = function() { return this.attributes.length > 0; };
    Element.prototype.getAttributeNS = function(_ns, k) { return this.getAttribute(k); };
    Element.prototype.setAttributeNS = function(_ns, k, v) { this.setAttribute(k, v); };
    Element.prototype.removeAttributeNS = function(_ns, k) { this.removeAttribute(k); };
    Element.prototype.hasAttributeNS = function(_ns, k) { return this.hasAttribute(k); };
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
    Object.defineProperty(Element.prototype, "shadowRoot", {
        configurable: true,
        get: function() { return this.__shadowRoot || null; }
    });
    Element.prototype.attachShadow = function(opts) {
        if (!this.__shadowRoot) {
            const root = wrapNode(__borgor_create_element("shadow-root"));
            Object.setPrototypeOf(root, ShadowRoot.prototype);
            root.mode = (opts && opts.mode) || "open";
            root.adoptedStyleSheets = [];
            this.__shadowRoot = root;
            __borgor_append_child(this.__nodeId, root.__nodeId);
        }
        return this.__shadowRoot;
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
        set: function(v) {
            var n = Math.max(0, Math.floor(Number(v) || 0));
            __borgor_set_attr(this.__nodeId, "width", String(n));
            if (this.tagName === "CANVAS" && n > 0) {
                __borgor_canvas_op(this.__nodeId, '{"op":"resize"}', n, this.height || 150);
            }
        }
    });
    Object.defineProperty(HTMLElement.prototype, "height", {
        configurable: true,
        get: function() { const v = __borgor_get_attr(this.__nodeId, "height"); return v ? Number(v) : 150; },
        set: function(v) {
            var n = Math.max(0, Math.floor(Number(v) || 0));
            __borgor_set_attr(this.__nodeId, "height", String(n));
            if (this.tagName === "CANVAS" && n > 0) {
                __borgor_canvas_op(this.__nodeId, '{"op":"resize"}', this.width || 300, n);
            }
        }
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
    ["pathname", "search", "hash", "host", "hostname", "protocol", "port", "origin"].forEach(function(prop) {
        Object.defineProperty(HTMLElement.prototype, prop, {
            configurable: true,
            get: function() {
                if (this.tagName === "A" || this.tagName === "AREA") {
                    var raw = __borgor_get_attr(this.__nodeId, "href");
                    if (raw == null) return "";
                    try {
                        var u = new g.URL(raw, g.location ? g.location.href : "about:blank");
                        return u[prop] || "";
                    } catch (_e) {
                        return "";
                    }
                }
                return this["__own_" + prop];
            },
            set: function(v) {
                if (this.tagName === "A" || this.tagName === "AREA") {
                    try {
                        var raw = __borgor_get_attr(this.__nodeId, "href") || g.location.href;
                        var u = new g.URL(raw, g.location ? g.location.href : "about:blank");
                        u[prop] = String(v);
                        __borgor_set_attr(this.__nodeId, "href", u.href);
                        return;
                    } catch (_e) {}
                }
                this["__own_" + prop] = v;
            }
        });
    });
    Object.defineProperty(HTMLElement.prototype, "content", {
        configurable: true,
        get: function() {
            if (this.tagName === "TEMPLATE") {
                if (!this.__templateContent) {
                    var frag = g.document.createDocumentFragment();
                    var kids = nativeChildNodesOf(this);
                    for (var i = 0; i < kids.length; i++) __borgor_append_child(frag.__nodeId, kids[i].__nodeId);
                    this.__templateContent = frag;
                }
                return this.__templateContent;
            }
            return this.__ownContent;
        },
        set: function(v) {
            if (this.tagName === "TEMPLATE") return;
            this.__ownContent = v;
        }
    });
    Object.defineProperty(HTMLElement.prototype, "sheet", {
        configurable: true,
        get: function() {
            if (this.tagName === "STYLE" || this.tagName === "LINK") {
                if (!this.__sheet) {
                    var sh = new g.CSSStyleSheet();
                    sh.ownerNode = this;
                    if (this.tagName === "STYLE") {
                        var initialTxt = this.textContent || "";
                        if (initialTxt.trim()) {
                            sh._initFromText(initialTxt);
                        }
                    } else {
                        sh.href = this.getAttribute("href") || null;
                    }
                    this.__sheet = sh;
                }
                return this.__sheet;
            }
            return this.__ownSheet !== undefined ? this.__ownSheet : null;
        },
        set: function(v) {
            if (this.tagName === "STYLE" || this.tagName === "LINK") return;
            this.__ownSheet = v;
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
    g.HTMLOptionsCollection = g.HTMLOptionsCollection || function HTMLOptionsCollection() {};
    Object.defineProperties(g.HTMLOptionElement.prototype, {
        selected: {
            configurable: true,
            get: function() {
                if (this.__selected !== undefined) return !!this.__selected;
                return this.hasAttribute("selected");
            },
            set: function(v) {
                var b = !!v;
                this.__selected = b;
                if (b) {
                    var p = this.parentElement;
                    while (p && p.tagName !== "SELECT") p = p.parentElement;
                    if (p && !p.multiple) {
                        var opts = p.options;
                        for (var i = 0; i < opts.length; i++) {
                            if (opts[i] !== this) opts[i].__selected = false;
                        }
                        __borgor_set_form_value(p.__nodeId, this.value);
                    }
                }
            }
        },
        defaultSelected: {
            configurable: true,
            get: function() { return this.hasAttribute("selected"); },
            set: function(v) {
                if (v) this.setAttribute("selected", "");
                else this.removeAttribute("selected");
            }
        },
        value: {
            configurable: true,
            get: function() {
                var a = this.getAttribute("value");
                return a !== null ? a : (this.textContent || "").trim();
            },
            set: function(v) { this.setAttribute("value", String(v)); }
        },
        text: {
            configurable: true,
            get: function() { return (this.textContent || "").trim(); },
            set: function(v) { this.textContent = v == null ? "" : String(v); }
        },
        label: {
            configurable: true,
            get: function() {
                var l = this.getAttribute("label");
                return l !== null ? l : this.text;
            },
            set: function(v) { this.setAttribute("label", String(v)); }
        },
        index: {
            configurable: true,
            get: function() {
                var p = this.parentElement;
                while (p && p.tagName !== "SELECT") p = p.parentElement;
                if (!p) return 0;
                var opts = p.options;
                for (var i = 0; i < opts.length; i++) {
                    if (opts[i] === this) return i;
                }
                return 0;
            }
        }
    });
    Object.defineProperties(g.HTMLSelectElement.prototype, {
        options: {
            configurable: true,
            get: function() {
                var sel = this;
                var list = this.querySelectorAll("option");
                list.item = function(i) { return this[i] || null; };
                list.namedItem = function(name) {
                    for (var i = 0; i < this.length; i++) {
                        if (this[i].id === name || this[i].getAttribute("name") === name) return this[i];
                    }
                    return null;
                };
                list.add = function(opt, before) { sel.add(opt, before); };
                list.remove = function(idx) { sel.remove(idx); };
                return list;
            }
        },
        selectedOptions: {
            configurable: true,
            get: function() {
                var opts = this.options;
                var out = [];
                for (var i = 0; i < opts.length; i++) {
                    if (opts[i].selected) out.push(opts[i]);
                }
                if (!out.length && !this.multiple && opts.length > 0) out.push(opts[0]);
                out.item = function(i) { return this[i] || null; };
                return out;
            }
        },
        selectedIndex: {
            configurable: true,
            get: function() {
                var opts = this.options;
                for (var i = 0; i < opts.length; i++) {
                    if (opts[i].selected) return i;
                }
                return (!this.multiple && opts.length > 0) ? 0 : -1;
            },
            set: function(idx) {
                var n = Number(idx);
                var opts = this.options;
                for (var i = 0; i < opts.length; i++) {
                    opts[i].__selected = (i === n);
                }
                if (n >= 0 && n < opts.length) {
                    __borgor_set_form_value(this.__nodeId, opts[n].value);
                }
            }
        },
        multiple: {
            configurable: true,
            get: function() { return this.hasAttribute("multiple"); },
            set: function(v) {
                if (v) this.setAttribute("multiple", "");
                else this.removeAttribute("multiple");
            }
        },
        type: {
            configurable: true,
            get: function() { return this.multiple ? "select-multiple" : "select-one"; }
        },
        length: {
            configurable: true,
            get: function() { return this.options.length; }
        },
        value: {
            configurable: true,
            get: function() {
                var opts = this.options;
                for (var i = 0; i < opts.length; i++) {
                    if (opts[i].selected) return opts[i].value;
                }
                if (!this.multiple && opts.length > 0) return opts[0].value;
                return __borgor_get_form_value(this.__nodeId);
            },
            set: function(v) {
                var s = String(v == null ? "" : v);
                __borgor_set_form_value(this.__nodeId, s);
                var opts = this.options;
                for (var i = 0; i < opts.length; i++) {
                    opts[i].__selected = (opts[i].value === s);
                }
            }
        }
    });
    g.HTMLSelectElement.prototype.add = function(opt, before) {
        if (!opt) return;
        if (typeof before === "number") {
            var ref = this.options[before] || null;
            this.insertBefore(opt, ref);
        } else if (before && before.__nodeId != null) {
            this.insertBefore(opt, before);
        } else {
            this.appendChild(opt);
        }
    };
    g.HTMLSelectElement.prototype.remove = function(idx) {
        if (idx === undefined) {
            if (this.parentNode) this.parentNode.removeChild(this);
            return;
        }
        var opt = this.options[idx];
        if (opt && opt.parentNode) opt.parentNode.removeChild(opt);
    };
    g.Option = function(text, value, defaultSelected, selected) {
        var opt = g.document.createElement("option");
        if (text != null) opt.textContent = String(text);
        if (value != null) opt.setAttribute("value", String(value));
        if (defaultSelected) opt.defaultSelected = true;
        if (selected) opt.selected = true;
        return opt;
    };
    Object.defineProperties(g.HTMLInputElement.prototype, {
        defaultValue: {
            configurable: true,
            get: function() { return this.getAttribute("value") || ""; },
            set: function(v) { this.setAttribute("value", String(v)); }
        },
        defaultChecked: {
            configurable: true,
            get: function() { return this.hasAttribute("checked"); },
            set: function(v) {
                if (v) this.setAttribute("checked", "");
                else this.removeAttribute("checked");
            }
        },
        files: {
            configurable: true,
            get: function() { return this.__files || []; },
            set: function(v) { this.__files = v; }
        }
    });
    Object.defineProperties(g.HTMLTextAreaElement.prototype, {
        defaultValue: {
            configurable: true,
            get: function() { return this.textContent || ""; },
            set: function(v) { this.textContent = v == null ? "" : String(v); }
        },
        type: {
            configurable: true,
            get: function() { return "textarea"; }
        }
    });
    Object.defineProperties(g.HTMLFormElement.prototype, {
        elements: {
            configurable: true,
            get: function() {
                var list = this.querySelectorAll("input,select,textarea,button,fieldset,object,output");
                list.item = function(i) { return this[i] || null; };
                list.namedItem = function(name) {
                    for (var i = 0; i < this.length; i++) {
                        if (this[i].id === name || this[i].getAttribute("name") === name) return this[i];
                    }
                    return null;
                };
                return list;
            }
        },
        length: {
            configurable: true,
            get: function() { return this.elements.length; }
        }
    });
    g.HTMLFormElement.prototype.reset = function() {
        var els = this.elements;
        for (var i = 0; i < els.length; i++) {
            if (els[i].tagName === "INPUT" || els[i].tagName === "TEXTAREA") {
                els[i].value = els[i].defaultValue || "";
            }
        }
    };
    ["SVGSVGElement", "SVGPathElement", "SVGGElement", "SVGTextElement", "SVGCircleElement",
     "SVGRectElement", "SVGLineElement", "SVGPolygonElement", "SVGPolylineElement", "SVGUseElement",
     "SVGDefsElement"].forEach(function(name) {
        function SubSvg() {}
        SubSvg.prototype = Object.create(SVGElement.prototype);
        SubSvg.prototype.constructor = SubSvg;
        g[name] = SubSvg;
    });
    Object.defineProperties(g.HTMLImageElement.prototype, {
        src: {
            configurable: true,
            get: function() {
                var raw = __borgor_get_attr(this.__nodeId, "src");
                if (!raw) return "";
                try { return new BorgorURL(raw, __borgor_get_url()).toString(); }
                catch (_e) { return raw; }
            },
            set: function(v) {
                if (v == null) {
                    this.__loadPending = false;
                    this.__loadedSrc = null;
                    __borgor_remove_attr(this.__nodeId, "src");
                } else {
                    var s = String(v);
                    var prev = __borgor_get_attr(this.__nodeId, "src");
                    __borgor_set_attr(this.__nodeId, "src", s);
                    if (s.trim() && s !== prev) {
                        _scheduleImgLoad(this, s);
                    }
                }
            }
        },
        currentSrc: {
            configurable: true,
            get: function() { return this.src; }
        },
        complete: {
            configurable: true,
            get: function() {
                var raw = __borgor_get_attr(this.__nodeId, "src");
                if (!raw || !raw.trim()) return false;
                if (this.__loadPending) return false;
                return true;
            }
        },
        naturalWidth: {
            configurable: true,
            get: function() {
                if (!this.complete) return 0;
                var w = Number(__borgor_get_attr(this.__nodeId, "width"));
                if (w > 0) return w;
                var rect = this.getBoundingClientRect();
                return rect.width > 0 ? Math.round(rect.width) : 320;
            }
        },
        naturalHeight: {
            configurable: true,
            get: function() {
                if (!this.complete) return 0;
                var h = Number(__borgor_get_attr(this.__nodeId, "height"));
                if (h > 0) return h;
                var rect = this.getBoundingClientRect();
                return rect.height > 0 ? Math.round(rect.height) : 180;
            }
        },
        decoding: {
            configurable: true,
            get: function() { return __borgor_get_attr(this.__nodeId, "decoding") || "auto"; },
            set: function(v) { __borgor_set_attr(this.__nodeId, "decoding", String(v || "auto")); }
        },
        loading: {
            configurable: true,
            get: function() { return __borgor_get_attr(this.__nodeId, "loading") || "eager"; },
            set: function(v) { __borgor_set_attr(this.__nodeId, "loading", String(v || "eager")); }
        }
    });
    g.HTMLImageElement.prototype.decode = function() { return Promise.resolve(); };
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

    function _makeCssRuleStyle(declText) {
        var props = Object.create(null);
        var order = [];
        var src = String(declText || "");
        var start = 0, quote = "", paren = 0;
        function pushDecl(chunk) {
            var c = chunk.trim();
            if (!c) return;
            var col = c.indexOf(":");
            if (col <= 0) return;
            var k = c.slice(0, col).trim().toLowerCase();
            var v = c.slice(col + 1).trim();
            if (!(k in props)) order.push(k);
            props[k] = v;
        }
        for (var i = 0; i < src.length; i++) {
            var ch = src[i];
            if (quote) {
                if (ch === "\\" && i + 1 < src.length) { i++; continue; }
                if (ch === quote) quote = "";
                continue;
            }
            if (ch === '"' || ch === "'") { quote = ch; continue; }
            if (ch === "(") { paren++; continue; }
            if (ch === ")" && paren > 0) { paren--; continue; }
            if (ch === ";" && paren === 0) {
                pushDecl(src.slice(start, i));
                start = i + 1;
            }
        }
        pushDecl(src.slice(start));
        var st = Object.create(g.CSSStyleDeclaration.prototype);
        Object.defineProperties(st, {
            cssText: {
                enumerable: true,
                configurable: true,
                get: function() {
                    return order.map(function(k) { return k + ": " + props[k] + ";"; }).join(" ");
                },
                set: function(v) {
                    order.length = 0;
                    for (var key in props) delete props[key];
                    String(v || "").split(";").forEach(pushDecl);
                }
            },
            length: { enumerable: true, configurable: true, get: function() { return order.length; } }
        });
        st.item = function(idx) { return order[idx] || ""; };
        st.getPropertyValue = function(p) { return props[String(p || "").toLowerCase()] || ""; };
        st.getPropertyPriority = function(p) {
            var val = props[String(p || "").toLowerCase()] || "";
            return /!important\s*$/i.test(val) ? "important" : "";
        };
        st.setProperty = function(p, v) {
            var k = String(p || "").toLowerCase();
            if (!(k in props)) order.push(k);
            props[k] = String(v == null ? "" : v);
        };
        st.removeProperty = function(p) {
            var k = String(p || "").toLowerCase();
            var prev = props[k] || "";
            delete props[k];
            var idx = order.indexOf(k);
            if (idx >= 0) order.splice(idx, 1);
            return prev;
        };
        return new Proxy(st, {
            get: function(target, prop, receiver) {
                if (typeof prop === "symbol" || prop in target) return Reflect.get(target, prop, receiver);
                return props[camelToKebab(prop)] || "";
            },
            set: function(target, prop, val, receiver) {
                if (typeof prop === "symbol" || prop === "cssText") return Reflect.set(target, prop, val, receiver);
                var k = camelToKebab(prop);
                var vs = val == null ? "" : String(val).trim();
                if (vs === "") target.removeProperty(k);
                else target.setProperty(k, vs);
                return true;
            }
        });
    }

    function _makeCssRuleList(arr) {
        arr.item = function(i) { return this[i] || null; };
        return arr;
    }

    function _stripCssComments(s) {
        return String(s || "").replace(/\/\*[\s\S]*?\*\//g, "");
    }

    function _parseCssRules(cssText, parentSheet, parentRule) {
        var rules = _makeCssRuleList([]);
        var src = String(cssText || "");
        var len = src.length;
        var i = 0;
        function skipWsAndComments() {
            while (i < len) {
                var ch = src[i];
                if (ch === " " || ch === "\t" || ch === "\n" || ch === "\r" || ch === "\f") {
                    i++;
                } else if (ch === "/" && i + 1 < len && src[i + 1] === "*") {
                    var endC = src.indexOf("*/", i + 2);
                    i = endC === -1 ? len : endC + 2;
                } else {
                    break;
                }
            }
        }
        while (i < len) {
            skipWsAndComments();
            if (i >= len) break;
            var ruleStart = i;
            var braceOpen = -1;
            var stmtEnd = -1;
            var quote = "";
            while (i < len) {
                var ch = src[i];
                if (quote) {
                    if (ch === "\\" && i + 1 < len) { i += 2; continue; }
                    if (ch === quote) quote = "";
                    i++;
                    continue;
                }
                if (ch === "/" && i + 1 < len && src[i + 1] === "*") {
                    var endC2 = src.indexOf("*/", i + 2);
                    i = endC2 === -1 ? len : endC2 + 2;
                    continue;
                }
                if (ch === '"' || ch === "'") { quote = ch; i++; continue; }
                if (ch === "{") { braceOpen = i; i++; break; }
                if (ch === ";") { stmtEnd = i; i++; break; }
                i++;
            }
            if (stmtEnd !== -1) {
                var stmt = src.slice(ruleStart, stmtEnd + 1).trim();
                if (stmt) {
                    var sr;
                    if (/^@import\b/i.test(stmt)) {
                        sr = Object.create(g.CSSImportRule.prototype);
                        sr.type = 3;
                    } else {
                        sr = Object.create(g.CSSRule.prototype);
                        sr.type = 0;
                    }
                    sr.cssText = stmt;
                    sr.parentStyleSheet = parentSheet || null;
                    sr.parentRule = parentRule || null;
                    rules.push(sr);
                }
                continue;
            }
            if (braceOpen === -1) break;
            var depth = 1;
            quote = "";
            var braceClose = len;
            while (i < len && depth > 0) {
                var c2 = src[i];
                if (quote) {
                    if (c2 === "\\" && i + 1 < len) { i += 2; continue; }
                    if (c2 === quote) quote = "";
                    i++;
                    continue;
                }
                if (c2 === "/" && i + 1 < len && src[i + 1] === "*") {
                    var endC3 = src.indexOf("*/", i + 2);
                    i = endC3 === -1 ? len : endC3 + 2;
                    continue;
                }
                if (c2 === '"' || c2 === "'") { quote = c2; i++; continue; }
                if (c2 === "{") depth++;
                else if (c2 === "}") {
                    depth--;
                    if (depth === 0) { braceClose = i; i++; break; }
                }
                i++;
            }
            var prelude = _stripCssComments(src.slice(ruleStart, braceOpen)).trim();
            var body = src.slice(braceOpen + 1, braceClose);
            var fullText = src.slice(ruleStart, Math.min(braceClose + 1, len)).trim();
            if (!prelude) continue;
            var ruleObj;
            if (prelude[0] === "@") {
                if (/^@media\b/i.test(prelude)) {
                    ruleObj = Object.create(g.CSSMediaRule.prototype);
                    ruleObj.type = 4;
                    var cond = prelude.replace(/^@media\b/i, "").trim();
                    ruleObj.conditionText = cond;
                    ruleObj.media = {
                        mediaText: cond,
                        length: cond ? 1 : 0,
                        0: cond,
                        item: function(idx) { return idx === 0 ? cond : null; },
                        toString: function() { return cond; }
                    };
                    ruleObj.cssRules = _parseCssRules(body, parentSheet, ruleObj);
                    ruleObj.insertRule = function(r, idx) {
                        var parsed = _parseCssRules(String(r), parentSheet, ruleObj);
                        var k = typeof idx === "number" ? idx : 0;
                        if (parsed.length) ruleObj.cssRules.splice(k, 0, parsed[0]);
                        return k;
                    };
                    ruleObj.deleteRule = function(idx) { ruleObj.cssRules.splice(idx, 1); };
                } else if (/^@supports\b/i.test(prelude)) {
                    ruleObj = Object.create(g.CSSSupportsRule.prototype);
                    ruleObj.type = 12;
                    ruleObj.conditionText = prelude.replace(/^@supports\b/i, "").trim();
                    ruleObj.cssRules = _parseCssRules(body, parentSheet, ruleObj);
                } else if (/^@font-face\b/i.test(prelude)) {
                    ruleObj = Object.create(g.CSSFontFaceRule.prototype);
                    ruleObj.type = 5;
                    ruleObj.style = _makeCssRuleStyle(body);
                } else if (/^@(?:-webkit-|-moz-)?keyframes\b/i.test(prelude)) {
                    ruleObj = Object.create(g.CSSKeyframesRule.prototype);
                    ruleObj.type = 7;
                    ruleObj.name = prelude.replace(/^@(?:-webkit-|-moz-)?keyframes\b/i, "").trim();
                    ruleObj.cssRules = _parseCssRules(body, parentSheet, ruleObj);
                } else if (/^@page\b/i.test(prelude)) {
                    ruleObj = Object.create(g.CSSPageRule.prototype);
                    ruleObj.type = 6;
                    ruleObj.selectorText = prelude.replace(/^@page\b/i, "").trim();
                    ruleObj.style = _makeCssRuleStyle(body);
                } else {
                    ruleObj = Object.create(g.CSSGroupingRule.prototype);
                    ruleObj.type = 0;
                    ruleObj.cssRules = _parseCssRules(body, parentSheet, ruleObj);
                }
            } else {
                ruleObj = Object.create(g.CSSStyleRule.prototype);
                ruleObj.type = 1;
                ruleObj.selectorText = prelude;
                (function(obj, bText) {
                    var cachedStyle = null;
                    Object.defineProperty(obj, "style", {
                        enumerable: true,
                        configurable: true,
                        get: function() {
                            if (!cachedStyle) cachedStyle = _makeCssRuleStyle(bText);
                            return cachedStyle;
                        }
                    });
                })(ruleObj, body);
            }
            ruleObj.cssText = fullText;
            ruleObj.parentStyleSheet = parentSheet || null;
            ruleObj.parentRule = parentRule || null;
            rules.push(ruleObj);
        }
        return rules;
    }

    g.CSSStyleSheet = g.CSSStyleSheet || function() {
        this._cssRules = null;
        this._pendingText = null;
        this.ownerNode = null;
        this.href = null;
        this.disabled = false;
        this.type = "text/css";
        var self = this;
        function ensureRules() {
            if (self._cssRules === null) {
                if (self._pendingText !== null) {
                    var txt = self._pendingText;
                    self._pendingText = null;
                    self._cssRules = _parseCssRules(txt, self, null);
                } else {
                    self._cssRules = _makeCssRuleList([]);
                }
            }
            return self._cssRules;
        }
        Object.defineProperty(this, "cssRules", {
            configurable: true,
            get: function() { return ensureRules(); },
            set: function(v) { this._pendingText = null; this._cssRules = v; }
        });
        Object.defineProperty(this, "rules", {
            configurable: true,
            get: function() { return ensureRules(); }
        });
        function syncOwner() {
            if (self.ownerNode && self.ownerNode.tagName === "STYLE") {
                var list = ensureRules();
                self.ownerNode.textContent = list.map(function(r) { return r.cssText || ""; }).join("\n");
            }
        }
        this._initFromText = function(txt) {
            this._cssRules = null;
            this._pendingText = String(txt || "");
        };
        this.insertRule = function(rule, idx) {
            var list = ensureRules();
            var i = typeof idx === "number" ? Math.max(0, Math.min(idx, list.length)) : 0;
            var raw = String(rule || "");
            var parsed = _parseCssRules(raw, this, null);
            var item = parsed.length > 0 ? parsed[0] : (function() {
                var r = Object.create(g.CSSStyleRule.prototype);
                r.type = 1;
                r.selectorText = raw.split("{")[0].trim();
                r.cssText = raw;
                r.style = _makeCssRuleStyle("");
                r.parentStyleSheet = self;
                r.parentRule = null;
                return r;
            })();
            list.splice(i, 0, item);
            syncOwner();
            return i;
        };
        this.deleteRule = function(idx) {
            var list = ensureRules();
            if (idx >= 0 && idx < list.length) {
                list.splice(idx, 1);
                syncOwner();
            }
        };
        this.addRule = function(sel, style, idx) {
            var list = ensureRules();
            var i = typeof idx === "number" ? idx : list.length;
            this.insertRule(String(sel || "") + "{" + String(style || "") + "}", i);
            return -1;
        };
        this.removeRule = function(idx) { this.deleteRule(idx || 0); };
        this.replaceSync = function(txt) {
            this._pendingText = null;
            this._cssRules = _parseCssRules(String(txt || ""), this, null);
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
            var doc = Object.create(HTMLDocument.prototype);
            doc.__nodeType = 9;
            doc.__nodeName = "#document";
            doc.documentElement = container;
            doc.body = container.querySelector("body") || container;
            doc.head = container.querySelector("head") || container;
            doc.querySelector = function(s) { return container.querySelector(s); };
            doc.querySelectorAll = function(s) { return container.querySelectorAll(s); };
            doc.getElementById = function(id) { return container.getElementById(id); };
            doc.getElementsByTagName = function(t) { return container.querySelectorAll(String(t)); };
            doc.getElementsByClassName = function(c) { return container.getElementsByClassName(c); };
            doc.createElement = function(t) { return g.document.createElement(t); };
            doc.createElementNS = function(ns, t) { return g.document.createElementNS(ns, t); };
            doc.createTextNode = function(t) { return g.document.createTextNode(t); };
            doc.createComment = function(t) { return g.document.createComment(t); };
            doc.createDocumentFragment = function() { return g.document.createDocumentFragment(); };
            doc.adoptNode = function(n) { return n; };
            doc.importNode = function(n, deep) { return g.document.importNode(n, deep); };
            return doc;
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
    (function installCssAndWorkerApis() {
        var _knownCssProps = {
            "display": true, "position": true, "top": true, "right": true, "bottom": true, "left": true,
            "inset": true, "inset-block": true, "inset-inline": true, "z-index": true, "float": true, "clear": true,
            "box-sizing": true, "width": true, "height": true, "min-width": true, "min-height": true,
            "max-width": true, "max-height": true, "aspect-ratio": true, "margin": true, "margin-top": true,
            "margin-right": true, "margin-bottom": true, "margin-left": true, "margin-inline": true, "margin-block": true,
            "padding": true, "padding-top": true, "padding-right": true, "padding-bottom": true, "padding-left": true,
            "padding-inline": true, "padding-block": true, "overflow": true, "overflow-x": true, "overflow-y": true,
            "flex": true, "flex-direction": true, "flex-wrap": true, "flex-flow": true, "flex-grow": true,
            "flex-shrink": true, "flex-basis": true, "order": true, "grid": true, "grid-template": true,
            "grid-template-columns": true, "grid-template-rows": true, "grid-template-areas": true,
            "grid-auto-columns": true, "grid-auto-rows": true, "grid-auto-flow": true, "grid-column": true,
            "grid-row": true, "grid-area": true, "gap": true, "row-gap": true, "column-gap": true, "grid-gap": true,
            "align-items": true, "align-content": true, "align-self": true, "justify-content": true,
            "justify-items": true, "justify-self": true, "place-items": true, "place-content": true, "place-self": true,
            "color": true, "background": true, "background-color": true, "background-image": true,
            "background-size": true, "background-position": true, "background-repeat": true, "background-clip": true,
            "background-origin": true, "background-attachment": true, "opacity": true, "visibility": true,
            "border": true, "border-top": true, "border-right": true, "border-bottom": true, "border-left": true,
            "border-width": true, "border-style": true, "border-color": true, "border-radius": true,
            "border-collapse": true, "border-spacing": true, "outline": true, "outline-offset": true,
            "box-shadow": true, "text-shadow": true, "transform": true, "transform-origin": true,
            "transition": true, "animation": true, "filter": true, "backdrop-filter": true, "-webkit-backdrop-filter": true,
            "clip-path": true, "mask": true, "mask-image": true, "-webkit-mask-image": true, "object-fit": true,
            "object-position": true, "font": true, "font-family": true, "font-size": true, "font-weight": true,
            "font-style": true, "font-variant": true, "line-height": true, "letter-spacing": true, "word-spacing": true,
            "text-align": true, "text-decoration": true, "text-transform": true, "text-overflow": true,
            "white-space": true, "word-break": true, "overflow-wrap": true, "word-wrap": true, "vertical-align": true,
            "list-style": true, "list-style-type": true, "cursor": true, "pointer-events": true, "user-select": true,
            "-webkit-user-select": true, "appearance": true, "-webkit-appearance": true, "contain": true,
            "isolation": true, "mix-blend-mode": true, "scroll-behavior": true, "overscroll-behavior": true,
            "color-scheme": true, "accent-color": true, "content": true, "fill": true, "stroke": true,
            "touch-action": true, "will-change": true, "-webkit-line-clamp": true, "-webkit-box-orient": true,
            "container-type": true, "container-name": true, "scroll-snap-type": true, "scroll-snap-align": true
        };
        var _validDisplays = {
            "block": true, "inline": true, "inline-block": true, "flex": true, "inline-flex": true,
            "grid": true, "inline-grid": true, "table": true, "inline-table": true, "table-row": true,
            "table-cell": true, "table-row-group": true, "table-header-group": true, "table-footer-group": true,
            "contents": true, "flow-root": true, "none": true, "list-item": true, "-webkit-box": true, "-webkit-flex": true
        };
        var _validPositions = {
            "static": true, "relative": true, "absolute": true, "fixed": true, "sticky": true, "-webkit-sticky": true
        };
        function supportsDecl(prop, val) {
            if (typeof prop !== "string" || typeof val !== "string") return false;
            var p = prop.trim().toLowerCase();
            var v = val.trim();
            if (!p || !v || /!important\s*$/i.test(v)) return false;
            if (p.indexOf("--") === 0) return true;
            if (!_knownCssProps[p]) return false;
            var lv = v.toLowerCase();
            if (lv === "initial" || lv === "inherit" || lv === "unset" || lv === "revert" || lv.indexOf("var(") !== -1) return true;
            if (p === "display") return !!_validDisplays[lv];
            if (p === "position") return !!_validPositions[lv];
            if (p === "object-fit") return /^(fill|contain|cover|none|scale-down)$/.test(lv);
            if (p === "overflow" || p === "overflow-x" || p === "overflow-y") return /^(visible|hidden|clip|scroll|auto|overlay)(\s+(visible|hidden|clip|scroll|auto|overlay))?$/.test(lv);
            return true;
        }
        function evalSupportsCond(raw) {
            var s = String(raw || "").trim();
            while (s.length >= 2 && s[0] === "(" && s[s.length - 1] === ")") {
                var depth = 0, wrapsAll = true;
                for (var i = 0; i < s.length - 1; i++) {
                    if (s[i] === "(") depth++;
                    else if (s[i] === ")") depth--;
                    if (depth === 0) { wrapsAll = false; break; }
                }
                if (!wrapsAll) break;
                s = s.slice(1, -1).trim();
            }
            if (!s) return false;
            if (/^not\s*\(/i.test(s)) return !evalSupportsCond(s.slice(3).trim());
            // Split top-level ` or ` / ` and ` combinators
            function splitTopLevel(expr, kw) {
                var parts = [], depth = 0, start = 0, lower = expr.toLowerCase();
                for (var i = 0; i < expr.length; i++) {
                    var ch = expr[i];
                    if (ch === "(") depth++;
                    else if (ch === ")") depth = Math.max(0, depth - 1);
                    else if (depth === 0 && lower.slice(i, i + kw.length) === kw) {
                        parts.push(expr.slice(start, i));
                        start = i + kw.length;
                        i += kw.length - 1;
                    }
                }
                if (parts.length) { parts.push(expr.slice(start)); return parts; }
                return null;
            }
            var orParts = splitTopLevel(s, " or ");
            if (orParts) return orParts.some(evalSupportsCond);
            var andParts = splitTopLevel(s, " and ");
            if (andParts) return andParts.every(evalSupportsCond);
            if (/^selector\s*\(/i.test(s)) {
                var innerSel = s.replace(/^selector\s*\(/i, "").replace(/\)\s*$/, "").trim();
                return innerSel.length > 0 && innerSel.indexOf(":unknown") === -1;
            }
            var colon = s.indexOf(":");
            if (colon <= 0) return false;
            return supportsDecl(s.slice(0, colon), s.slice(colon + 1));
        }
        g.CSS = g.CSS || {};
        g.CSS.supports = function(a, b) {
            if (arguments.length >= 2) return supportsDecl(String(a), String(b));
            if (arguments.length === 1) return evalSupportsCond(String(a));
            return false;
        };
        g.CSS.escape = g.CSS.escape || function(s) { return String(s).replace(/([^\w-])/g, "\\$1"); };

        if (typeof g.Worker !== "function") {
            g.Worker = function Worker(_scriptURL, _options) {
                this.onmessage = null;
                this.onmessageerror = null;
                this.onerror = null;
                this._terminated = false;
            };
            g.Worker.prototype = Object.create(EventTarget.prototype);
            g.Worker.prototype.constructor = g.Worker;
            g.Worker.prototype.postMessage = function() {};
            g.Worker.prototype.terminate = function() { this._terminated = true; };
        }
        if (typeof g.SharedWorker !== "function") {
            g.SharedWorker = function SharedWorker(_scriptURL, _options) {
                var port = Object.create(EventTarget.prototype);
                port.onmessage = null;
                port.onmessageerror = null;
                port.start = function() {};
                port.close = function() {};
                port.postMessage = function() {};
                this.port = port;
                this.onerror = null;
            };
            g.SharedWorker.prototype = Object.create(EventTarget.prototype);
            g.SharedWorker.prototype.constructor = g.SharedWorker;
        }
        if (typeof g.WebAssembly === "object" && g.WebAssembly) {
            if (typeof g.WebAssembly.compileStreaming !== "function") {
                g.WebAssembly.compileStreaming = function(source) {
                    return Promise.resolve(source)
                        .then(function(res) { return res && typeof res.arrayBuffer === "function" ? res.arrayBuffer() : res; })
                        .then(function(buf) { return g.WebAssembly.compile(buf); });
                };
            }
            if (typeof g.WebAssembly.instantiateStreaming !== "function") {
                g.WebAssembly.instantiateStreaming = function(source, importObject) {
                    return Promise.resolve(source)
                        .then(function(res) { return res && typeof res.arrayBuffer === "function" ? res.arrayBuffer() : res; })
                        .then(function(buf) { return g.WebAssembly.instantiate(buf, importObject); });
                };
            }
        }

        if (typeof g.postMessage !== "function") {
            g.postMessage = function(message, _targetOrigin, transfer) {
                var origin = (g.location && g.location.origin) ? g.location.origin : "";
                var ports = Array.isArray(transfer) ? transfer : [];
                g.queueMicrotask(function() {
                    var ev = new g.MessageEvent("message", {
                        data: message,
                        origin: origin,
                        source: g,
                        ports: ports
                    });
                    if (typeof g.dispatchEvent === "function") g.dispatchEvent(ev);
                    if (typeof g.onmessage === "function") g.onmessage(ev);
                });
            };
        }

        if (typeof g.DOMRectReadOnly !== "function") {
            g.DOMRectReadOnly = function DOMRectReadOnly(x, y, width, height) {
                this.x = Number(x) || 0;
                this.y = Number(y) || 0;
                this.width = Number(width) || 0;
                this.height = Number(height) || 0;
            };
            Object.defineProperties(g.DOMRectReadOnly.prototype, {
                top: { configurable: true, get: function() { return this.height < 0 ? this.y + this.height : this.y; } },
                right: { configurable: true, get: function() { return this.width < 0 ? this.x : this.x + this.width; } },
                bottom: { configurable: true, get: function() { return this.height < 0 ? this.y : this.y + this.height; } },
                left: { configurable: true, get: function() { return this.width < 0 ? this.x + this.width : this.x; } }
            });
            g.DOMRectReadOnly.prototype.toJSON = function() {
                return { x: this.x, y: this.y, width: this.width, height: this.height, top: this.top, right: this.right, bottom: this.bottom, left: this.left };
            };
            g.DOMRectReadOnly.fromRect = function(r) {
                r = r || {};
                return new g.DOMRectReadOnly(r.x, r.y, r.width, r.height);
            };
        }
        if (typeof g.DOMRect !== "function") {
            g.DOMRect = function DOMRect(x, y, width, height) {
                g.DOMRectReadOnly.call(this, x, y, width, height);
            };
            g.DOMRect.prototype = Object.create(g.DOMRectReadOnly.prototype);
            g.DOMRect.prototype.constructor = g.DOMRect;
            g.DOMRect.fromRect = function(r) {
                r = r || {};
                return new g.DOMRect(r.x, r.y, r.width, r.height);
            };
        }
        if (typeof g.DOMPointReadOnly !== "function") {
            g.DOMPointReadOnly = function DOMPointReadOnly(x, y, z, w) {
                this.x = x === undefined ? 0 : Number(x);
                this.y = y === undefined ? 0 : Number(y);
                this.z = z === undefined ? 0 : Number(z);
                this.w = w === undefined ? 1 : Number(w);
            };
            g.DOMPointReadOnly.fromPoint = function(p) {
                p = p || {};
                return new g.DOMPointReadOnly(p.x, p.y, p.z, p.w);
            };
        }
        if (typeof g.DOMPoint !== "function") {
            g.DOMPoint = function DOMPoint(x, y, z, w) {
                g.DOMPointReadOnly.call(this, x, y, z, w);
            };
            g.DOMPoint.prototype = Object.create(g.DOMPointReadOnly.prototype);
            g.DOMPoint.prototype.constructor = g.DOMPoint;
            g.DOMPoint.fromPoint = function(p) {
                p = p || {};
                return new g.DOMPoint(p.x, p.y, p.z, p.w);
            };
        }
        if (typeof g.DOMMatrixReadOnly !== "function") {
            g.DOMMatrixReadOnly = function DOMMatrixReadOnly() {
                this.a = 1; this.b = 0; this.c = 0; this.d = 1; this.e = 0; this.f = 0;
                this.m11 = 1; this.m12 = 0; this.m13 = 0; this.m14 = 0;
                this.m21 = 0; this.m22 = 1; this.m23 = 0; this.m24 = 0;
                this.m31 = 0; this.m32 = 0; this.m33 = 1; this.m34 = 0;
                this.m41 = 0; this.m42 = 0; this.m43 = 0; this.m44 = 1;
                this.is2D = true;
                this.isIdentity = true;
            };
            g.DOMMatrixReadOnly.fromMatrix = function() { return new g.DOMMatrixReadOnly(); };
        }
        if (typeof g.DOMMatrix !== "function") {
            g.DOMMatrix = function DOMMatrix() { g.DOMMatrixReadOnly.call(this); };
            g.DOMMatrix.prototype = Object.create(g.DOMMatrixReadOnly.prototype);
            g.DOMMatrix.prototype.constructor = g.DOMMatrix;
            g.DOMMatrix.fromMatrix = function() { return new g.DOMMatrix(); };
        }

        if (typeof g.FileList !== "function") {
            g.FileList = function FileList() {};
            g.FileList.prototype = Object.create(Array.prototype);
            g.FileList.prototype.constructor = g.FileList;
            g.FileList.prototype.item = function(i) { return i >= 0 && i < this.length ? this[i] : null; };
        }
        if (typeof g.DataTransfer !== "function") {
            g.DataTransfer = function DataTransfer() {
                this._data = Object.create(null);
                this.dropEffect = "none";
                this.effectAllowed = "uninitialized";
                this.files = makeDomList([]);
                this.items = makeDomList([]);
                this.types = [];
            };
            g.DataTransfer.prototype.getData = function(t) { return this._data[String(t)] || ""; };
            g.DataTransfer.prototype.setData = function(t, v) {
                var k = String(t);
                this._data[k] = String(v);
                if (this.types.indexOf(k) === -1) this.types.push(k);
            };
            g.DataTransfer.prototype.clearData = function(t) {
                if (t === undefined) { this._data = Object.create(null); this.types = []; }
                else { delete this._data[String(t)]; this.types = this.types.filter(function(x) { return x !== String(t); }); }
            };
        }
        if (typeof g.Attr !== "function") {
            g.Attr = function Attr() {};
            g.Attr.prototype = Object.create(Node.prototype);
            g.Attr.prototype.constructor = g.Attr;
        }

        if (typeof g.ServiceWorker !== "function") {
            g.ServiceWorker = function ServiceWorker() { this.scriptURL = ""; this.state = "redundant"; };
            g.ServiceWorker.prototype = Object.create(EventTarget.prototype);
            g.ServiceWorker.prototype.constructor = g.ServiceWorker;
            g.ServiceWorker.prototype.postMessage = function() {};
        }
        if (typeof g.ServiceWorkerRegistration !== "function") {
            g.ServiceWorkerRegistration = function ServiceWorkerRegistration() {
                this.installing = null;
                this.waiting = null;
                this.active = null;
                this.scope = (g.location && g.location.origin) ? g.location.origin + "/" : "/";
            };
            g.ServiceWorkerRegistration.prototype = Object.create(EventTarget.prototype);
            g.ServiceWorkerRegistration.prototype.constructor = g.ServiceWorkerRegistration;
            g.ServiceWorkerRegistration.prototype.update = function() { return Promise.resolve(); };
            g.ServiceWorkerRegistration.prototype.unregister = function() { return Promise.resolve(true); };
            g.ServiceWorkerRegistration.prototype.showNotification = function() { return Promise.resolve(); };
            g.ServiceWorkerRegistration.prototype.getNotifications = function() { return Promise.resolve([]); };
        }
        if (typeof g.ServiceWorkerContainer !== "function") {
            g.ServiceWorkerContainer = function ServiceWorkerContainer() {
                this.controller = null;
                this.ready = new Promise(function() {});
                this.oncontrollerchange = null;
                this.onmessage = null;
                this.onmessageerror = null;
            };
            g.ServiceWorkerContainer.prototype = Object.create(EventTarget.prototype);
            g.ServiceWorkerContainer.prototype.constructor = g.ServiceWorkerContainer;
            g.ServiceWorkerContainer.prototype.register = function() {
                return Promise.resolve(new g.ServiceWorkerRegistration());
            };
            g.ServiceWorkerContainer.prototype.getRegistration = function() { return Promise.resolve(undefined); };
            g.ServiceWorkerContainer.prototype.getRegistrations = function() { return Promise.resolve([]); };
            g.ServiceWorkerContainer.prototype.startMessages = function() {};
        }
        if (g.navigator && !g.navigator.serviceWorker) {
            g.navigator.serviceWorker = new g.ServiceWorkerContainer();
        }
    })();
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
    const _htmlTagProto = {
        template: g.HTMLTemplateElement.prototype,
        img: g.HTMLImageElement.prototype,
        script: g.HTMLScriptElement.prototype,
        link: g.HTMLLinkElement.prototype,
        style: g.HTMLStyleElement.prototype,
        canvas: g.HTMLCanvasElement.prototype,
        video: g.HTMLVideoElement.prototype,
        audio: g.HTMLAudioElement.prototype,
        input: g.HTMLInputElement.prototype,
        form: g.HTMLFormElement.prototype,
        a: g.HTMLAnchorElement.prototype,
        button: g.HTMLButtonElement.prototype,
        div: g.HTMLDivElement.prototype,
        span: g.HTMLSpanElement.prototype,
        iframe: g.HTMLIFrameElement.prototype,
        slot: g.HTMLSlotElement.prototype,
        meta: g.HTMLMetaElement.prototype,
        body: g.HTMLBodyElement.prototype,
        html: g.HTMLHtmlElement.prototype,
        head: g.HTMLHeadElement.prototype,
        title: g.HTMLTitleElement.prototype,
        h1: g.HTMLHeadingElement.prototype,
        h2: g.HTMLHeadingElement.prototype,
        h3: g.HTMLHeadingElement.prototype,
        h4: g.HTMLHeadingElement.prototype,
        h5: g.HTMLHeadingElement.prototype,
        h6: g.HTMLHeadingElement.prototype,
        p: g.HTMLParagraphElement.prototype,
        pre: g.HTMLPreElement.prototype,
        ul: g.HTMLUListElement.prototype,
        ol: g.HTMLOListElement.prototype,
        li: g.HTMLLIElement.prototype,
        dl: g.HTMLDListElement.prototype,
        table: g.HTMLTableElement.prototype,
        tr: g.HTMLTableRowElement.prototype,
        td: g.HTMLTableCellElement.prototype,
        th: g.HTMLTableCellElement.prototype,
        thead: g.HTMLTableSectionElement.prototype,
        tbody: g.HTMLTableSectionElement.prototype,
        tfoot: g.HTMLTableSectionElement.prototype,
        select: g.HTMLSelectElement.prototype,
        option: g.HTMLOptionElement.prototype,
        textarea: g.HTMLTextAreaElement.prototype,
        label: g.HTMLLabelElement.prototype,
        fieldset: g.HTMLFieldSetElement.prototype,
        legend: g.HTMLLegendElement.prototype,
        source: g.HTMLSourceElement.prototype,
        track: g.HTMLTrackElement.prototype,
        picture: g.HTMLPictureElement.prototype,
        object: g.HTMLObjectElement.prototype,
        embed: g.HTMLEmbedElement.prototype,
        details: g.HTMLDetailsElement.prototype,
        dialog: g.HTMLDialogElement.prototype,
        time: g.HTMLTimeElement.prototype,
        data: g.HTMLDataElement.prototype,
        blockquote: g.HTMLQuoteElement.prototype,
        q: g.HTMLQuoteElement.prototype,
        ins: g.HTMLModElement.prototype,
        del: g.HTMLModElement.prototype,
        br: g.HTMLBRElement.prototype,
        hr: g.HTMLHRElement.prototype
    };
    const _svgTagProto = {
        svg: g.SVGSVGElement.prototype,
        path: g.SVGPathElement.prototype,
        g: g.SVGGElement.prototype,
        text: g.SVGTextElement.prototype,
        circle: g.SVGCircleElement.prototype,
        rect: g.SVGRectElement.prototype,
        line: g.SVGLineElement.prototype,
        polygon: g.SVGPolygonElement.prototype,
        polyline: g.SVGPolylineElement.prototype,
        use: g.SVGUseElement.prototype,
        defs: g.SVGDefsElement.prototype
    };
    function wrapNode(id) {
        if (id < 0) return null;
        if (id === 0 && g.document) return g.document;
        if (!g.__borgor_elements[id]) {
            var el = new BorgorElement(id);
            var info = nodeInfo(id);
            el.__nodeType = info.nodeType;
            el.__nodeName = info.nodeName;
            el.__tagName = info.tagName || "";
            el.__localName = el.__tagName.toLowerCase();
            if (info.nodeType === 3) Object.setPrototypeOf(el, Text.prototype);
            else if (info.nodeType === 8) Object.setPrototypeOf(el, Comment.prototype);
            else if (info.tagName === "SHADOW-ROOT") Object.setPrototypeOf(el, ShadowRoot.prototype);
            else if (info.tagName === "BORGOR-FRAGMENT") {
                el.__isFragment = true;
                el.__nodeType = 11;
                el.__nodeName = "#document-fragment";
                Object.setPrototypeOf(el, DocumentFragment.prototype);
            } else if (_svgTags[el.__localName]) {
                Object.setPrototypeOf(el, _svgTagProto[el.__localName] || SVGElement.prototype);
            } else if (_htmlTagProto[el.__localName]) {
                Object.setPrototypeOf(el, _htmlTagProto[el.__localName]);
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

    g.FontFace = g.FontFace || function(family, source, descriptors) {
        this.family = String(family || "");
        this.source = source;
        this.style = (descriptors && descriptors.style) || "normal";
        this.weight = (descriptors && descriptors.weight) || "normal";
        this.stretch = (descriptors && descriptors.stretch) || "normal";
        this.status = "loaded";
        this.loaded = Promise.resolve(this);
        this.load = function() { return Promise.resolve(this); };
    };
    g.document = Object.create(HTMLDocument.prototype);
    g.document.__nodeType = 9;
    g.document.__nodeName = "#document";
    g.__borgor_elements[0] = g.document;
    Object.assign(g.document, {
        readyState: "interactive",
        compatMode: "CSS1Compat",
        visibilityState: "visible",
        hidden: false,
        cookie: "",
        currentScript: null,
        adoptedStyleSheets: [],
        contains: function(other) {
            return other === g.document || !!(other && other.isConnected);
        },
        fonts: (function() {
            var set = [];
            var ffs = {
                status: "loaded",
                get size() { return set.length; },
                ready: Promise.resolve(),
                load: function() { return Promise.resolve([]); },
                check: function() { return true; },
                add: function(ff) { if (ff && set.indexOf(ff) === -1) set.push(ff); return ffs; },
                delete: function(ff) { var i = set.indexOf(ff); if (i >= 0) { set.splice(i, 1); return true; } return false; },
                clear: function() { set.length = 0; },
                has: function(ff) { return set.indexOf(ff) !== -1; },
                forEach: function(fn, thisArg) { set.forEach(fn, thisArg); },
                values: function() { return set[Symbol.iterator](); },
                keys: function() { return set[Symbol.iterator](); },
                entries: function() { return set.map(function(f) { return [f, f]; })[Symbol.iterator](); },
                addEventListener: function() {},
                removeEventListener: function() {},
                dispatchEvent: function() { return true; }
            };
            ffs[Symbol.iterator] = function() { return set[Symbol.iterator](); };
            ffs.ready = Promise.resolve(ffs);
            return ffs;
        })(),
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
            return makeDomList(__borgor_query_all(String(sel)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); }));
        },
        getElementsByTagName: function(tag) {
            return makeDomList(__borgor_query_all(String(tag)).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); }));
        },
        getElementsByClassName: function(cls) {
            return makeDomList(__borgor_query_all("." + String(cls).trim().replace(/\s+/g, ".")).split(",").filter(Boolean).map(function(n) { return wrapNode(Number(n)); }));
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
        importNode: function(n, deep) {
            if (!n || !n.cloneNode) return n;
            var cloned = n.cloneNode(deep);
            if (_hasCustomElements && cloned) upgradeSubtree(cloned);
            return cloned;
        }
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
    g.HTMLAllCollection = g.HTMLAllCollection || function HTMLAllCollection() {};
    g.HTMLAllCollection.prototype.item = function(i) {
        var all = g.document ? g.document.querySelectorAll("*") : [];
        return (typeof i === "number" && i >= 0 && i < all.length) ? all[i] : null;
    };
    g.HTMLAllCollection.prototype.namedItem = function(name) {
        return g.document ? (g.document.getElementById(name) || g.document.querySelector("[name=\"" + String(name).replace(/"/g, "\\\"") + "\"]")) : null;
    };
    Object.defineProperty(g.HTMLAllCollection.prototype, "length", {
        configurable: true,
        get: function() { return g.document ? g.document.querySelectorAll("*").length : 0; }
    });
    var _docAll = typeof __borgor_create_html_all === "function" ? __borgor_create_html_all() : Object.create(null);
    if (_docAll !== undefined && _docAll !== null) {
        try {
            Object.setPrototypeOf(_docAll, g.HTMLAllCollection.prototype);
        } catch (_e) {}
    }

    Object.defineProperties(g.document, {
        all: { configurable: true, get: function() { return _docAll; } },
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
        styleSheets: {
            configurable: true,
            get: function() {
                var nodes = g.document.querySelectorAll("style, link[rel=stylesheet]");
                var sheets = [];
                for (var i = 0; i < nodes.length; i++) {
                    if (nodes[i] && nodes[i].sheet) sheets.push(nodes[i].sheet);
                }
                return makeDomList(sheets);
            }
        },
        children: { configurable: true, get: function() { var h = wrapNode(__borgor_query("html")); return makeDomList(h ? [h] : []); } },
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

    g.__borgor_set_current_script = function(id) {
        g.document.currentScript = typeof id === "number" ? wrapNode(id) : null;
    };
    g.__borgor_modules = Object.create(null);
})(globalThis);
