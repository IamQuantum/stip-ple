{
  // the letters, one character for each dot
  const LETTERS = {
    s: ['', '', ' ####', '#    ', ' ### ', '    #', '#### '],
    t: [' #  ', ' #  ', '####', ' #  ', ' #  ', ' #  ', '  ##'],
    i: ['#', '', '#', '#', '#', '#', '#'],
    p: ['', '', '#### ', '#   #', '#   #', '#   #', '#### ', '#    ', '#    '],
    l: ['# ', '# ', '# ', '# ', '# ', '# ', ' #'],
    e: ['', '', ' ### ', '#   #', '#####', '#    ', ' ### '],
    '·': ['', '', '', '', 'o'],
  };
  const canvas = document.getElementById('field');
  const g = canvas.getContext('2d');
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let dots = [];
  let pitch = 0;
  let waves = [];
  let hand = null;
  let running = false;

  const width = (word) => [...word].reduce((n, c) => n + Math.max(...LETTERS[c].map((r) => r.length)) + 1, -1);

  function layout() {
    const { width: w, height: h } = canvas.getBoundingClientRect();
    const scale = Math.min(devicePixelRatio || 1, 2);
    canvas.width = w * scale;
    canvas.height = h * scale;
    g.setTransform(scale, 0, 0, scale, 0, 0);
    // on a tall screen the name takes two lines
    const lines = w < h * 1.15 ? ['stip', '·ple'] : ['stip·ple'];
    const wide = Math.max(...lines.map(width));
    pitch = Math.min(w / (wide + 3), h / (lines.length * 10 + 1));
    const cols = Math.ceil(w / pitch) + 1;
    const rows = Math.ceil(h / pitch) + 1;
    const x0 = (w - (cols - 1) * pitch) / 2;
    const y0 = (h - (rows - 1) * pitch) / 2;
    const left = Math.round((cols - wide) / 2);
    const top = Math.round((rows - (lines.length * 10 - 1)) / 2);
    const lit = new Map();
    lines.forEach((line, n) => {
      let x = left;
      for (const c of line) {
        LETTERS[c].forEach((row, y) => [...row].forEach((d, i) => d !== ' ' && lit.set(`${x + i},${top + n * 10 + y}`, d)));
        x += width(c) + 1;
      }
    });
    dots = [];
    for (let y = 0; y < rows; y++)
      for (let x = 0; x < cols; x++) dots.push({ x: x0 + x * pitch, y: y0 + y * pitch, kind: lit.get(`${x},${y}`) });
    draw(performance.now());
  }

  function draw(now) {
    g.clearRect(0, 0, canvas.width, canvas.height);
    for (const d of dots) {
      let push = 0;
      for (const w of waves) {
        const age = (now - w.at) / 1000;
        const from = Math.hypot(d.x - w.x, d.y - w.y) / pitch - age * 26;
        push += Math.exp(-from * from / 7) * Math.max(0, 1 - age / 2.2);
      }
      if (hand) push += Math.exp(-((d.x - hand.x) ** 2 + (d.y - hand.y) ** 2) / (pitch * 3.2) ** 2) * hand.force;
      push = Math.min(push, 1.2);
      const size = d.kind === 'o' ? 0.72 : d.kind ? 0.44 : 0.07;
      g.fillStyle = d.kind === 'o' ? '#ff3b30' : d.kind ? '#f2f2f2' : push > 0.08 ? '#8c8c8c' : '#4a4a4a';
      g.beginPath();
      g.arc(d.x, d.y, pitch * (size + push * (d.kind ? -0.16 : 0.2)), 0, 7);
      g.fill();
    }
  }

  // it draws only while something moves
  function frame(now) {
    waves = waves.filter((w) => now - w.at < 2200);
    if (hand?.leaving && (hand.force -= 0.05) <= 0) hand = null;
    draw(now);
    running = waves.length > 0 || !!hand?.leaving;
    if (running) requestAnimationFrame(frame);
  }
  const wake = () => {
    if (!running) requestAnimationFrame(frame);
    running = true;
  };
  const wave = (x, y) => {
    waves.push({ x, y, at: performance.now() });
    wake();
  };

  addEventListener('resize', layout);
  layout();
  if (!still) {
    const at = (e) => {
      const r = canvas.getBoundingClientRect();
      return { x: e.clientX - r.left, y: e.clientY - r.top };
    };
    canvas.addEventListener('pointermove', (e) => ((hand = { ...at(e), force: 1 }), wake()));
    canvas.addEventListener('pointerleave', () => hand && ((hand.leaving = true), wake()));
    canvas.addEventListener('pointerdown', (e) => wave(at(e).x, at(e).y));
    const point = dots.find((d) => d.kind === 'o');
    setTimeout(() => wave(point.x, point.y), 350);
  }
}
