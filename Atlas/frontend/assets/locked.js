/* Data source: the page ships its payload as <script type="application/json" id="atlas-data">.
   The site sets Content-Security-Policy script-src 'self', which blocks ALL inline scripts, so a bare
   inline `window.ATLAS_FEED = ...` assignment never executes. A JSON script block is inert (not a
   script for CSP purposes) and is read here from textContent. */
(function(){
  var el = document.getElementById('atlas-data');
  if(!el){ return; }
  var d;
  try { d = JSON.parse(el.textContent); } catch(e){ return; }
  if(d.feed != null && window.ATLAS_FEED == null){ window.ATLAS_FEED = d.feed; }
  if(d.chart != null && window.ATLAS_CHART == null){ window.ATLAS_CHART = d.chart; }
}());

(function(){
  "use strict";

  /* ---------- scroll reveals ---------- */
  var io = new IntersectionObserver(function(entries){
    entries.forEach(function(e){
      if(e.isIntersecting){ e.target.classList.add('in'); io.unobserve(e.target); }
    });
  }, {threshold:.12, rootMargin:'0px 0px -40px 0px'});
  document.querySelectorAll('.reveal').forEach(function(el){ io.observe(el); });

  /* W2.3 (2026-10-31): honour the OS reduced-motion setting. Read once at boot; every
     animation below checks it and falls back to the final state instead of animating.
     Without this the setting did nothing: measured live with reduced motion emulated,
     scrollBehavior was still 'smooth', the ticker still ran animation-name 'slide' and the
     live pill still 'pulse'. */
  var REDUCE = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  /* ---------- animated counters ---------- */
  function fmt(n, dec){
    var s = dec ? n.toFixed(dec) : Math.round(n).toString();
    var parts = s.split('.');
    parts[0] = parts[0].replace(/\B(?=(\d{3})+(?!\d))/g, ',');
    return parts.join('.');
  }
  var numObs = new IntersectionObserver(function(entries){
    entries.forEach(function(e){
      if(!e.isIntersecting) return;
      var el = e.target;
      numObs.unobserve(el);
      // The server already wrote the formatted value (2.550B, 267.25M …). Only animate plain
      // integers; anything pre-formatted stays exactly as served.
      if(!/^[\d.,]+$/.test(el.textContent.trim())) { return; }
      // Only animate elements the server gave a numeric target. Table cells also use
      // .num for alignment; they carry no data-target, and animating them wrote NaN
      // over a correct value (10 rows of the city table rendered "NaN").
      if(el.dataset.target === undefined || el.dataset.target === '') { return; }
      var target = parseFloat(el.dataset.target),
          dec = parseInt(el.dataset.decimals || '0', 10),
          dur = 1500, t0 = null;
      if(REDUCE){ el.textContent = fmt(target, dec); return; }  // W2.3: no animation
      function step(ts){
        if(!t0) t0 = ts;
        var p = Math.min((ts - t0) / dur, 1);
        var eased = 1 - Math.pow(1 - p, 3);
        el.textContent = fmt(target * eased, dec);
        if(p < 1) requestAnimationFrame(step);
        else el.textContent = fmt(target, dec);
      }
      requestAnimationFrame(step);
    });
  }, {threshold:.4});
  document.querySelectorAll('.num').forEach(function(el){ numObs.observe(el); });

  /* ---------- bar fills ---------- */
  var barObs = new IntersectionObserver(function(entries){
    entries.forEach(function(e){
      if(!e.isIntersecting) return;
      var el = e.target;
      barObs.unobserve(el);
      setTimeout(function(){ el.style.width = el.dataset.w + '%'; }, 120);
    });
  }, {threshold:.3});
  document.querySelectorAll('.bar-fill,.mini-fill').forEach(function(el){ barObs.observe(el); });

  /* ---------- revenue chart ---------- */
  // Series served by the builder: period totals, oldest → newest.
  var SERVED = window.ATLAS_CHART || [];
  var DATA = (function(){
    if(!SERVED.length) return {};
    var now = SERVED.map(function(d){ return d.value; });
    var labels = SERVED.map(function(d){ return d.label.toUpperCase(); });
    var max = Math.max.apply(null, now) || 1;
    // scale to chart space
    now = now.map(function(v){ return v / max * 600; });
    // These five values are DIFFERENT periods (today, yesterday, last week, last month,
    // year to date), not consecutive observations of one series. Joining them with a line
    // states a trend the data does not contain — the line only rises because each bucket
    // is a longer window than the last. Until a real per-day series exists, the chart is
    // labelled as a comparison of period totals rather than a time series.
    return { '7D': {now:now, prev:[], labels:labels, grain:'mixed'},
             '30D': {now:now, prev:[], labels:labels, grain:'mixed'},
             'YTD': {now:now, prev:[], labels:labels, grain:'mixed'} };
  })();

  var svg = document.getElementById('revChart'),
      linePath = document.getElementById('linePath'),
      prevPath = document.getElementById('linePathPrev'),
      areaPath = document.getElementById('areaPath'),
      gridG = document.getElementById('gridLines'),
      labelG = document.getElementById('xLabels'),
      W = 800, H = 260, PAD_X = 24, PAD_T = 26, PAD_B = 34;

  function points(vals){
    if(!vals || vals.length < 2){ return []; }
    var min = Math.min.apply(null, vals) * 0.92,
        max = Math.max.apply(null, vals) * 1.04,
        n = vals.length, pts = [];
    for(var i=0;i<n;i++){
      pts.push([
        PAD_X + i * (W - PAD_X*2) / (n - 1),
        PAD_T + (1 - (vals[i] - min) / (max - min)) * (H - PAD_T - PAD_B)
      ]);
    }
    return pts;
  }
  function smooth(pts){
    var d = 'M ' + pts[0][0].toFixed(1) + ' ' + pts[0][1].toFixed(1);
    for(var i=0;i<pts.length-1;i++){
      var p0 = pts[i], p1 = pts[i+1], cx = (p0[0]+p1[0])/2;
      d += ' C ' + cx.toFixed(1) + ' ' + p0[1].toFixed(1) + ', ' + cx.toFixed(1) + ' ' + p1[1].toFixed(1) + ', ' + p1[0].toFixed(1) + ' ' + p1[1].toFixed(1);
    }
    return d;
  }
  function drawGrid(){
    var g = '';
    for(var i=0;i<4;i++){
      var y = PAD_T + i * (H - PAD_T - PAD_B) / 3;
      g += '<line class="gridline" x1="'+PAD_X+'" y1="'+y+'" x2="'+(W-PAD_X)+'" y2="'+y+'"/>';
    }
    gridG.innerHTML = g;
  }
  function drawLabels(labels){
    var g = '';
    labels.forEach(function(l, i){
      var x = PAD_X + i * (W - PAD_X*2) / (labels.length - 1);
      g += '<text class="axis" x="'+x.toFixed(1)+'" y="'+(H-10)+'" text-anchor="'+(i===0?'start':(i===labels.length-1?'end':'middle'))+'">'+l+'</text>';
    });
    labelG.innerHTML = g;
  }
  function render(range, animate){
    // A missing series must not throw: DATA[range] is undefined when the chart has no
    // data for that tab, and dereferencing d.now killed the whole script.
    var d = DATA[range];
    if(!d){ return; }
    var pts = points(d.now), ptsPrev = points(d.prev);
    if(!pts.length){ return; }
    var lineD = smooth(pts);
    linePath.setAttribute('d', lineD);
    // The previous-period series does not exist in the served data; draw nothing rather
    // than a NaN path (Math.min of [] is Infinity, which produced invalid coordinates).
    prevPath.setAttribute('d', ptsPrev.length ? smooth(ptsPrev) : '');
    prevPath.style.display = ptsPrev.length ? '' : 'none';
    areaPath.setAttribute('d', lineD + ' L ' + pts[pts.length-1][0].toFixed(1) + ' ' + (H-PAD_B) + ' L ' + pts[0][0].toFixed(1) + ' ' + (H-PAD_B) + ' Z');
    drawGrid();
    drawLabels(d.labels);
    if(animate !== false){
      var len = linePath.getTotalLength();
      linePath.style.transition = 'none';
      linePath.style.strokeDasharray = len;
      linePath.style.strokeDashoffset = len;
      areaPath.style.opacity = 0;
      /* force reflow */
      void linePath.getBoundingClientRect();
      linePath.style.transition = 'stroke-dashoffset 1.5s cubic-bezier(.22,.68,.16,1)';
      linePath.style.strokeDashoffset = 0;
      areaPath.style.transition = 'opacity 1.1s ease .3s';
      areaPath.style.opacity = 1;
    }
    window.__chartPts = pts;
    window.__chartData = d.now;
    window.__chartLabels = d.labels;
  }

  drawGrid();
  render('7D', true);

  document.getElementById('chartTabs').addEventListener('click', function(e){
    var b = e.target.closest('button');
    if(!b) return;
    this.querySelectorAll('button').forEach(function(x){ x.classList.remove('on'); });
    b.classList.add('on');
    render(b.dataset.range, true);
  });

  document.getElementById('topRanges').addEventListener('click', function(e){
    var b = e.target.closest('button');
    if(!b) return;
    this.querySelectorAll('button').forEach(function(x){ x.classList.remove('on'); });
    b.classList.add('on');
  });

  /* hover dot on chart */
  var hoverDot = document.getElementById('hoverDot');
  svg.addEventListener('mousemove', function(ev){
    if(!window.__chartPts) return;
    var r = svg.getBoundingClientRect(),
        x = (ev.clientX - r.left) / r.width * W,
        best = null, bestD = Infinity;
    window.__chartPts.forEach(function(p){
      var d2 = Math.abs(p[0] - x);
      if(d2 < bestD){ bestD = d2; best = p; }
    });
    if(best){
      hoverDot.setAttribute('cx', best[0]);
      hoverDot.setAttribute('cy', best[1]);
      hoverDot.setAttribute('opacity', 1);
    }
  });
  svg.addEventListener('mouseleave', function(){ hoverDot.setAttribute('opacity', 0); });

  /* ---------- live feed (server data) ---------- */
  var feedEl = document.getElementById('liveFeed');
  var items = (window.ATLAS_FEED && window.ATLAS_FEED.length) ? window.ATLAS_FEED : [];
  function feedRow(it){
    var row = document.createElement('div');
    row.className = 'feed-row';
    row.innerHTML = '<div class="feed-time">'+it[0]+'</div>' +
                    '<div class="feed-main"><b>'+it[2]+'</b><span>'+it[1]+'</span></div>' +
                    '<div class="feed-amt">'+it[3]+'</div>';
    return row;
  }
  if(feedEl) items.slice(0,6).forEach(function(it){ feedEl.appendChild(feedRow(it)); });

  var pool = items.slice();
  if(pool.length && !REDUCE){ setInterval(function(){  // W2.3: static under reduced motion
    var it = pool[Math.floor(Math.random()*pool.length)].slice();
    var now = new Date();
    it[0] = String(now.getHours()).padStart(2,'0') + ':' + String(now.getMinutes()).padStart(2,'0');
    feedEl.insertBefore(feedRow(it), feedEl.firstChild);
    if(feedEl.children.length > 6) feedEl.removeChild(feedEl.lastChild);
  }, 3800); }

  /* ---------- ticker: duplicate for seamless loop ---------- */
  var track = document.getElementById('tickerTrack');
  if(track && !REDUCE) track.innerHTML += track.innerHTML;  // W2.3

  /* W2.4 (2026-10-31): Cmd/Ctrl+K focuses the rail search. The .kbd chip advertises Enter,
     which is honest for submitting the form; this adds the shortcut users expect from the
     chip's styling without changing what the chip says. */
  document.addEventListener('keydown', function(e){
    if(!(e.metaKey || e.ctrlKey)) return;
    if(String(e.key).toLowerCase() !== 'k') return;
    var input = document.querySelector('form.search input');
    if(!input) return;
    e.preventDefault();
    input.focus();
    if(input.select) input.select();
  });
})();
