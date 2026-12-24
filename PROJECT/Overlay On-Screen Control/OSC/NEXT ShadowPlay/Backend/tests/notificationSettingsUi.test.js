'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync(
  path.join(__dirname, '..', 'osc', 'Module', 'Settings', 'Notifications', 'notification-settings.js'),
  'utf8'
);
const styles = fs.readFileSync(
  path.join(__dirname, '..', 'osc', 'Module', 'Settings', 'Notifications', 'notifications.css'),
  'utf8'
);

function observeRoute(hash) {
  const result = { observerCalls: 0, intervalCalls: 0 };
  const window = {
    location: { hash },
    angular: {
      element() {
        return { injector() { return null; } };
      }
    },
    addEventListener() {},
    setInterval() {
      result.intervalCalls += 1;
      return 1;
    },
    clearInterval() {}
  };
  const document = { documentElement: {}, body: {} };
  function MutationObserver() {
    this.observe = function () { result.observerCalls += 1; };
    this.disconnect = function () {};
  }

  vm.runInNewContext(source, { window, document, MutationObserver });
  return result;
}

test('notification module watches the actual preferences notifications route', () => {
  assert.deepEqual(observeRoute('#/preferences/notifications'), {
    observerCalls: 1,
    intervalCalls: 0
  });
});

test('notification module continues to watch the base-prefixed notifications route', () => {
  assert.deepEqual(observeRoute('#/base/preferences/notifications'), {
    observerCalls: 1,
    intervalCalls: 0
  });
});

test('notification module watches the hashbang notifications route', () => {
  assert.deepEqual(observeRoute('#!/preferences/notifications'), {
    observerCalls: 1,
    intervalCalls: 0
  });
});

