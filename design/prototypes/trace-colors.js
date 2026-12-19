// Keep in sync with the GUI comparison palette. Work in OKLab and score the actual
// 8-bit plot colors, including previously saved takes that are now hidden.
const styles = getComputedStyle(document.documentElement);
const traceColors = (() => {
  // Standard sRGB transfer functions and OKLab matrices.
  function linear(hex) {
    if (hex.length === 4) hex = hex.replace(/[\da-f]/gi, '$&$&');
    return hex.slice(1).match(/../g).map((channel) => {
      const c = parseInt(channel, 16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
  }

  function lab([r, g, b]) {
    const l = Math.cbrt(0.41222147 * r + 0.53633254 * g + 0.05144599 * b);
    const m = Math.cbrt(0.2119035 * r + 0.68069955 * g + 0.10739696 * b);
    const s = Math.cbrt(0.08830246 * r + 0.28171884 * g + 0.6299787 * b);
    return [
      0.21045426 * l + 0.79361779 * m - 0.00407205 * s,
      1.9779985 * l - 2.42859221 * m + 0.45059371 * s,
      0.02590404 * l + 0.78277177 * m - 0.80867577 * s,
    ];
  }

  function candidate(lightness, chroma, hue) {
    const a = chroma * Math.cos(hue);
    const b = chroma * Math.sin(hue);
    const l = (lightness + 0.39633778 * a + 0.21580376 * b) ** 3;
    const m = (lightness - 0.10556135 * a - 0.06385417 * b) ** 3;
    const s = (lightness - 0.08948418 * a - 1.29148555 * b) ** 3;
    const rgb = [
      4.07674166 * l - 3.30771159 * m + 0.23096993 * s,
      -1.268438 * l + 2.6097574 * m - 0.3413194 * s,
      -0.00419609 * l - 0.70341861 * m + 1.7076147 * s,
    ];
    if (rgb.some((v) => v < 0 || v > 1)) return null;
    return '#' + rgb.map((v) => {
      const c = v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055;
      return Math.round(c * 255).toString(16).padStart(2, '0');
    }).join('');
  }

  const luminance = ([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b;

  const css = key => styles.getPropertyValue(key).trim();
  const floor = 6 * (luminance(linear(css('--bg'))) + 0.05) - 0.05;
  const [, a, b] = lab(linear(css('--active')));
  const accent = Math.atan2(b, a);
  const dark = 0.70, light = 0.86, chromaMax = 0.15;

  function sweep(t) {
    const hue = accent + (60 - 90 * t) * Math.PI / 180;
    for (let step = 16; step >= 0; step--) {
      const hex = candidate(light + (dark - light) * t, chromaMax * step / 16, hue);
      if (hex && luminance(linear(hex)) >= floor) return hex;
    }
    return css('--bright');
  }

  function distinct(traces, visible) {
    const used = Array.from(traces, (t) => ({
      lab: lab(linear(t.color)),
      weight: !visible || visible.has(t) ? 1 : 1.4,
    }));
    // Rotate the sample positions between takes so there is no fixed color cycle.
    const start = (used.length * 137.507764) % 360;
    let best, bestScore = -1;
    for (const lightness of [dark, (dark + light) / 2, light]) {
      for (const chroma of [0.10, chromaMax]) {
        for (let i = 0; i < 360; i += 10) {
          const hex = candidate(lightness, chroma, (start + i) * Math.PI / 180);
          if (!hex) continue;
          const rgb = linear(hex);
          if (luminance(rgb) < floor) continue;
          const [l, a, b] = lab(rgb);
          let score = Infinity;
          for (const { lab: [x, y, z], weight } of used) {
            score = Math.min(score, weight * Math.hypot(l - x, a - y, b - z));
          }
          if (score > bestScore) {
            bestScore = score;
            best = hex;
          }
        }
      }
    }
    return best ?? css('--bright');
  }
  return { signal: css('--signal'), sweep, distinct };
})();
