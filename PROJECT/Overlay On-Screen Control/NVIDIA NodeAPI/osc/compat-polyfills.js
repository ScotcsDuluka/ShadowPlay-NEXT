// compat-polyfills.js — เติม built-in ที่ CEF 73 (Chromium 73) ขาด ก่อน Angular bundle boot
// ทุกตัว guard ด้วย if เพื่อไม่ override ของจริงบน browser ใหม่ (boot test บน Edge/Chrome ก็รันไฟล์เดียวกัน)
(function () {
  'use strict';

  // structuredClone (Chromium 98) — ครอบคลุมประเภท state ที่ UI ใช้จริง
  if (typeof window.structuredClone !== 'function') {
    var deepClone = function (value) {
      if (value === null || typeof value !== 'object') return value;
      if (value instanceof Date) return new Date(value.getTime());
      if (value instanceof RegExp) return new RegExp(value.source, value.flags);
      if (value instanceof Map) {
        var m = new Map();
        value.forEach(function (v, k) { m.set(k, deepClone(v)); });
        return m;
      }
      if (value instanceof Set) {
        var s = new Set();
        value.forEach(function (v) { s.add(deepClone(v)); });
        return s;
      }
      if (ArrayBuffer.isView(value)) return new value.constructor(value);
      if (value instanceof Array) {
        var a = new Array(value.length);
        for (var i = 0; i < value.length; i++) a[i] = deepClone(value[i]);
        return a;
      }
      var out = {};
      for (var key in value) {
        if (Object.prototype.hasOwnProperty.call(value, key)) out[key] = deepClone(value[key]);
      }
      return out;
    };
    window.structuredClone = function (value) { return deepClone(value); };
  }

  // Array.prototype.at / String.prototype.at (Chromium 92 — relative indexing methods)
  function installAt(ctor) {
    if (typeof ctor.prototype.at === 'function') return;
    Object.defineProperty(ctor.prototype, 'at', {
      writable: true,
      configurable: true,
      enumerable: false,
      value: function at(n) {
        n = Math.trunc(n) || 0;
        if (n < 0) n += this.length;
        if (n < 0 || n >= this.length) return undefined;
        return this[n];
      }
    });
  }
  installAt(Array);
  installAt(String);

  // Array.prototype.findLast / findLastIndex (Chromium 97)
  if (!Array.prototype.findLastIndex) {
    Object.defineProperty(Array.prototype, 'findLastIndex', {
      writable: true,
      configurable: true,
      enumerable: false,
      value: function findLastIndex(callback) {
        var thisArg = arguments.length > 1 ? arguments[1] : undefined;
        for (var i = this.length - 1; i >= 0; i--) {
          if (callback.call(thisArg, this[i], i, this)) return i;
        }
        return -1;
      }
    });
  }
  if (!Array.prototype.findLast) {
    Object.defineProperty(Array.prototype, 'findLast', {
      writable: true,
      configurable: true,
      enumerable: false,
      value: function findLast(callback) {
        var thisArg = arguments.length > 1 ? arguments[1] : undefined;
        for (var i = this.length - 1; i >= 0; i--) {
          if (callback.call(thisArg, this[i], i, this)) return this[i];
        }
        return undefined;
      }
    });
  }

  // Object.hasOwn (Chromium 93)
  if (!Object.hasOwn) {
    Object.defineProperty(Object, 'hasOwn', {
      writable: true,
      configurable: true,
      enumerable: false,
      value: function hasOwn(object, property) {
        return Object.prototype.hasOwnProperty.call(Object(object), property);
      }
    });
  }

  // crypto.randomUUID (Chromium 92)
  if (window.crypto && !window.crypto.randomUUID) {
    window.crypto.randomUUID = function () {
      var b = window.crypto.getRandomValues(new Uint8Array(16));
      b[6] = (b[6] & 0x0f) | 0x40;
      b[8] = (b[8] & 0x3f) | 0x80;
      var h = [];
      for (var i = 0; i < 16; i++) h.push((b[i] + 0x100).toString(16).slice(1));
      return h.slice(0, 4).join('') + '-' + h.slice(4, 6).join('') + '-' +
        h.slice(6, 8).join('') + '-' + h.slice(8, 10).join('') + '-' + h.slice(10).join('');
    };
  }

  // Promise.allSettled (Chromium 76) / Promise.any (Chromium 85)
  if (typeof Promise.allSettled !== 'function') {
    Promise.allSettled = function (iterable) {
      return Promise.all(Array.from(iterable).map(function (p) {
        return Promise.resolve(p).then(
          function (v) { return { status: 'fulfilled', value: v }; },
          function (e) { return { status: 'rejected', reason: e }; });
      }));
    };
  }
  if (typeof Promise.any !== 'function') {
    Promise.any = function (iterable) {
      var list = Array.from(iterable);
      return new Promise(function (resolve, reject) {
        var pending = list.length;
        var errors = new Array(list.length);
        if (!pending) { reject(new AggregateError([], 'All promises were rejected')); return; }
        list.forEach(function (p, i) {
          Promise.resolve(p).then(resolve, function (e) {
            errors[i] = e;
            pending--;
            if (!pending) reject(new AggregateError(errors, 'All promises were rejected'));
          });
        });
      });
    };
  }
  if (typeof AggregateError !== 'function') {
    window.AggregateError = function (errors, message) {
      var e = new Error(message);
      e.name = 'AggregateError';
      e.errors = errors || [];
      return e;
    };
  }

  // String.prototype.replaceAll (Chromium 85)
  if (!String.prototype.replaceAll) {
    Object.defineProperty(String.prototype, 'replaceAll', {
      writable: true,
      configurable: true,
      enumerable: false,
      value: function replaceAll(search, replacement) {
        var s = String(this);
        if (search instanceof RegExp) {
          if (!search.global) {
            throw new TypeError('String.prototype.replaceAll called with a non-global RegExp argument');
          }
          return s.replace(search, replacement);
        }
        var target = String(search);
        var out = '';
        var pos = 0;
        var idx;
        while ((idx = s.indexOf(target, pos)) !== -1) {
          out += s.slice(pos, idx);
          out += typeof replacement === 'function' ? replacement(target, idx, s) : String(replacement);
          pos = idx + target.length;
        }
        return out + s.slice(pos);
      }
    });
  }
})();
