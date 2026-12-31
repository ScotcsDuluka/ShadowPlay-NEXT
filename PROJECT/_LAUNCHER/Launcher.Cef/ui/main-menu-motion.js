/* Visual source: shadowplay-next/public/Page/Main-Menu/index.html,
   original floating green network particles and custom cursor.
   Launcher adaptation: ES5 syntax, one visibility-aware animation loop,
   no intro/countdown or page entrance animation, no external assets. */
(function () {
  'use strict';
  // Desktop Launcher uses a static workspace; keep OS pointer responsive.
  if (document.body.classList.contains('quick-mode')) return;
  var canvas = document.getElementById('particles-canvas');
  var cursor = document.getElementById('cursor');
  var dot = document.getElementById('cursorDot');
  var motionQuery = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)');
  var fineQuery = window.matchMedia && window.matchMedia('(hover: hover) and (pointer: fine)');
  var ctx = canvas && canvas.getContext('2d');
  var points = [], width = 0, height = 0, last = 0, frame = 0;
  var mx = 0, my = 0, cx = 0, cy = 0, pointerInside = false;

  function reduced() { return motionQuery && motionQuery.matches; }
  function cursorEnabled() { return cursor && dot && fineQuery && fineQuery.matches && !reduced(); }
  function releaseCursor() {
    pointerInside = false;
    document.body.classList.remove('custom-cursor-active');
    if (cursor) { cursor.style.visibility = 'hidden'; cursor.classList.remove('hover'); }
    if (dot) dot.style.visibility = 'hidden';
  }
  function resize() {
    if (!ctx) return;
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    width = window.innerWidth;
    height = window.innerHeight;
    canvas.width = Math.ceil(width * dpr);
    canvas.height = Math.ceil(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    points = [];
    var n = width < 768 ? 20 : 46;
    for (var i = 0; i < n; i++) {
      points.push({
        x: Math.random() * width, y: Math.random() * height,
        vx: (Math.random() - .5) * .65, vy: (Math.random() - .5) * .65,
        r: .9 + Math.random() * .6, a: .3 + Math.random() * .55
      });
    }
  }
  function drawParticles(t) {
    if (!ctx || t - last < 32) return;
    last = t;
    ctx.clearRect(0, 0, width, height);
    for (var i = 0; i < points.length; i++) {
      var p = points[i];
      p.x += p.vx; p.y += p.vy;
      if (p.x < 0 || p.x > width) p.vx *= -1;
      if (p.y < 0 || p.y > height) p.vy *= -1;
      ctx.fillStyle = 'rgba(118,185,0,' + p.a + ')';
      ctx.beginPath(); ctx.arc(p.x, p.y, p.r, 0, 2 * Math.PI); ctx.fill();
      for (var j = i + 1; j < points.length; j++) {
        var q = points[j], dx = p.x - q.x, dy = p.y - q.y, d2 = dx * dx + dy * dy;
        if (d2 < 14400) {
          ctx.strokeStyle = 'rgba(118,185,0,' + (.35 * (1 - Math.sqrt(d2) / 120)) + ')';
          ctx.lineWidth = .8;
          ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(q.x, q.y); ctx.stroke();
        }
      }
    }
  }
  function draw(t) {
    frame = 0;
    if (document.hidden || reduced()) { releaseCursor(); return; }
    if (pointerInside && cursorEnabled()) {
      cx += (mx - cx) * .17; cy += (my - cy) * .17;
      cursor.style.left = cx + 'px'; cursor.style.top = cy + 'px';
      dot.style.left = mx + 'px'; dot.style.top = my + 'px';
      cursor.style.visibility = 'visible'; dot.style.visibility = 'visible';
      // Hide the OS cursor only after both custom elements have coordinates.
      document.body.classList.add('custom-cursor-active');
    }
    drawParticles(t);
    frame = window.requestAnimationFrame(draw);
  }
  function syncMotion() {
    if (frame) window.cancelAnimationFrame(frame);
    frame = 0;
    releaseCursor();
    if (canvas) canvas.style.display = (!ctx || reduced()) ? 'none' : '';
    if (!document.hidden && !reduced() && (ctx || cursorEnabled())) {
      last = 0;
      frame = window.requestAnimationFrame(draw);
    }
  }
  document.addEventListener('pointermove', function (e) {
    if (!cursorEnabled() || document.hidden || e.clientX < 0 || e.clientY < 0 ||
        e.clientX >= window.innerWidth || e.clientY >= window.innerHeight) return;
    mx = e.clientX; my = e.clientY;
    if (!pointerInside) { cx = mx; cy = my; }
    pointerInside = true;
  }, { passive: true });
  document.documentElement.addEventListener('pointerleave', releaseCursor);
  window.addEventListener('blur', releaseCursor);
  var controls = document.querySelectorAll('a,button');
  for (var k = 0; k < controls.length; k++) {
    controls[k].addEventListener('pointerenter', function () {
      if (cursorEnabled()) cursor.classList.add('hover');
    });
    controls[k].addEventListener('pointerleave', function () {
      if (cursor) cursor.classList.remove('hover');
    });
  }
  window.addEventListener('resize', resize, { passive: true });
  document.addEventListener('visibilitychange', syncMotion);
  if (motionQuery && motionQuery.addListener) motionQuery.addListener(syncMotion);
  if (fineQuery && fineQuery.addListener) fineQuery.addListener(syncMotion);
  resize();
  syncMotion();
})();
