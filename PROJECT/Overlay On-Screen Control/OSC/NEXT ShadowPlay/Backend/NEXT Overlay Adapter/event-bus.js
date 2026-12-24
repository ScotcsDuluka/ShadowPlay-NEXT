'use strict';
// คิวเหตุการณ์ของช่อง push (persistent IPC) — หน้า UI มา long-poll ที่ /__crimson/events?since=N
module.exports = function createEventBus(limit) {
    const max = limit || 500;
    const events = [];
    const waiters = [];
    let seq = 0;

    function collect(since) {
        return events.filter(event => event.id > since);
    }

    // ตอบ long-poll ที่รอเหตุการณ์หลัง seq ปัจจุบัน (ห้ามตอบซ้ำ — เคยทำให้ server crash)
    function wake() {
        while (waiters.length && waiters[0].since < seq) {
            const waiter = waiters.shift();
            clearTimeout(waiter.timer);
            waiter.resolve();
        }
    }

    function push(module, method, payload) {
        seq += 1;
        events.push({id: seq, module: module, method: method,
            text: typeof payload === 'string' ? payload : JSON.stringify(payload === undefined ? null : payload)});
        if (events.length > max) events.splice(0, events.length - max);
        wake();
        return seq;
    }

    // timeoutMs = 0 → ตอบทันทีด้วยเหตุการณ์ที่มีอยู่
    function poll(since, timeoutMs) {
        const asked = Number(since) || 0;
        const reset = asked > seq;
        const from = reset ? 0 : asked;
        const ready = collect(from);
        if (ready.length || !(timeoutMs > 0)) return Promise.resolve({events: ready, reset: reset});
        return new Promise(resolve => {
            const done = () => resolve({events: collect(from), reset: reset});
            const waiter = {since: seq, resolve: done};
            waiters.push(waiter);
            waiter.timer = setTimeout(() => {
                const index = waiters.indexOf(waiter);
                if (index < 0) return;
                waiters.splice(index, 1);
                done();
            }, timeoutMs);
        });
    }

    function close() {
        const pending = waiters.splice(0, waiters.length);
        pending.forEach(waiter => {
            clearTimeout(waiter.timer);
            waiter.resolve();
        });
    }

    return {push: push, poll: poll, close: close, get seq() { return seq; }};
};
