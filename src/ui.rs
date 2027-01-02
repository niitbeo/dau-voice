pub const STUDIO_HTML: &str = r##"<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<link rel="icon" type="image/svg+xml" href="/favicon.svg" />
<title>DAU Voice — Phiên Dịch Giọng Nói Trực Tiếp</title>
<style>
  :root {
    --bg: #0b0e17;
    --surface: #131724;
    --surface-2: #191f30;
    --border: rgba(255, 255, 255, 0.08);
    --border-strong: rgba(255, 255, 255, 0.15);
    --text: #f3f5fa;
    --text-2: #a5afc2;
    --muted: #6f7a90;
    --accent: #818cf8;
    --accent-hover: #6366f1;
    --accent-soft: rgba(129, 140, 248, 0.14);
    --emerald: #34d399;
    --danger: #ef4444;
    --gold: #fbbf24;
  }
  body.light {
    --bg: #f4f6fb;
    --surface: #ffffff;
    --surface-2: #f6f8fd;
    --border: #e6e9f2;
    --border-strong: #d3d8e8;
    --text: #161b26;
    --text-2: #4b5565;
    --muted: #7c8799;
    --accent: #4f46e5;
    --accent-hover: #4338ca;
    --accent-soft: rgba(79, 70, 229, 0.1);
    --emerald: #059669;
    --gold: #d97706;
  }
  body.light header { background: rgba(255, 255, 255, 0.92); }
  body.light .logo {
    background: linear-gradient(135deg, #4f46e5, #7c3aed);
    box-shadow: 0 6px 16px rgba(79, 70, 229, 0.24);
  }
  body.light .btn-primary {
    background: linear-gradient(135deg, #4f46e5, #6d28d9);
    box-shadow: 0 6px 18px rgba(79, 70, 229, 0.25);
  }
  body.light .btn-primary:hover { background: linear-gradient(135deg, #4338ca, #5b21b6); }
  body.light .btn-primary.live {
    background: linear-gradient(135deg, #ef4444, #dc2626);
    box-shadow: 0 6px 18px rgba(239, 68, 68, 0.24);
  }
  body.light .card { box-shadow: 0 2px 14px rgba(22, 27, 38, 0.04); }
  body.light .spotlight {
    background: linear-gradient(180deg, #ffffff 0%, #fafbff 100%);
    box-shadow: 0 8px 28px rgba(22, 27, 38, 0.05);
  }
  body.light .spot-mt { color: var(--text); }
  body.light .spotlight.live {
    border-color: rgba(79, 70, 229, 0.42);
    box-shadow: 0 8px 30px rgba(79, 70, 229, 0.09);
  }
  body.light .spotlight.live .spot-status,
  body.light .spot-live-tag { color: var(--accent); }
  body.light .term-pill {
    color: #0f172a;
    background: #f8fafc;
    border-color: #cbd5e1;
    border-left-color: #059669;
  }
  body.light .term-pill .t-src,
  body.light .sum-chip.term .t-src { color: #0f172a; }
  body.light .term-pill .t-arr,
  body.light .sum-chip.term .t-arr { color: #64748b; }
  body.light .term-pill .t-tgt,
  body.light .sum-chip.term .t-tgt { color: #065f46; }
  body.light .sum-chip {
    background: #eef2ff;
    color: #1e1b4b;
    border-color: #c7d2fe;
  }
  body.light .sum-chip.term {
    background: #f8fafc;
    color: #0f172a;
    border-color: #cbd5e1;
    border-left-color: #059669;
  }
  body.light .domain-pill {
    background: #ecfdf5;
    border-color: #a7f3d0;
    color: #065f46;
  }
  body.light .cselect-menu {
    background: #ffffff;
    box-shadow: 0 16px 38px rgba(15, 23, 42, 0.14), 0 2px 6px rgba(15, 23, 42, 0.06);
  }
  body.light .qr-center img { border: 1px solid var(--border); }
  body.light .modal-backdrop { background: rgba(22, 27, 38, 0.36); }
  .ic { width: 15px; height: 15px; flex-shrink: 0; display: inline-block; vertical-align: middle; }
  .ic-sm { width: 13px; height: 13px; flex-shrink: 0; display: inline-block; vertical-align: middle; }
  .ic-lg { width: 18px; height: 18px; flex-shrink: 0; display: inline-block; vertical-align: middle; }
  /* Slim modern scrollbars */
  * {
    box-sizing: border-box;
    margin: 0;
    padding: 0;
    scrollbar-width: thin;
    scrollbar-color: var(--border-strong) transparent;
  }
  ::-webkit-scrollbar { width: 6px; height: 6px; }
  ::-webkit-scrollbar-track { background: transparent; }
  ::-webkit-scrollbar-thumb { background: var(--border-strong); border-radius: 999px; }
  ::-webkit-scrollbar-thumb:hover { background: var(--muted); }
  html, body { max-width: 100%; overflow-x: hidden; }
  body {
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Inter", "Segoe UI", system-ui, sans-serif;
    background: var(--bg);
    color: var(--text);
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    -webkit-font-smoothing: antialiased;
    text-rendering: optimizeLegibility;
  }

  /* Calm responsive top bar */
  header {
    min-height: 60px;
    padding: 8px 22px;
    border-bottom: 1px solid var(--border);
    background: rgba(11, 14, 23, 0.9);
    backdrop-filter: blur(16px);
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px 16px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    flex-shrink: 0;
  }
  .logo {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: linear-gradient(135deg, #6366f1, #8b5cf6);
    box-shadow: 0 4px 14px rgba(99, 102, 241, 0.3);
    display: grid;
    place-items: center;
    color: #fff;
    flex-shrink: 0;
  }
  .brand-text { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .brand h1 { font-size: 16px; font-weight: 800; letter-spacing: -0.025em; line-height: 1.15; }
  .brand span { font-size: 11.5px; color: var(--muted); white-space: nowrap; }

  .nav-actions { display: flex; align-items: center; gap: 7px; flex-wrap: wrap; }
  .nav-btn {
    height: 35px;
    padding: 0 12px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 12.5px;
    font-weight: 600;
    text-decoration: none;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    cursor: pointer;
    white-space: nowrap;
    transition: border-color .15s, background .15s, transform .12s;
  }
  .nav-btn:hover { border-color: var(--border-strong); background: var(--surface-2); }
  .nav-badge {
    font-size: 11px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 999px;
    background: rgba(5, 150, 105, 0.14);
    color: var(--emerald);
    font-variant-numeric: tabular-nums;
  }
  .nav-badge.empty { display: none; }

  /* Three-column Conference Voice Studio on desktop */
  main {
    width: 100%;
    max-width: 1520px;
    margin: 0 auto;
    padding: 18px 22px 28px;
    display: grid;
    grid-template-columns: 304px minmax(0, 1fr) 352px;
    gap: 18px;
    flex: 1;
    align-items: start;
  }
  .mode-pill {
    font-size: 11.5px;
    font-weight: 700;
    padding: 4px 10px;
    border-radius: 999px;
    background: rgba(5, 150, 105, 0.11);
    color: var(--emerald);
    border: 1px solid rgba(5, 150, 105, 0.25);
    display: inline-flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }
  .mode-pill.cloud {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: rgba(79, 70, 229, 0.28);
  }
  .summary-rail {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
    position: sticky;
    top: 78px;
  }
  .mobile-sum-tab, .btn.mobile-sum-tab, .tab-btn.mobile-sum-tab { display: none; }
  @media (max-width: 1180px) {
    main { grid-template-columns: 280px minmax(0, 1fr); }
    .summary-rail { display: none; position: static; }
    .mobile-sum-tab, .btn.mobile-sum-tab, .tab-btn.mobile-sum-tab { display: inline-flex; }
    body.narrow-sum .summary-rail { display: flex; grid-column: 2; }
    body.narrow-sum .workspace { display: none; }
  }
  @media (max-width: 900px) {
    main { grid-template-columns: 1fr; padding: 14px; }
    .brand span, .mode-pill { display: none; }
    body.narrow-sum .summary-rail { grid-column: 1; }
  }

  .sidebar { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .workspace { display: flex; flex-direction: column; gap: 16px; min-width: 0; }

  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 16px;
    min-width: 0;
  }
  .card-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
    margin-bottom: 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .card-title-l {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }
  .card-title-l .ic { color: var(--accent); }

  label {
    display: block;
    font-size: 12px;
    color: var(--text-2);
    margin-top: 12px;
    margin-bottom: 5px;
    font-weight: 500;
  }
  label:first-of-type { margin-top: 0; }
  select, input[type="text"], input[type="password"], input:not([type]) {
    width: 100%;
    height: 40px;
    padding: 0 12px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    font-size: 13px;
    outline: none;
    transition: border-color .15s, box-shadow .15s;
  }
  select:focus, input:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }
  select.cselect-native { display: none !important; }

  /* Sleek Custom Dropdown Select (100% offline, Light & Dark polished) */
  .cselect { position: relative; width: 100%; min-width: 0; }
  .cselect-btn {
    width: 100%;
    height: 40px;
    padding: 0 10px 0 12px;
    border-radius: 10px;
    border: 1px solid var(--border-strong);
    background: var(--surface-2);
    color: var(--text);
    font-size: 13px;
    font-weight: 500;
    font-family: inherit;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    text-align: left;
    transition: border-color .16s, background .16s, box-shadow .16s;
  }
  .cselect-btn:hover {
    border-color: var(--accent);
    background: var(--surface);
  }
  .cselect.open .cselect-btn,
  .cselect-btn:focus-visible {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
    background: var(--surface);
  }
  .cselect-val {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
    flex: 1;
  }
  .cselect-chev {
    color: var(--muted);
    transition: transform .18s cubic-bezier(0.16, 1, 0.3, 1), color .15s;
    flex-shrink: 0;
  }
  .cselect.open .cselect-chev {
    transform: rotate(180deg);
    color: var(--accent);
  }
  .cselect-menu {
    position: absolute;
    left: 0;
    top: calc(100% + 6px);
    min-width: 100%;
    max-width: min(360px, 86vw);
    max-height: 268px;
    overflow-y: auto;
    padding: 5px;
    border-radius: 12px;
    background: #171c2c;
    border: 1px solid var(--border-strong);
    box-shadow: 0 20px 46px rgba(0, 0, 0, 0.58), 0 2px 8px rgba(0, 0, 0, 0.3);
    z-index: 140;
    display: none;
    flex-direction: column;
    gap: 2px;
    transform-origin: top center;
  }
  .cselect.align-right .cselect-menu { left: auto; right: 0; }
  .cselect.open-up .cselect-menu {
    top: auto;
    bottom: calc(100% + 6px);
    transform-origin: bottom center;
  }
  .cselect.open .cselect-menu {
    display: flex;
    animation: cselectPop 140ms cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  @keyframes cselectPop {
    from { opacity: 0; transform: translateY(-4px) scale(0.98); }
    to { opacity: 1; transform: translateY(0) scale(1); }
  }
  .cselect-opt {
    width: 100%;
    border: none;
    background: transparent;
    color: var(--text-2);
    font-size: 13px;
    font-weight: 500;
    font-family: inherit;
    text-align: left;
    padding: 8px 10px;
    border-radius: 8px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    line-height: 1.35;
    transition: background .12s, color .12s;
  }
  .cselect-opt:hover, .cselect-opt.hi {
    background: var(--surface-2);
    color: var(--text);
  }
  .cselect-opt.selected {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 700;
  }
  .cselect-opt-lbl {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cselect-opt.wrap-opt .cselect-opt-lbl {
    white-space: normal;
  }
  .cselect-opt-chk {
    width: 14px;
    height: 14px;
    flex-shrink: 0;
    color: var(--accent);
    opacity: 0;
  }
  .cselect-opt.selected .cselect-opt-chk { opacity: 1; }

  /* Language pair with clean swap button */
  .lang-pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    gap: 7px;
    align-items: end;
    margin-top: 12px;
  }
  .lang-pair > div { min-width: 0; }
  .lang-pair label { margin-top: 0; }
  .lang-pair .cselect-btn { padding: 0 8px 0 10px; font-size: 12.5px; }
  .lang-pair .cselect-menu { min-width: 186px; }
  .swap-btn {
    height: 40px;
    width: 34px;
    border-radius: 10px;
    border: 1px solid var(--border-strong);
    background: var(--surface-2);
    color: var(--text-2);
    font-size: 15px;
    cursor: pointer;
    display: grid;
    place-items: center;
    transition: color .15s, border-color .15s, background .15s;
  }
  .swap-btn:hover { color: var(--accent); border-color: var(--accent); background: var(--surface); }

  /* Primary Start / Stop CTA */
  .btn {
    border: none;
    border-radius: 10px;
    height: 42px;
    padding: 0 16px;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    transition: background .15s, border-color .15s, opacity .15s;
    text-decoration: none;
  }
  .btn:disabled { opacity: 0.55; cursor: not-allowed; }
  .btn-primary { width: 100%; margin-top: 16px; background: var(--accent); color: #fff; }
  .btn-primary:hover { background: var(--accent-hover); }
  .btn-primary.live { background: var(--danger); }
  .btn-primary.live:hover { background: #dc2626; }
  .btn-takeover {
    width: 100%;
    height: 36px;
    margin-top: 8px;
    font-size: 12.5px;
    font-weight: 600;
    background: var(--accent-soft);
    color: var(--accent);
    border: 1px solid rgba(91, 95, 239, 0.35);
  }
  .btn-takeover:hover {
    background: var(--accent);
    color: #fff;
    border-color: var(--accent);
  }
  .btn-ghost {
    height: 32px;
    padding: 0 11px;
    font-size: 12px;
    font-weight: 500;
    border-radius: 8px;
    background: var(--surface-2);
    color: var(--text-2);
    border: 1px solid var(--border);
  }
  .btn-ghost:hover { color: var(--text); border-color: var(--border-strong); }

  /* Live 12-Bar Voice Waveform Meter */
  .voice-meter {
    margin-top: 13px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    transition: border-color .2s;
  }
  .voice-meter.active {
    border-color: rgba(5, 150, 105, 0.34);
  }
  .cap-hint {
    font-size: 12px;
    color: var(--text-2);
    font-weight: 500;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 18px;
  }
  .cap-hint-l {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }
  .vu-level-tag {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    flex-shrink: 0;
  }
  .voice-meter.active .vu-level-tag { color: var(--emerald); }
  .live-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
    flex-shrink: 0;
  }
  .live-dot.on {
    background: #10b981;
    box-shadow: 0 0 0 3px rgba(16, 185, 129, 0.22);
    animation: liveRing 1.6s ease-in-out infinite;
  }
  @keyframes liveRing {
    0%, 100% { box-shadow: 0 0 0 2px rgba(16, 185, 129, 0.24); }
    50% { box-shadow: 0 0 0 5px rgba(16, 185, 129, 0.08); }
  }
  .voice-wave {
    margin-top: 9px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    padding: 0 2px;
  }
  .voice-wave span {
    flex: 1;
    height: 5px;
    border-radius: 999px;
    background: var(--border-strong);
    transition: height 80ms ease-out, background-color .18s ease;
  }
  .voice-meter.active .voice-wave span {
    background: linear-gradient(180deg, #6366f1 0%, #10b981 100%);
  }

  /* Ultra-minimal centered QR card */
  .qr-center {
    display: flex;
    justify-content: center;
    padding: 6px 0 2px;
  }
  .qr-center a { display: inline-block; border-radius: 12px; transition: transform .15s ease; }
  .qr-center a:hover { transform: scale(1.03); }
  .qr-center img {
    width: 142px;
    height: 142px;
    border-radius: 12px;
    background: #fff;
    padding: 7px;
    display: block;
  }

  /* Compact Live API Usage & Cost Card */
  .usage-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-bottom: 10px; }
  .usage-kpi {
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 9px 10px;
  }
  .usage-kpi-lbl { font-size: 11px; color: var(--muted); font-weight: 500; }
  .usage-kpi-val {
    font-size: 16px;
    font-weight: 700;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    margin-top: 2px;
  }
  .usage-kpi-val.cost { color: var(--gold); }
  .usage-kpi-val.cost.free { color: var(--emerald); }
  .usage-kpi-sub { font-size: 11px; color: var(--muted); font-variant-numeric: tabular-nums; margin-top: 1px; }
  .usage-rows {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }
  .usage-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 11.5px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .usage-row strong { color: var(--text-2); font-weight: 600; }
  .link-reset {
    background: none;
    border: none;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    padding: 3px 6px;
    border-radius: 6px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    transition: color .15s, background .15s;
  }
  .link-reset:hover { color: var(--text); background: var(--surface-2); }

  /* HERO LIVE TRANSLATION CARD */
  .spotlight {
    background: linear-gradient(180deg, rgba(25, 31, 48, 0.96), rgba(19, 23, 36, 0.96));
    border: 1px solid var(--border-strong);
    border-radius: 18px;
    padding: 22px 24px;
    min-height: 204px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    transition: border-color .25s ease, box-shadow .25s ease;
  }
  .spotlight.live { border-color: rgba(129, 140, 248, 0.5); }
  .spotlight.polished { border-color: rgba(52, 211, 153, 0.45); }
  .spot-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    margin-bottom: 14px;
  }
  .spot-status {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-2);
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .spotlight.live .spot-status { color: var(--accent); }
  .spotlight.polished .spot-status { color: var(--emerald); }
  .spot-pair {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .spot-prev {
    font-size: 14.5px;
    color: var(--text-2);
    line-height: 1.48;
    opacity: 0.82;
    padding-bottom: 10px;
    margin-bottom: 10px;
    border-bottom: 1px dashed var(--border);
    display: none;
  }
  .spot-prev.show { display: block; }
  .spot-src {
    font-size: 14.5px;
    color: var(--text-2);
    line-height: 1.5;
    min-height: 22px;
  }
  .spot-divider { height: 1px; background: var(--border); margin: 10px 0; }
  .spot-mt {
    font-size: 22px;
    font-weight: 700;
    color: #ffffff;
    line-height: 1.48;
    letter-spacing: -0.015em;
    margin-top: 0;
    min-height: 34px;
  }
  .w-glide { display: inline; animation: spotWordGlide 320ms ease-out both; }
  @keyframes spotWordGlide { from { opacity: 0.28; } to { opacity: 1; } }
  .spot-pace-btn {
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text-2);
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 999px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    transition: border-color .15s, color .15s, background .15s;
  }
  .spot-pace-btn:hover { border-color: var(--border-strong); color: var(--text); }
  .spot-mt.streaming { color: var(--gold); }
  .txt-confirmed { color: inherit; opacity: 1; }
  .txt-tentative { opacity: 0.6; font-weight: 500; }
  .pulse-dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    margin-left: 8px;
    vertical-align: middle;
    animation: softPulse 1.3s ease-in-out infinite;
  }
  @keyframes softPulse { 0%,100% { opacity: 0.25; } 50% { opacity: 1; } }

  .term-row { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 12px; }
  .term-pill {
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 9px;
    background: #1a2335;
    color: #f1f5f9;
    border: 1px solid rgba(52, 211, 153, 0.28);
    border-left: 3px solid #34d399;
    line-height: 1.38;
  }
  .t-src { color: #f1f5f9; font-weight: 600; }
  .t-arr { color: #94a3b8; margin: 0 5px; font-weight: 500; }
  .t-tgt { color: #6ee7b7; font-weight: 700; }
  .spot-live {
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px dashed var(--border-strong);
    display: none;
    flex-direction: column;
    gap: 5px;
  }
  .spot-live.show { display: flex; }
  .spot-live-tag {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--accent);
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .spot-live-src { font-size: 14.5px; color: var(--text-2); line-height: 1.48; }
  .spot-live-mt { font-size: 17px; font-weight: 600; color: var(--text); line-height: 1.42; opacity: 0.92; }

  /* CLEAN TRANSCRIPT HISTORY */
  .hist-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    margin-bottom: 10px;
  }
  .tab-strip {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 3px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }
  .tab-btn {
    border: none;
    background: transparent;
    color: var(--text-2);
    font-size: 12.5px;
    font-weight: 600;
    padding: 6px 12px;
    border-radius: 7px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    transition: background .15s, color .15s;
  }
  .tab-btn.active {
    background: var(--accent);
    color: #fff;
  }
  .filter-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    margin-bottom: 12px;
  }
  .filter-row.hidden { display: none; }
  .filter-pill {
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text-2);
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 11px;
    border-radius: 999px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    transition: border-color .15s, background .15s, color .15s;
  }
  .filter-pill.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .hist-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .hist-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-height: 520px;
    overflow-y: auto;
    padding-right: 2px;
  }
  .hist-list.hidden { display: none; }
  .hist-empty {
    padding: 32px 16px;
    text-align: center;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.6;
  }
  .hist-item {
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 13px;
    padding: 13px 16px;
    transition: border-color .2s;
  }
  .hist-item.polished { border-color: rgba(52, 211, 153, 0.28); }
  .hist-item.marked-key { border-left: 3px solid var(--gold); }
  .hist-item.marked-q { border-left: 3px solid var(--accent); }
  .hist-item.marked-key.marked-q { border-left: 3px solid var(--emerald); }
  .h-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 8px;
    font-size: 11.5px;
    color: var(--muted);
  }
  .h-top-left { display: inline-flex; align-items: center; gap: 7px; flex-wrap: wrap; }
  .h-avatar {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .h-speaker { font-weight: 700; color: var(--text); font-size: 12px; }
  .h-badge {
    font-size: 11px;
    font-weight: 600;
    color: var(--emerald);
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .h-marks { display: inline-flex; align-items: center; gap: 5px; flex-shrink: 0; }
  .mark-btn {
    border: 1px solid var(--border);
    background: transparent;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    padding: 3px 9px;
    border-radius: 999px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    transition: border-color .15s, background .15s, color .15s;
  }
  .mark-btn:hover { border-color: var(--border-strong); color: var(--text); }
  .mark-btn.on-key {
    border-color: var(--gold);
    background: rgba(217, 119, 6, 0.14);
    color: var(--gold);
  }
  .mark-btn.on-q {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .h-src { font-size: 13.5px; color: var(--text-2); line-height: 1.6; }
  .h-divider { height: 1px; background: var(--border); margin: 9px 0; }
  .h-mt { font-size: 17px; font-weight: 600; color: var(--text); line-height: 1.58; margin-top: 0; }

  /* ZERO-TOKEN OFFLINE EXTRACTIVE SUMMARY DOCK */
  .sum-view { display: flex; flex-direction: column; gap: 11px; max-height: calc(100vh - 178px); overflow-y: auto; padding-right: 2px; }
  .sum-badge-free {
    font-size: 10.5px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 999px;
    background: rgba(5, 150, 105, 0.11);
    color: var(--emerald);
    border: 1px solid rgba(5, 150, 105, 0.22);
    white-space: nowrap;
  }
  .sum-explain {
    font-size: 11.5px;
    color: var(--muted);
    line-height: 1.48;
    display: flex;
    align-items: flex-start;
    gap: 7px;
    padding: 8px 10px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px dashed var(--border-strong);
  }
  .sum-explain .ic-sm { color: var(--emerald); margin-top: 2px; }
  .sum-section {
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 13px 14px;
  }
  .sum-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--text);
    margin-bottom: 9px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .sum-title-l { display: inline-flex; align-items: center; gap: 6px; min-width: 0; }
  .sum-title-l .ic-sm { color: var(--accent); }
  .sum-meta { font-size: 11px; color: var(--muted); font-weight: 600; font-variant-numeric: tabular-nums; flex-shrink: 0; }
  .sum-chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .sum-chip {
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 9px;
    background: rgba(99, 102, 241, 0.2);
    color: #e0e7ff;
    border: 1px solid rgba(129, 140, 248, 0.36);
    line-height: 1.38;
  }
  .sum-chip.term {
    background: #1a2335;
    color: #f1f5f9;
    border: 1px solid rgba(52, 211, 153, 0.28);
    border-left: 3px solid #34d399;
  }
  .sum-card {
    padding: 9px 0;
    border-top: 1px solid var(--border);
    font-size: 13px;
    line-height: 1.56;
  }
  .sum-card:first-of-type { border-top: none; padding-top: 2px; }
  .sum-card-head {
    font-size: 11px;
    color: var(--muted);
    margin-bottom: 4px;
    font-variant-numeric: tabular-nums;
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .sum-card-src { font-size: 12.5px; color: var(--text-2); margin-bottom: 3px; }
  .sum-card-mt { font-size: 14px; font-weight: 600; color: var(--text); }
  .sum-empty { font-size: 12.5px; color: var(--muted); line-height: 1.5; }
  .sum-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }

  /* CLEAN MODALS (Thuật ngữ & Cài đặt) */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(5, 7, 11, 0.72);
    backdrop-filter: blur(8px);
    display: none;
    align-items: center;
    justify-content: center;
    padding: 18px;
  }
  .modal-backdrop.open { display: flex; }
  .modal-box {
    width: 100%;
    max-width: 650px;
    max-height: 88vh;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--border-strong);
    border-radius: 16px;
    padding: 20px 22px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.6);
  }
  .modal-tabs {
    display: flex;
    gap: 6px;
    padding: 4px;
    border-radius: 11px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    margin-bottom: 16px;
  }
  .modal-tab {
    flex: 1;
    height: 34px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-2);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    transition: background .15s, color .15s;
  }
  .modal-tab.active { background: var(--accent); color: #fff; }
  .modal-pane.hidden { display: none; }
  .missing-banner {
    display: none;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px 14px;
    padding: 13px 16px;
    border-radius: 14px;
    background: linear-gradient(135deg, rgba(99, 102, 241, 0.12), rgba(16, 185, 129, 0.1));
    border: 1px solid rgba(99, 102, 241, 0.35);
    font-size: 13px;
    line-height: 1.45;
  }
  .missing-banner.show { display: flex; }
  .mm-box {
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 12px 14px;
    margin-bottom: 12px;
  }
  .mm-pack {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    padding: 13px 14px;
    border-radius: 12px;
    background: linear-gradient(135deg, rgba(99, 102, 241, 0.14), rgba(5, 150, 105, 0.12));
    border: 1px solid rgba(99, 102, 241, 0.32);
    margin-bottom: 12px;
  }
  .mm-list { display: flex; flex-direction: column; gap: 8px; }
  .mm-row {
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 11px;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .mm-row-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .mm-info { min-width: 0; flex: 1; }
  .mm-title { font-size: 13px; font-weight: 700; color: var(--text); }
  .mm-sub { font-size: 11.5px; color: var(--muted); margin-top: 2px; line-height: 1.38; }
  .mm-actions { display: inline-flex; align-items: center; gap: 6px; flex-shrink: 0; }
  .mm-pill {
    font-size: 11px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 999px;
    background: rgba(5, 150, 105, 0.13);
    color: var(--emerald);
    border: 1px solid rgba(5, 150, 105, 0.25);
    white-space: nowrap;
  }
  .mm-pill.missing {
    background: var(--surface);
    color: var(--muted);
    border-color: var(--border);
  }
  .mm-bar-wrap {
    height: 6px;
    border-radius: 999px;
    background: var(--border);
    overflow: hidden;
  }
  .mm-bar-fill {
    height: 100%;
    border-radius: 999px;
    background: linear-gradient(90deg, #6366f1, #10b981);
    transition: width .2s ease;
  }
  .mm-prog-txt { font-size: 11px; color: var(--accent); font-weight: 600; }
  .mm-quant-row { display: flex; gap: 6px; flex-wrap: wrap; margin-top: 8px; }
  .mm-quant-btn {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-2);
    font-size: 12px;
    font-weight: 600;
    padding: 6px 11px;
    border-radius: 8px;
    cursor: pointer;
    transition: border-color .15s, background .15s, color .15s;
  }
  .mm-quant-btn.active {
    background: var(--accent);
    color: #fff;
    border-color: var(--accent);
  }
  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 16px;
  }
  .modal-head h3 { font-size: 16px; font-weight: 700; }
  .modal-section {
    margin-top: 16px;
    padding-top: 16px;
    border-top: 1px solid var(--border);
  }
  .sec-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
    margin-bottom: 8px;
  }
  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 11px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    margin-top: 8px;
    font-size: 13px;
  }
  .toggle-row small { display: block; font-size: 11px; color: var(--muted); margin-top: 2px; }
  .toggle-row input[type="checkbox"] { width: 18px; height: 18px; accent-color: var(--accent); cursor: pointer; flex-shrink: 0; }

  .domain-pill {
    display: inline-block;
    padding: 6px 12px;
    border-radius: 9px;
    background: rgba(52, 211, 153, 0.1);
    border: 1px solid rgba(52, 211, 153, 0.25);
    color: #6ee7b7;
    font-size: 13px;
    font-weight: 600;
    margin-top: 8px;
  }
  .terms-wrap { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; max-height: 150px; overflow-y: auto; }
  .chips-wrap { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
  .chip {
    font-size: 12px;
    padding: 4px 10px;
    border-radius: 999px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    color: var(--text-2);
    cursor: pointer;
  }
  .chip:hover { color: var(--text); border-color: var(--accent); }
  .modal-foot {
    margin-top: 18px;
    padding-top: 14px;
    border-top: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
  }
  details summary {
    font-size: 12px;
    color: var(--muted);
    cursor: pointer;
    user-select: none;
  }
  .sys-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
    margin-top: 10px;
    font-size: 12px;
    color: var(--text-2);
  }
  .sys-cell {
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 8px 10px;
  }
  .sys-cell strong { display: block; color: var(--text); margin-top: 2px; font-variant-numeric: tabular-nums; }
</style>
</head>
<body class="light">

<header>
  <div class="brand">
    <div class="logo" aria-hidden="true">
      <svg class="ic-lg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 10v3"/><path d="M6 6v11"/><path d="M10 3v18"/><path d="M14 8v7"/><path d="M18 5v13"/><path d="M22 10v3"/></svg>
    </div>
    <div class="brand-text">
      <h1>DAU Voice</h1>
      <span id="brand-subtitle">Phiên dịch Hội nghị · ĐH Kiến trúc Đà Nẵng</span>
    </div>
    <span id="mode-pill" class="mode-pill">
      <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12 2 2 4-4"/></svg>
      <span>100% Ngoại tuyến · 0đ</span>
    </span>
  </div>
  <nav class="nav-actions">
    <a class="nav-btn" href="/rooms" title="Quản lý & tạo nhiều phòng hội nghị song song">
      <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="7" height="7" x="3" y="3" rx="1"/><rect width="7" height="7" x="14" y="3" rx="1"/><rect width="7" height="7" x="14" y="14" rx="1"/><rect width="7" height="7" x="3" y="14" rx="1"/></svg>
      <span>Phòng họp</span>
      <span id="nav-rooms-count" class="nav-badge">1</span>
    </a>
    <a id="nav-overlay" class="nav-btn" href="/overlay" target="_blank">
      <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="20" height="14" x="2" y="3" rx="2"/><line x1="8" x2="16" y1="21" y2="21"/><line x1="12" x2="12" y1="17" y2="21"/></svg>
      <span>Màn hình chiếu</span>
    </a>
    <a id="nav-audience" class="nav-btn" href="/audience" target="_blank">
      <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>
      <span>Trang khán giả</span>
    </a>
    <button id="btn-studio-theme" class="nav-btn" onclick="toggleStudioTheme()" title="Chuyển giao diện sáng / tối">
      <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>
      <span>Nền tối</span>
    </button>
    <button class="nav-btn" onclick="openModal('terms-modal')">
      <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 7v14"/><path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z"/></svg>
      <span>Thuật ngữ</span>
      <span id="nav-term-count" class="nav-badge empty">0</span>
    </button>
    <button class="nav-btn" onclick="openSettingsTab('models')">
      <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" x2="12" y1="15" y2="3"/></svg>
      <span>Kho Model</span>
    </button>
    <button class="nav-btn" onclick="openSettingsTab('general')">
      <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>
      <span>Cài đặt</span>
    </button>
  </nav>
</header>

<main>
  <!-- LEFT CONTROL RAIL: VOICE CAPTURE, QR & SESSION METRICS -->
  <aside class="sidebar">
    <section class="card">
      <div class="card-title">
        <span class="card-title-l">
          <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" x2="12" y1="19" y2="22"/></svg>
          <span>Điều khiển giọng nói</span>
        </span>
      </div>

      <label for="sel-dev">Nguồn âm thanh</label>
      <select id="sel-dev"></select>

      <div class="lang-pair">
        <div>
          <label for="sel-src">Ngôn ngữ nói</label>
          <select id="sel-src"></select>
        </div>
        <button class="swap-btn" onclick="swapLanguages()" title="Đảo chiều ngôn ngữ" aria-label="Đảo chiều ngôn ngữ">
          <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3 4 7l4 4"/><path d="M4 7h16"/><path d="m16 21 4-4-4-4"/><path d="M20 17H4"/></svg>
        </button>
        <div>
          <label for="sel-tgt">Dịch sang</label>
          <select id="sel-tgt"></select>
        </div>
      </div>

      <button id="btn-toggle" class="btn btn-primary" onclick="toggleCapture()">
        <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 3 20 12 6 21 6 3"/></svg>
        <span>Bắt đầu dịch</span>
      </button>
      <button id="btn-takeover" class="btn btn-takeover" style="display:none;" onclick="takeoverBrowserCapture()" title="Dừng thu từ máy chủ và chuyển sang thu âm thanh từ trình duyệt máy này">
        <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" x2="12" y1="19" y2="22"/></svg>
        <span>Chuyển sang thu từ máy này</span>
      </button>

      <div id="voice-meter" class="voice-meter">
        <div class="cap-hint">
          <span class="cap-hint-l">
            <span id="live-dot" class="live-dot"></span>
            <span id="cap-status">Sẵn sàng</span>
          </span>
          <span id="vu-level-tag" class="vu-level-tag">Chờ âm thanh</span>
        </div>
        <div id="voice-wave" class="voice-wave" aria-hidden="true">
          <span></span><span></span><span></span><span></span><span></span><span></span>
          <span></span><span></span><span></span><span></span><span></span><span></span>
        </div>
      </div>
    </section>

    <section class="card">
      <div class="card-title">
        <span class="card-title-l">
          <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="5" height="5" x="3" y="3" rx="1"/><rect width="5" height="5" x="16" y="3" rx="1"/><rect width="5" height="5" x="3" y="16" rx="1"/><path d="M21 16h-3a2 2 0 0 0-2 2v3"/><path d="M21 21v.01"/><path d="M12 7v3a2 2 0 0 1-2 2H7"/><path d="M3 12h.01"/><path d="M12 3h.01"/><path d="M12 16v.01"/><path d="M16 12h1"/><path d="M21 12v.01"/><path d="M12 21v-1"/></svg>
          <span>Mã QR khán giả</span>
        </span>
        <span id="qr-total" style="color:var(--emerald);font-weight:700;font-size:12px;">0 đang tham gia</span>
      </div>
      <div class="qr-center">
        <a id="qr-url" href="/audience" target="_blank" title="Mở trang khán giả">
          <img id="qr-img" src="/api/qr.svg" alt="Mã QR khán giả" />
        </a>
      </div>
    </section>

    <section class="card">
      <div class="card-title">
        <span class="card-title-l">
          <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/></svg>
          <span>Hiệu năng & Chi phí</span>
        </span>
        <button class="link-reset" onclick="resetUsage()" title="Đặt lại bộ đếm">
          <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>
          <span>Đặt lại</span>
        </button>
      </div>
      <div class="usage-grid">
        <div class="usage-kpi">
          <div class="usage-kpi-lbl">Chi phí ước tính</div>
          <div id="u-usd" class="usage-kpi-val cost free">$0.0000</div>
          <div id="u-vnd" class="usage-kpi-sub">Miễn phí 100%</div>
        </div>
        <div class="usage-kpi">
          <div id="u-tok-lbl" class="usage-kpi-lbl">Token GPU máy</div>
          <div id="u-tok" class="usage-kpi-val">0</div>
          <div id="u-chars" class="usage-kpi-sub">0 ký tự dịch</div>
        </div>
      </div>
      <div class="usage-rows">
        <div class="usage-row"><span>Nghe giọng nói</span><strong id="u-stt">00:00 · 0đ</strong></div>
        <div class="usage-row"><span>Dịch trực tiếp</span><strong id="u-tr">0 lượt · 0đ</strong></div>
        <div class="usage-row"><span>Xử lý AI cục bộ</span><strong id="u-ai">Miễn phí trên máy</strong></div>
      </div>
    </section>
  </aside>

  <!-- CENTER LIVE VOICE SPOTLIGHT + TRANSCRIPT -->
  <section class="workspace">
    <div id="missing-models-banner" class="missing-banner">
      <div>
        <strong>Chưa tải gói nghe Offline TinyASR (211 MB)</strong><br />
        <span style="color:var(--text-2);font-size:12px;">Bấm 1 nút để tải trọn bộ 6 ngôn ngữ (Việt, Anh, Trung, Nhật, Hàn, Pháp + Tự nhận diện 78 ngôn ngữ) hoặc đổi ổ lưu sang D:\.</span>
      </div>
      <div style="display:flex;gap:8px;flex-wrap:wrap;">
        <button class="btn btn-primary" style="width:auto;margin-top:0;height:34px;font-size:12.5px;padding:0 13px;" onclick="downloadModelIds(['pack-6-langs'], true)">Tải trọn bộ 6 ngôn ngữ (211 MB)</button>
        <button class="btn btn-ghost" style="height:34px;" onclick="openSettingsTab('models')">Mở Kho Model AI</button>
      </div>
    </div>

    <div id="spotlight" class="spotlight">
      <div>
        <div class="spot-head">
          <span id="spot-state" class="spot-status">
            <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 10v3"/><path d="M6 6v11"/><path d="M10 3v18"/><path d="M14 8v7"/><path d="M18 5v13"/><path d="M22 10v3"/></svg>
            <span>Sẵn sàng phiên dịch</span>
          </span>
          <span style="display:inline-flex;align-items:center;gap:8px;flex-wrap:wrap;">
            <button id="btn-spot-pace" class="spot-pace-btn" onclick="cycleSpotPace()" title="Chỉnh tốc độ nhả chữ chuẩn đọc mắt người">
              <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/></svg>
              <span>Nhịp: Chuẩn 20 CPS</span>
            </button>
            <span class="spot-pair">
              <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m5 8 6 6"/><path d="m4 14 6-6 2-3"/><path d="M2 5h12"/><path d="M7 2h1"/><path d="m22 22-5-10-5 10"/><path d="M14 18h6"/></svg>
              <span id="spot-pair">Tiếng Việt → Tiếng Anh</span>
            </span>
          </span>
        </div>
        <div id="spot-prev" class="spot-prev"></div>
        <div id="spot-src" class="spot-src">Chọn nguồn âm thanh bên trái rồi bấm "Bắt đầu dịch" để phiên dịch trực tiếp.</div>
        <div class="spot-divider"></div>
        <div id="spot-mt" class="spot-mt"></div>
        <div id="spot-terms" class="term-row"></div>
      </div>
      <div id="spot-live" class="spot-live">
        <div class="spot-live-tag">
          <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9"/><path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5"/><circle cx="12" cy="12" r="2"/><path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5"/><path d="M19.1 4.9C23 8.8 23 15.1 19.1 19"/></svg>
          <span>Đang nghe câu tiếp theo</span>
        </div>
        <div id="spot-live-src" class="spot-live-src"></div>
        <div id="spot-live-mt" class="spot-live-mt"></div>
      </div>
    </div>

    <section class="card">
      <div class="hist-bar">
        <div class="tab-strip" role="tablist" aria-label="Chế độ xem phiên dịch">
          <button id="tab-transcript" class="tab-btn active" onclick="setHistTab('transcript')">
            <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 9a2 2 0 0 1-2 2H6l-4 4V4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2z"/><path d="M18 9h2a2 2 0 0 1 2 2v11l-4-4h-6a2 2 0 0 1-2-2v-1"/></svg>
            <span>Bản dịch (<span id="hist-count">0</span>)</span>
          </button>
          <button id="tab-summary" class="tab-btn mobile-sum-tab" onclick="setHistTab('summary')">
            <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="8" height="4" x="8" y="2" rx="1" ry="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><path d="M12 11h4"/><path d="M12 16h4"/><path d="M8 11h.01"/><path d="M8 16h.01"/></svg>
            <span>Tóm tắt</span>
          </button>
        </div>
        <div class="hist-actions">
          <a id="exp-md" class="btn btn-ghost" href="/api/export?format=md" download>
            <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/></svg>
            <span>Biên bản</span>
          </a>
          <a id="exp-srt" class="btn btn-ghost" href="/api/export?format=srt" download>
            <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="14" x="3" y="5" rx="2" ry="2"/><path d="M7 15h4M15 15h2M7 11h2M13 11h4"/></svg>
            <span>Phụ đề</span>
          </a>
          <a id="exp-csv" class="btn btn-ghost" href="/api/export?format=csv" download>
            <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v18"/><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/><path d="M3 15h18"/></svg>
            <span>Excel</span>
          </a>
          <button class="btn btn-ghost" onclick="clearAll()">
            <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/></svg>
            <span>Xóa</span>
          </button>
        </div>
      </div>
      <div id="filter-row" class="filter-row">
        <button id="flt-all" class="filter-pill active" onclick="setHistFilter('all')">
          <span>Tất cả (<span id="cnt-all">0</span>)</span>
        </button>
        <button id="flt-key" class="filter-pill" onclick="setHistFilter('key')">
          <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg>
          <span>Ý chính (<span id="cnt-key">0</span>)</span>
        </button>
        <button id="flt-q" class="filter-pill" onclick="setHistFilter('q')">
          <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><path d="M12 17h.01"/></svg>
          <span>Câu hỏi (<span id="cnt-q">0</span>)</span>
        </button>
      </div>
      <div id="hist-list" class="hist-list"></div>
    </section>
  </section>

  <!-- RIGHT OFFLINE EXTRACTIVE SUMMARY DOCK -->
  <aside id="summary-rail" class="summary-rail">
    <section class="card">
      <div class="card-title" style="margin-bottom:10px;">
        <span class="card-title-l">
          <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="8" height="4" x="8" y="2" rx="1" ry="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><path d="M12 11h4"/><path d="M12 16h4"/><path d="M8 11h.01"/><path d="M8 16h.01"/></svg>
          <span>Tóm tắt phiên họp</span>
        </span>
        <div style="display:flex;align-items:center;gap:6px;">
          <span class="sum-badge-free">Trích xuất Offline · 0đ</span>
          <button class="btn btn-ghost mobile-sum-tab" style="height:26px;padding:0 8px;font-size:11px;" onclick="setHistTab('transcript')">
            <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 19-7-7 7-7"/><path d="M19 12H5"/></svg>
            <span>Quay lại</span>
          </button>
        </div>
      </div>
      <div id="sum-view" class="sum-view"></div>
    </section>
  </aside>
</main>

<!-- MODAL 1: THUẬT NGỮ CHUYÊN NGÀNH (CLEAN, PLAIN LANGUAGE) -->
<div id="terms-modal" class="modal-backdrop" onclick="if(event.target===this)closeModal('terms-modal')">
  <div class="modal-box">
    <div class="modal-head">
      <h3 style="display:inline-flex;align-items:center;gap:8px;">
        <svg class="ic-lg" style="color:var(--accent);" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 7v14"/><path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z"/></svg>
        <span>Thuật ngữ chuyên ngành</span>
      </h3>
      <button class="btn btn-ghost" onclick="closeModal('terms-modal')" aria-label="Đóng">
        <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
        <span>Đóng</span>
      </button>
    </div>

    <label for="sel-domain" style="margin-top:0;">Lĩnh vực buổi nói chuyện</label>
    <select id="sel-domain"></select>

    <div id="brain-domain" class="domain-pill">Tự động nhận diện lĩnh vực</div>
    <div id="brain-topic" style="font-size:12px;color:var(--muted);margin-top:8px;line-height:1.5;">
      Ứng dụng tự nhận diện chuyên ngành trong lúc nghe để dịch đúng thuật ngữ chuyên môn.
    </div>

    <div class="modal-section">
      <div class="sec-title">Thuật ngữ đã áp dụng trong phiên</div>
      <div id="brain-terms" class="terms-wrap"></div>
    </div>

    <div class="modal-section">
      <div class="sec-title">Thêm từ chuyên ngành riêng cho buổi này</div>
      <div style="display:grid;grid-template-columns:1fr 1fr auto;gap:8px;">
        <input id="inp-term-src" placeholder="Từ gốc (VD: mật độ xây dựng)" />
        <input id="inp-term-tgt" placeholder="Cách dịch chuẩn (VD: BCR)" />
        <button class="btn btn-ghost" style="height:38px;" onclick="addCustomTerm()">
          <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/><path d="M12 5v14"/></svg>
          <span>Thêm</span>
        </button>
      </div>
    </div>

    <div class="modal-foot">
      <button class="btn btn-ghost" onclick="resetBrain()">Làm mới danh sách</button>
      <button class="btn btn-primary" style="width:auto;margin-top:0;height:36px;" onclick="closeModal('terms-modal')">Xong</button>
    </div>
  </div>
</div>

<!-- MODAL 2: CÀI ĐẶT & CÔNG CỤ NÂNG CAO (ALL FEATURES KEPT CLEANLY OUT OF THE WAY) -->
<div id="settings-modal" class="modal-backdrop" onclick="if(event.target===this)closeModal('settings-modal')">
  <div class="modal-box">
    <div class="modal-head">
      <h3 style="display:inline-flex;align-items:center;gap:8px;">
        <svg class="ic-lg" style="color:var(--accent);" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>
        <span>Cài đặt DAU Voice</span>
      </h3>
      <button class="btn btn-ghost" onclick="closeModal('settings-modal')" aria-label="Đóng">
        <svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
        <span>Đóng</span>
      </button>
    </div>

    <div class="modal-tabs" role="tablist">
      <button id="stab-general" class="modal-tab active" onclick="switchSettingsTab('general')">Cài đặt chung</button>
      <button id="stab-models" class="modal-tab" onclick="switchSettingsTab('models')">Kho Model AI &amp; Ổ lưu</button>
    </div>

    <div id="spane-general" class="modal-pane">
    <label for="sel-asr" style="margin-top:0;">Chế độ nhận dạng giọng nói</label>
    <select id="sel-asr">
      <option value="tinyasr">Ngoại tuyến 0đ • TinyASR Rust (6 NN chính + Tự nhận diện 78 NN • Apache-2.0)</option>
      <option value="google-cloud-stt">Trực tuyến nhanh (Google Cloud STT — Có phí API)</option>
      <option value="soniox-cloud">Trực tuyến đa ngôn ngữ (Soniox Cloud — Có phí API)</option>
    </select>

    <label for="sel-mt">Chế độ dịch</label>
    <select id="sel-mt">
      <option value="offline-metal">Ngoại tuyến Thông minh — Hy-MT3 1.8B (102 NN • 0đ, Khuyên dùng)</option>
      <option value="offline-gemmax2">Ngoại tuyến GemmaX2-2B — 1 model nhẹ RAM (0đ)</option>
      <option value="offline-hymt7b">Ngoại tuyến HY-MT1.5-7B — Sát nghĩa báo chí (cần GPU rời / Mac 16GB)</option>
      <option value="two-pass-hybrid">Nhanh + Tự chuẩn hóa thuật ngữ (Có phí API Google)</option>
      <option value="cloud-google">Dịch trực tuyến nhanh (Có phí API Google)</option>
    </select>

    <div class="toggle-row">
      <div>
        <strong>Tự chuẩn hóa thuật ngữ chuyên ngành</strong>
        <small>Tự động sửa các từ chuyên môn học thuật sau khi nghe xong câu</small>
      </div>
      <input id="chk-p2" type="checkbox" checked />
    </div>
    <div class="toggle-row">
      <div>
        <strong>Cập nhật thuật ngữ lên màn hình chiếu</strong>
        <small>Tự làm mượt bản dịch trên màn hình chiếu khi có từ chuyên ngành</small>
      </div>
      <input id="chk-led" type="checkbox" checked />
    </div>

    <div class="modal-section">
      <div class="sec-title">Dịch thử câu mẫu</div>
      <div style="display:flex;gap:8px;">
        <input id="txt-test" placeholder="Nhập câu bất kỳ để kiểm tra bản dịch..." value="Đồ án điều chỉnh mật độ xây dựng, hệ số sử dụng đất và bố trí mặt bằng công năng nhằm tối ưu thông gió đối lưu chéo." />
        <button id="btn-test" class="btn btn-ghost" style="height:38px;white-space:nowrap;" onclick="runTestTranslate()">Dịch thử</button>
      </div>
      <div class="chips-wrap">
        <span class="chip" onclick="fillTestLang('vie_Latn','eng_Latn','Đồ án điều chỉnh mật độ xây dựng, hệ số sử dụng đất và bố trí mặt bằng công năng nhằm tối ưu thông gió đối lưu chéo.')">Kiến trúc</span>
        <span class="chip" onclick="fillTestLang('vie_Latn','eng_Latn','Để tránh hiện tượng quá khớp, nhóm nghiên cứu áp dụng lượng tử hóa mô hình và lan truyền ngược trong mạng học tăng cường.')">Công nghệ AI</span>
        <span class="chip" onclick="fillTestLang('vie_Latn','eng_Latn','Nghiên cứu đối chứng ngẫu nhiên mù đôi đánh giá tỷ lệ mắc mới, tiên lượng và phản ứng có hại của thuốc trên 240 bệnh nhân.')">Y khoa</span>
        <span class="chip" onclick="fillTestLang('vie_Latn','eng_Latn','Hợp đồng quy định rõ điều khoản bất khả kháng, quyền sở hữu trí tuệ, giá trị hiện tại ròng và tỷ suất sinh lời nội bộ.')">Kinh tế • Luật</span>
        <span class="chip" onclick="fillTestLang('eng_Latn','vie_Latn','The cantilever beam showed plastic deformation when the bending moment exceeded the threshold reported in our literature review.')">Anh → Việt</span>
        <button id="btn-demo-sci" class="chip" style="border-color:rgba(52,211,153,0.4);color:#6ee7b7;" onclick="runScientificDemo()">Chạy thử 5 lĩnh vực</button>
      </div>
    </div>

    <div class="modal-section">
      <details>
        <summary>Tùy chọn nâng cao (Khóa Google Cloud, Gemini &amp; Thông tin hệ thống)</summary>
        <label for="inp-google-key">Khóa API Google Cloud (Translate v2 &amp; Speech-to-Text)</label>
        <form style="display:flex;gap:8px;" onsubmit="event.preventDefault();saveGoogleKey()">
          <input id="inp-google-key" type="password" autocomplete="off" placeholder="Dán khóa AIza... (để trống nếu muốn tắt khóa Google)" />
          <button type="submit" class="btn btn-ghost" style="height:38px;white-space:nowrap;">Lưu</button>
        </form>
        <div id="google-key-status" style="font-size:11px;color:var(--muted);margin-top:6px;">Chưa gắn khóa Google Cloud (đang dùng ngoại tuyến 0đ)</div>

        <label for="inp-gemini-key" style="margin-top:12px;">Khóa API Gemini (tùy chọn mở rộng thêm từ vựng)</label>
        <form style="display:flex;gap:8px;" onsubmit="event.preventDefault();saveGeminiKey()">
          <input id="inp-gemini-key" type="password" autocomplete="off" placeholder="Để trống để dùng chế độ chuẩn hóa cục bộ miễn phí" />
          <button type="submit" class="btn btn-ghost" style="height:38px;white-space:nowrap;">Lưu</button>
        </form>
        <div id="gemini-status" style="font-size:11px;color:var(--muted);margin-top:6px;">Đang dùng chế độ chuẩn hóa miễn phí trên máy</div>
        <div class="sys-grid">
          <div class="sys-cell">Khởi động<strong id="m-cold">...</strong></div>
          <div class="sys-cell">Bộ nhớ sử dụng<strong id="m-rss">...</strong></div>
          <div class="sys-cell">Dung lượng app<strong id="m-bin">...</strong></div>
          <div class="sys-cell">Bộ xử lý AI<strong id="m-metal">...</strong></div>
        </div>
      </details>
    </div>
    </div>

    <div id="spane-models" class="modal-pane hidden">
      <div class="mm-box">
        <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;">
          <strong style="font-size:13px;">Thư mục lưu Model AI (chống đầy ổ C)</strong>
          <span id="mm-free-gb" class="mm-pill">Còn trống ... GB</span>
        </div>
        <div style="display:flex;gap:8px;margin-top:8px;">
          <input id="inp-models-dir" placeholder="VD: D:\DAU-Voice-Models" />
          <button id="btn-save-dir" class="btn btn-ghost" style="height:40px;white-space:nowrap;" onclick="saveModelsStorageDir()">Đổi thư mục</button>
        </div>
        <label style="display:flex;align-items:center;gap:7px;margin-top:8px;cursor:pointer;font-size:12px;">
          <input id="chk-move-models" type="checkbox" checked style="width:15px;height:15px;accent-color:var(--accent);" />
          <span>Tự động di chuyển các model đã tải sang thư mục mới</span>
        </label>
        <div id="mm-dir-msg" style="font-size:11.5px;color:var(--muted);margin-top:5px;"></div>
      </div>

      <div class="mm-pack">
        <div>
          <strong style="font-size:13.5px;">Gói Nghe 6 ngôn ngữ chính (TinyASR Rust)</strong>
          <div style="font-size:11.5px;color:var(--text-2);margin-top:2px;">Việt, Anh (+ES/IT/PT), Trung, Nhật, Hàn, Pháp (+DE) + Tự nhận diện 78 NN · Tải ~211 MB (giải nén ~245 MB)</div>
        </div>
        <button id="btn-dl-pack6" class="btn btn-primary" style="width:auto;margin-top:0;height:36px;font-size:12.5px;padding:0 14px;" onclick="downloadModelIds(['pack-6-langs'], false)">Tải trọn bộ 6 NN</button>
      </div>

      <div class="mm-box">
        <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;">
          <strong style="font-size:13px;">Ưu tiên bản dịch Offline (Hy-MT3 1.8B)</strong>
          <span id="mm-mt-active" style="font-size:11.5px;color:var(--emerald);font-weight:600;">...</span>
        </div>
        <div class="mm-quant-row">
          <button class="mm-quant-btn" data-q="auto" onclick="setMtQuantPrefer('auto')">Tự động</button>
          <button class="mm-quant-btn" data-q="q4" onclick="setMtQuantPrefer('q4')">Gọn nhẹ Q4_K_M (1,26 GB)</button>
          <button class="mm-quant-btn" data-q="q8" onclick="setMtQuantPrefer('q8')">Chuẩn gốc Q8_0 (1,82 GB)</button>
        </div>
      </div>

      <div class="sec-title">1. Bộ nghe giọng nói Offline (Telegram TinyASR · Apache-2.0)</div>
      <div id="mm-list-asr" class="mm-list"></div>

      <div class="sec-title" style="margin-top:14px;">2. Bộ dịch thuật 102 ngôn ngữ Offline (Tencent Hy-MT3)</div>
      <div id="mm-list-mt" class="mm-list"></div>
    </div>

    <div class="modal-foot">
      <span style="font-size:12px;color:var(--muted);">Thay đổi tự động lưu</span>
      <button class="btn btn-primary" style="width:auto;margin-top:0;height:36px;" onclick="closeModal('settings-modal')">Xong</button>
    </div>
  </div>
</div>

<script>
let isRunning = false;
let langList = [];
let lastSpotId = 0;
let lastBrain = null;
let studioLight = localStorage.getItem('dauvoice_studio_theme_v1') !== 'dark';
let activeHistTab = 'transcript';
let histFilter = 'all';
const histItems = [];
const esc = (s) => String(s || '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

/* 100% Offline Inline Lucide SVG Icon Helper */
const IC = {
  audioLines: '<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 10v3"/><path d="M6 6v11"/><path d="M10 3v18"/><path d="M14 8v7"/><path d="M18 5v13"/><path d="M22 10v3"/></svg>',
  shieldCheck: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12 2 2 4-4"/></svg>',
  cloud: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/></svg>',
  moon: '<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>',
  sun: '<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/></svg>',
  play: '<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 3 20 12 6 21 6 3"/></svg>',
  square: '<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="5" y="5" rx="2"/></svg>',
  gauge: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/></svg>',
  radio: '<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9"/><path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5"/><circle cx="12" cy="12" r="2"/><path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5"/><path d="M19.1 4.9C23 8.8 23 15.1 19.1 19"/></svg>',
  checkCircle: '<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/></svg>',
  sparkles: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/><path d="M20 3v4"/><path d="M22 5h-4"/></svg>',
  star: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg>',
  helpCircle: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><path d="M12 17h.01"/></svg>',
  copy: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>',
  check: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>',
  download: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" x2="12" y1="15" y2="3"/></svg>',
  clock: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/></svg>',
  hash: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="4" x2="20" y1="9" y2="9"/><line x1="4" x2="20" y1="15" y2="15"/><line x1="10" x2="8" y1="3" y2="21"/><line x1="16" x2="14" y1="3" y2="21"/></svg>',
  cpu: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="16" height="16" x="4" y="4" rx="2"/><rect width="6" height="6" x="9" y="9" rx="1"/><path d="M15 2v2"/><path d="M15 20v2"/><path d="M2 15h2"/><path d="M2 9h2"/><path d="M20 15h2"/><path d="M20 9h2"/><path d="M9 2v2"/><path d="M9 20v2"/></svg>',
  alertTriangle: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>',
  speech: '<svg class="ic-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8.8 20v-4.1l1.9.2a2.3 2.3 0 0 0 2.164-2.1V8.3A5.37 5.37 0 0 0 2 8.25c0 2.8.656 3.054 1 4.55a5.77 5.77 0 0 1 .029 2.758L2 20"/><path d="M19.8 17.8a7.5 7.5 0 0 0 .003-10.603"/><path d="M17 15a3.5 3.5 0 0 0-.025-4.975"/></svg>',
  chevronDown: '<svg class="ic cselect-chev" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>',
  checkOpt: '<svg class="cselect-opt-chk" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>',
};

const ROOM_ID = new URLSearchParams(location.search).get('room') || 'default';
function roomQs(prefix = '?') {
  return ROOM_ID === 'default' ? '' : `${prefix}room=${encodeURIComponent(ROOM_ID)}`;
}
function roomUrl(path) {
  return path + roomQs(path.includes('?') ? '&' : '?');
}
function getRoomPin() {
  return sessionStorage.getItem('dau_room_pin_' + ROOM_ID) || '';
}
async function roomFetch(path, opts = {}) {
  const url = roomUrl(path);
  const makeHeaders = () => {
    const h = { ...(opts.headers || {}) };
    const pin = getRoomPin();
    if (pin) h['X-Room-Pin'] = pin;
    return h;
  };
  let res = await fetch(url, { ...opts, headers: makeHeaders() });
  if (res.status === 403) {
    try {
      const peek = await res.clone().json();
      if (peek && peek.pin_required) {
        const entered = prompt('Phòng này có khóa chủ tọa.\nVui lòng nhập mã PIN để điều khiển:');
        if (entered && entered.trim()) {
          sessionStorage.setItem('dau_room_pin_' + ROOM_ID, entered.trim());
          res = await fetch(url, { ...opts, headers: makeHeaders() });
        }
      }
    } catch (_) {}
  }
  return res;
}

function formatTermHtml(label) {
  const s = String(label || '');
  const idx = s.indexOf(' → ');
  if (idx >= 0) {
    return `<span class="t-src">${esc(s.slice(0, idx))}</span><span class="t-arr">→</span><span class="t-tgt">${esc(s.slice(idx + 3))}</span>`;
  }
  return esc(s);
}

/* Custom Dropdown Select Engine (syncs seamlessly with native <select>) */
const customSelectMap = new Map();
function closeAllCustomSelects(except) {
  customSelectMap.forEach((ctrl, sel) => {
    if (sel !== except) ctrl.wrap.classList.remove('open', 'open-up');
  });
}
function refreshCustomSelect(sel) {
  if (!sel) return;
  const ctrl = customSelectMap.get(sel);
  if (!ctrl) return;
  const { btnVal, menu, wrap } = ctrl;
  const opts = Array.from(sel.options || []);
  const curOpt = opts.find(o => o.value === sel.value) || opts[0];
  btnVal.textContent = curOpt ? curOpt.textContent : '';
  const isLongMenu = sel.id === 'sel-asr' || sel.id === 'sel-mt' || sel.id === 'sel-domain' || sel.id === 'sel-dev';
  menu.innerHTML = '';
  opts.forEach(o => {
    const item = document.createElement('button');
    item.type = 'button';
    item.className = 'cselect-opt' + (isLongMenu ? ' wrap-opt' : '') + (o.value === sel.value ? ' selected' : '');
    item.dataset.value = o.value;
    item.innerHTML = `<span class="cselect-opt-lbl">${esc(o.textContent)}</span>${IC.checkOpt}`;
    item.addEventListener('click', (ev) => {
      ev.stopPropagation();
      const changed = sel.value !== o.value;
      sel.value = o.value;
      refreshCustomSelect(sel);
      wrap.classList.remove('open', 'open-up');
      if (changed) sel.dispatchEvent(new Event('change', { bubbles: true }));
    });
    menu.appendChild(item);
  });
}
function refreshAllCustomSelects() {
  customSelectMap.forEach((_, sel) => refreshCustomSelect(sel));
}
function initCustomSelects() {
  document.querySelectorAll('select').forEach(sel => {
    if (customSelectMap.has(sel)) return;
    sel.classList.add('cselect-native');
    const wrap = document.createElement('div');
    wrap.className = 'cselect' + (sel.id === 'sel-tgt' ? ' align-right' : '');
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'cselect-btn';
    btn.setAttribute('aria-haspopup', 'listbox');
    btn.innerHTML = `<span class="cselect-val"></span>${IC.chevronDown}`;
    const menu = document.createElement('div');
    menu.className = 'cselect-menu';
    menu.setAttribute('role', 'listbox');

    sel.parentNode.insertBefore(wrap, sel);
    wrap.appendChild(sel);
    wrap.appendChild(btn);
    wrap.appendChild(menu);

    btn.addEventListener('click', (ev) => {
      ev.stopPropagation();
      const wasOpen = wrap.classList.contains('open');
      closeAllCustomSelects(sel);
      if (!wasOpen) {
        const rect = btn.getBoundingClientRect();
        const spaceBelow = window.innerHeight - rect.bottom;
        wrap.classList.toggle('open-up', spaceBelow < 250 && rect.top > spaceBelow);
        wrap.classList.add('open');
        const active = menu.querySelector('.cselect-opt.selected');
        if (active) active.scrollIntoView({ block: 'nearest' });
      } else {
        wrap.classList.remove('open', 'open-up');
      }
    });
    btn.addEventListener('keydown', (ev) => {
      const opts = Array.from(sel.options || []);
      if (!opts.length) return;
      if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') {
        ev.preventDefault();
        const idx = Math.max(0, opts.findIndex(o => o.value === sel.value));
        const next = Math.max(0, Math.min(opts.length - 1, idx + (ev.key === 'ArrowDown' ? 1 : -1)));
        if (next !== idx) {
          sel.value = opts[next].value;
          refreshCustomSelect(sel);
          sel.dispatchEvent(new Event('change', { bubbles: true }));
        }
      } else if (ev.key === 'Escape') {
        wrap.classList.remove('open', 'open-up');
      }
    });

    const btnVal = btn.querySelector('.cselect-val');
    customSelectMap.set(sel, { wrap, btn, btnVal, menu });
    sel.addEventListener('change', () => refreshCustomSelect(sel));
    refreshCustomSelect(sel);
  });
}
document.addEventListener('click', () => closeAllCustomSelects(null));

function setSpotState(iconKey, text) {
  const el = document.getElementById('spot-state');
  if (el) el.innerHTML = `${IC[iconKey] || IC.audioLines}<span>${esc(text)}</span>`;
}

let wavePhase = 0;
function updateVoiceWave(rmsLevel) {
  const wrap = document.getElementById('voice-wave');
  const tag = document.getElementById('vu-level-tag');
  if (!wrap) return;
  const bars = wrap.children;
  const raw = Math.max(0, Math.min(1, Number(rmsLevel || 0) * 7.5));
  const curved = raw > 0.02 ? Math.pow(raw, 0.65) : 0;
  wavePhase += 0.65;
  const shape = [0.38, 0.58, 0.78, 0.94, 1.0, 0.92, 0.92, 1.0, 0.94, 0.78, 0.58, 0.38];
  for (let i = 0; i < bars.length; i++) {
    if (!isRunning || curved < 0.03) {
      bars[i].style.height = '5px';
    } else {
      const ripple = 0.62 + 0.38 * Math.sin(wavePhase + i * 0.92);
      const px = Math.max(5, Math.min(28, Math.round(5 + curved * 23 * shape[i] * ripple)));
      bars[i].style.height = px + 'px';
    }
  }
  if (tag) {
    if (!isRunning) tag.textContent = 'Chờ âm thanh';
    else if (raw < 0.03) tag.textContent = 'Yên tĩnh';
    else tag.textContent = `Tín hiệu ${Math.min(100, Math.round(raw * 100))}%`;
  }
}

function applyStudioTheme() {
  document.body.classList.toggle('light', studioLight);
  const btn = document.getElementById('btn-studio-theme');
  if (btn) {
    btn.innerHTML = studioLight
      ? `${IC.moon}<span>Nền tối</span>`
      : `${IC.sun}<span>Nền sáng</span>`;
  }
}
function toggleStudioTheme() {
  studioLight = !studioLight;
  localStorage.setItem('dauvoice_studio_theme_v1', studioLight ? 'light' : 'dark');
  applyStudioTheme();
}
function updateModePill() {
  const pill = document.getElementById('mode-pill');
  const asr = document.getElementById('sel-asr') ? document.getElementById('sel-asr').value : 'zipformer-vi';
  const mt = document.getElementById('sel-mt') ? document.getElementById('sel-mt').value : 'offline-metal';
  if (!pill) return;
  const isAllOffline = (asr !== 'google-cloud-stt' && asr !== 'soniox-cloud') && mt.startsWith('offline-');
  pill.classList.toggle('cloud', !isAllOffline);
  pill.innerHTML = isAllOffline
    ? `${IC.shieldCheck}<span>100% Ngoại tuyến · 0đ</span>`
    : `${IC.cloud}<span>Chế độ Cloud API</span>`;
}

function loadMarks() {
  try {
    return JSON.parse(sessionStorage.getItem('auravoice_marks') || '{}') || {};
  } catch (_) {
    return {};
  }
}
let entryMarks = loadMarks();
function saveMarks() {
  try { sessionStorage.setItem('auravoice_marks', JSON.stringify(entryMarks)); } catch (_) {}
}
function getMark(id) {
  return entryMarks[String(id)] || { key: false, q: false };
}
function toggleMark(id, kind) {
  const k = String(id);
  const cur = { ...getMark(k) };
  cur[kind] = !cur[kind];
  if (!cur.key && !cur.q) delete entryMarks[k];
  else entryMarks[k] = cur;
  saveMarks();
  paintHistory();
}
function setHistTab(tab) {
  activeHistTab = tab;
  document.getElementById('tab-transcript').classList.toggle('active', tab === 'transcript');
  const sumBtn = document.getElementById('tab-summary');
  if (sumBtn) sumBtn.classList.toggle('active', tab === 'summary');
  document.body.classList.toggle('narrow-sum', tab === 'summary');
  renderSummary();
}
function setHistFilter(f) {
  histFilter = f;
  ['all', 'key', 'q'].forEach(k => {
    const b = document.getElementById('flt-' + k);
    if (b) b.classList.toggle('active', f === k);
  });
  paintHistory();
}

function openModal(id) { document.getElementById(id).classList.add('open'); }
function closeModal(id) {
  document.getElementById(id).classList.remove('open');
  if (id === 'settings-modal') stopModelPoll();
}
function switchSettingsTab(tab) {
  const isModels = tab === 'models';
  const tg = document.getElementById('stab-general');
  const tm = document.getElementById('stab-models');
  const pg = document.getElementById('spane-general');
  const pm = document.getElementById('spane-models');
  if (tg) tg.classList.toggle('active', !isModels);
  if (tm) tm.classList.toggle('active', isModels);
  if (pg) pg.classList.toggle('hidden', isModels);
  if (pm) pm.classList.toggle('hidden', !isModels);
  if (isModels) refreshModelsStatus();
  else stopModelPoll();
}
function openSettingsTab(tab) {
  openModal('settings-modal');
  switchSettingsTab(tab || 'general');
}
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { closeAllCustomSelects(null); closeModal('terms-modal'); closeModal('settings-modal'); }
});

let modelPollTimer = null;
function stopModelPoll() {
  if (modelPollTimer) { clearInterval(modelPollTimer); modelPollTimer = null; }
}
function renderModelRow(it) {
  const p = it.progress;
  const active = p && (p.state === 'queued' || p.state === 'downloading' || p.state === 'extracting');
  const pill = it.installed
    ? `<span class="mm-pill">Đã tải · ${it.actual_mb} MB</span>`
    : `<span class="mm-pill missing">${it.download_mb} MB</span>`;
  let actionBtn = '';
  if (active) {
    actionBtn = `<button class="btn btn-ghost" style="height:30px;font-size:11.5px;" disabled>${Math.round(p.percent || 0)}%</button>`;
  } else if (it.installed) {
    actionBtn = `<button class="btn btn-ghost" style="height:30px;font-size:11.5px;color:var(--danger);" onclick="deleteModelId('${esc(it.id)}')">Xóa</button>`;
  } else {
    actionBtn = `<button class="btn btn-ghost" style="height:30px;font-size:11.5px;color:var(--accent);border-color:rgba(99,102,241,0.35);" onclick="downloadModelIds(['${esc(it.id)}'], false)">Tải về</button>`;
  }
  const progHtml = active || (p && p.state === 'error')
    ? `<div class="mm-bar-wrap"><div class="mm-bar-fill" style="width:${Math.max(2, Math.min(100, Number(p.percent || 0)))}%"></div></div>
       <div class="mm-prog-txt" style="${p.state === 'error' ? 'color:var(--danger);' : ''}">${esc(p.message || '')}</div>`
    : '';
  return `<div class="mm-row">
    <div class="mm-row-top">
      <div class="mm-info">
        <div class="mm-title">${esc(it.title_vi)}</div>
        <div class="mm-sub">${esc(it.subtitle_vi)}</div>
      </div>
      <div class="mm-actions">${pill}${actionBtn}</div>
    </div>
    ${progHtml}
  </div>`;
}
async function refreshModelsStatus() {
  try {
    const r = await fetch('/api/models/status').then(x => x.json());
    if (!r.ok) return;
    const freeEl = document.getElementById('mm-free-gb');
    if (freeEl) freeEl.textContent = `Còn trống ${Number(r.disk_free_gb || 0).toFixed(1)} GB`;
    const dirInp = document.getElementById('inp-models-dir');
    if (dirInp && document.activeElement !== dirInp) dirInp.value = r.models_root || '';
    const mtAct = document.getElementById('mm-mt-active');
    if (mtAct) mtAct.textContent = r.metal_mt_model || 'Chưa tải model dịch';
    const mMetal = document.getElementById('m-metal');
    if (mMetal) mMetal.textContent = r.metal_mt_model || 'Chưa cài';
    const pref = String(r.mt_quant_prefer || 'auto').toLowerCase();
    document.querySelectorAll('.mm-quant-btn').forEach(b => {
      b.classList.toggle('active', b.dataset.q === pref);
    });
    const items = r.items || [];
    const asrEl = document.getElementById('mm-list-asr');
    const mtEl = document.getElementById('mm-list-mt');
    if (asrEl) asrEl.innerHTML = items.filter(x => x.group === 'asr').map(renderModelRow).join('');
    if (mtEl) mtEl.innerHTML = items.filter(x => x.group === 'mt').map(renderModelRow).join('');

    const all6Done = items.filter(x => x.required_for_core6).every(x => x.installed);
    const packBtn = document.getElementById('btn-dl-pack6');
    if (packBtn) {
      packBtn.textContent = all6Done ? 'Đã cài đủ 6 ngôn ngữ' : (r.any_downloading ? 'Đang tải...' : 'Tải trọn bộ 6 NN');
      packBtn.disabled = all6Done || !!r.any_downloading;
    }
    const banner = document.getElementById('missing-models-banner');
    if (banner) banner.classList.toggle('show', !r.has_any_tinyasr);

    if (r.any_downloading) {
      if (!modelPollTimer) modelPollTimer = setInterval(refreshModelsStatus, 800);
    } else {
      stopModelPoll();
    }
  } catch (_) {}
}
async function downloadModelIds(ids, openTab) {
  if (openTab) openSettingsTab('models');
  const r = await fetch('/api/models/download', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ ids }),
  }).then(x => x.json());
  if (!r.ok) {
    alert(r.error || 'Không thể bắt đầu tải model.');
    return;
  }
  await refreshModelsStatus();
  if (!modelPollTimer) modelPollTimer = setInterval(refreshModelsStatus, 800);
}
async function deleteModelId(id) {
  if (!confirm('Xóa file model này để giải phóng ổ đĩa? Bạn luôn có thể tải lại 1-click sau này.')) return;
  const r = await fetch('/api/models/delete', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ id }),
  }).then(x => x.json());
  if (!r.ok) alert(r.error || 'Không thể xóa model.');
  await refreshModelsStatus();
}
async function saveModelsStorageDir() {
  const dir = (document.getElementById('inp-models-dir').value || '').trim();
  const moveExisting = !!document.getElementById('chk-move-models').checked;
  const msg = document.getElementById('mm-dir-msg');
  const btn = document.getElementById('btn-save-dir');
  if (!dir) return;
  if (btn) btn.disabled = true;
  if (msg) msg.textContent = moveExisting ? 'Đang kiểm tra ổ đĩa & di chuyển model...' : 'Đang kiểm tra thư mục mới...';
  try {
    const r = await fetch('/api/models/storage', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ models_dir: dir, move_existing: moveExisting }),
    }).then(x => x.json());
    if (!r.ok) {
      if (msg) { msg.style.color = 'var(--danger)'; msg.textContent = r.error || 'Không đổi được thư mục.'; }
    } else {
      if (msg) {
        msg.style.color = 'var(--emerald)';
        msg.textContent = `Đã chuyển sang ${r.models_root} (đã di chuyển ${r.moved_files || 0} file).`;
      }
      await refreshModelsStatus();
    }
  } finally {
    if (btn) btn.disabled = false;
  }
}
async function setMtQuantPrefer(prefer) {
  const r = await fetch('/api/models/mt-quant', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ prefer }),
  }).then(x => x.json());
  if (!r.ok) alert(r.error || 'Không chuyển được bản lượng tử hóa.');
  await refreshModelsStatus();
}

let lastDetectedLang = '';

function langName(code) {
  if (code === 'auto') return 'Tự nhận diện';
  const f = langList.find(l => l.code === code);
  return f ? f.label_vi : code;
}
function updatePairLabel() {
  const srcVal = document.getElementById('sel-src').value;
  const tgtVal = document.getElementById('sel-tgt').value;
  const srcLbl = (srcVal === 'auto' && isRunning && lastDetectedLang && lastDetectedLang !== 'auto')
    ? `Tự nhận diện (${langName(lastDetectedLang)})`
    : langName(srcVal);
  document.getElementById('spot-pair').textContent = `${srcLbl} → ${langName(tgtVal)}`;
}

function swapLanguages() {
  const srcEl = document.getElementById('sel-src');
  const tgtEl = document.getElementById('sel-tgt');
  if (srcEl.value === 'auto') return;
  const tmp = srcEl.value;
  srcEl.value = tgtEl.value;
  tgtEl.value = tmp;
  refreshAllCustomSelects();
  updatePairLabel();
  syncSettings();
}

function cleanDeviceName(raw) {
  const s = String(raw || '');
  if (s.includes('ScreenCaptureKit') || s.includes('Âm thanh máy')) return 'Âm thanh máy tính';
  return s.replace(/\s*\(\d+\s*Hz.*?\)/i, '');
}

function renderBrain(brain) {
  if (!brain) return;
  lastBrain = brain;
  const dom = brain.detected_domain || 'Tự động nhận diện lĩnh vực';
  document.getElementById('brain-domain').textContent = dom.replace(/\s*\(0% Slide\)\.{0,3}/gi, '');
  const terms = [...(brain.custom_terms || []), ...(brain.auto_terms || [])];
  const badge = document.getElementById('nav-term-count');
  badge.textContent = String(terms.length);
  badge.classList.toggle('empty', terms.length === 0);

  document.getElementById('brain-terms').innerHTML = terms.length
    ? terms.map(([s, t]) => `<span class="term-pill">${formatTermHtml(`${s} → ${t}`)}</span>`).join('')
    : '<span style="font-size:12px;color:var(--muted)">Chưa có thuật ngữ chuyên ngành nào được ghi nhận trong phiên này.</span>';
  renderSummary();
}

function renderAudienceStats(total) {
  document.getElementById('qr-total').textContent = `${total} đang tham gia`;
}

function fmtDur(sec) {
  const s = Math.max(0, Math.floor(sec || 0));
  const m = String(Math.floor(s / 60)).padStart(2, '0');
  const r = String(s % 60).padStart(2, '0');
  return `${m}:${r}`;
}

function renderUsage(u) {
  if (!u) return;
  const usd = Number(u.total_usd || 0);
  const usdEl = document.getElementById('u-usd');
  usdEl.textContent = '$' + usd.toFixed(4);
  usdEl.classList.toggle('free', usd === 0);
  document.getElementById('u-vnd').textContent = usd === 0
    ? 'Miễn phí 100%'
    : '~' + Number(u.total_vnd || 0).toLocaleString('vi-VN') + ' đ';

  const gemTok = Number(u.gemini_tokens || 0);
  const metalTok = Number(u.local_metal_tokens || 0);
  const cloudTok = Number(u.total_tokens || 0);
  const tokLbl = document.getElementById('u-tok-lbl');
  if (cloudTok > 0 || gemTok > 0) {
    if (tokLbl) tokLbl.textContent = 'Token Cloud API';
    document.getElementById('u-tok').textContent = cloudTok.toLocaleString('vi-VN');
  } else {
    if (tokLbl) tokLbl.textContent = 'Token GPU máy';
    document.getElementById('u-tok').textContent = metalTok.toLocaleString('vi-VN');
  }
  document.getElementById('u-chars').textContent = Number(u.translate_chars || 0).toLocaleString('vi-VN') + ' ký tự dịch';
  const sttUsd = Number(u.stt_usd || 0);
  const trUsd = Number(u.translate_usd || 0);
  document.getElementById('u-stt').textContent = sttUsd === 0
    ? `${fmtDur(u.stt_seconds)} · 0đ`
    : `${fmtDur(u.stt_seconds)} · $${sttUsd.toFixed(4)}`;
  document.getElementById('u-tr').textContent = trUsd === 0
    ? `${Number(u.translate_calls || 0)} lượt · 0đ`
    : `${Number(u.translate_calls || 0)} lượt · $${trUsd.toFixed(4)}`;
  if (gemTok > 0) {
    document.getElementById('u-ai').textContent = `${gemTok.toLocaleString('vi-VN')} tok · $${Number(u.gemini_usd || 0).toFixed(4)}`;
  } else if (metalTok > 0) {
    document.getElementById('u-ai').textContent = `${metalTok.toLocaleString('vi-VN')} tok (0đ máy)`;
  } else {
    document.getElementById('u-ai').textContent = 'Miễn phí trên máy';
  }
}

async function resetUsage() {
  const r = await roomFetch('/api/usage/reset', { method: 'POST' }).then(x => x.json());
  if (r.usage) renderUsage(r.usage);
}

const SUMMARY_STOPWORDS = new Set([
  // Vietnamese common function/filler words
  'của','và','các','những','trong','cho','với','như','này','khi','một','được','để','là','từ','trên','theo','về',
  'đã','sẽ','thì','rằng','bạn','mình','chúng','nhưng','hoặc','cũng','đang','không','chỉ','nên','phải','đây','đó',
  'nào','vậy','thế','vì','nếu','hay','rất','hơn','nhất','lại','còn','đều','mọi','người','việc','cách','phần','câu',
  'hôm','nay','bữa','kiểu','luôn','xong','rồi','thôi','nhé','nha','đấy','chứ','làm','nói','biết','thấy','dùng','vào',
  'lên','xuống','qua','đến','tới','tại','bởi','giữa','sau','trước','nhiều','ít','khác','nhau','cùng','tất','cả','nữa',
  // English common words, verbs, numbers, filler & discourse words
  'the','and','for','that','this','with','from','are','was','were','into','have','has','had','not','but','can','will',
  'you','your','yours','they','them','their','theirs','our','ours','she','her','his','its','who','whom','whose',
  'what','when','where','which','while','why','how','there','here','then','than','these','those','also','just','only',
  'very','really','actually','basically','currently','already','still','even','ever','never','always','often','maybe',
  'about','after','before','between','through','under','over','above','below','around','without','within','against',
  'during','until','since','because','although','though','however','therefore','instead','otherwise','whether',
  'being','been','does','doing','done','did','could','would','should','might','must','shall','able','cannot',
  'one','two','three','four','five','six','seven','eight','nine','ten','first','second','third','last','next',
  'same','other','another','different','separate','several','many','much','more','most','some','such','each','every',
  'both','either','neither','none','nothing','something','anything','everything','someone','anyone','everyone',
  'make','makes','made','making','using','used','use','uses','need','needs','needed','want','wants','wanted',
  'take','takes','took','taken','give','gives','gave','given','keep','keeps','kept','find','finds','found',
  'show','shows','showed','shown','tell','tells','told','know','knows','knew','known','think','thinks','thought',
  'look','looks','looked','looking','come','comes','came','coming','going','goes','went','gone','start','starts',
  'work','works','worked','working','mean','means','meant','said','says','saying','call','called','continue','continues',
  'learn','learned','learning','share','shared','sharing','push','pushed','create','created','creating','easily','well',
  'way','ways','method','methods','thing','things','time','times','part','parts','kind','sort','case','point','right',
  'back','down','away','today','video','mentioned','beginning','whole','little','great','good','best','better','really'
]);

function isQuestionItem(it) {
  if (getMark(it.id).q) return true;
  const src = String(it.refined_source || it.source_text || '').trim();
  const mt = String(it.translation || '').trim();
  if (!src && !mt) return false;
  if (/[?？]/.test(src) || /[?？]/.test(mt)) return true;
  if (/(?:^|[,;.\s])(?:tại sao|vì sao|làm thế nào|làm sao để|bao nhiêu|ở đâu|khi nào thì|có phải\b.*\bkhông)(?:\s|$)/i.test(src)) return true;
  if (/(?:được không|phải không|đúng không|là gì|như thế nào)\s*$/i.test(src)) return true;
  if (/(?:^|[.!]\s+)(?:what|why|how|who|where|when|which)\s+(?:is|are|was|were|do|does|did|can|could|should|would|will|has|have|had)\b/i.test(mt)) return true;
  if (/(?:^|[.!]\s+)(?:is|are|was|were|do|does|did|can|could|should|would|will)\s+(?:it|this|that|there|we|you|they|anyone)\b/i.test(mt)) return true;
  return false;
}

function tokenizeClean(text) {
  return String(text || '')
    .toLowerCase()
    .replace(/['’]s\b/g, '')
    .replace(/[^\p{L}\p{N}\s-]/gu, ' ')
    .split(/\s+/)
    .filter(w => w.length >= 3 && !SUMMARY_STOPWORDS.has(w) && !/^\d+$/.test(w));
}

function buildSummaryData() {
  const dom = (lastBrain && lastBrain.detected_domain)
    ? String(lastBrain.detected_domain).replace(/\s*\(0% Slide\)\.{0,3}/gi, '')
    : 'Tổng quát';
  const brainTerms = lastBrain
    ? [...(lastBrain.custom_terms || []), ...(lastBrain.auto_terms || [])].map(([s, t]) => ({ label: `${s} → ${t}`, isTerm: true, key: s.toLowerCase() }))
    : [];

  // Score proper nouns / technical acronyms + clean TF-IDF keywords
  const docCount = Math.max(1, histItems.length);
  const tf = new Map();
  const df = new Map();
  const displayCase = new Map();
  const entityBoost = new Map();

  for (const it of histItems) {
    const rawMt = String(it.translation || '');
    const rawSrc = String(it.refined_source || it.source_text || '');
    const combined = `${rawMt} ${rawSrc}`;

    // Detect technical acronyms (AI, BIM, API, GPU) & CamelCase / proper nouns (ChatGPT, Codex, Revit)
    const entMatches = combined.match(/\b(?:[A-Z]{2,8}|[A-Z][a-z]+[A-Z][A-Za-z0-9]*)\b/g) || [];
    for (const em of entMatches) {
      const low = em.toLowerCase();
      if (SUMMARY_STOPWORDS.has(low) || low.length < 2) continue;
      displayCase.set(low, em);
      entityBoost.set(low, (entityBoost.get(low) || 0) + 3.5);
    }
    // Mid-sentence capitalized proper nouns
    const capMatches = rawMt.replace(/^[A-Z][a-z]+/, '').match(/(?:(?<=[,;:\s])[A-Z][a-z]{2,}(?:\s+[A-Z][a-z]{2,})?)/g) || [];
    for (const cm of capMatches) {
      const low = cm.toLowerCase();
      if (SUMMARY_STOPWORDS.has(low) || low.length < 3) continue;
      if (!displayCase.has(low)) displayCase.set(low, cm);
      entityBoost.set(low, (entityBoost.get(low) || 0) + 1.8);
    }

    const tokens = tokenizeClean(rawMt);
    const seen = new Set();
    for (const w of tokens) {
      if (w.length < 4 && !entityBoost.has(w)) continue;
      tf.set(w, (tf.get(w) || 0) + 1);
      if (!seen.has(w)) {
        seen.add(w);
        df.set(w, (df.get(w) || 0) + 1);
      }
    }
  }

  const scoredWords = [];
  const allCand = new Set([...tf.keys(), ...entityBoost.keys()]);
  for (const w of allCand) {
    const count = tf.get(w) || 0;
    const boost = entityBoost.get(w) || 0;
    if (count < 2 && boost < 3.5) continue;
    const idf = Math.log((docCount + 1) / ((df.get(w) || 1) + 0.5)) + 1;
    const score = count * idf + boost;
    scoredWords.push({ label: displayCase.get(w) || w, key: w, score, isTerm: false });
  }
  scoredWords.sort((a, b) => b.score - a.score);

  const usedKeys = new Set();
  const keywords = [];
  for (const bt of brainTerms.slice(0, 6)) {
    if (usedKeys.has(bt.key)) continue;
    usedKeys.add(bt.key);
    keywords.push(bt);
  }
  for (const item of scoredWords) {
    if (keywords.length >= 8) break;
    if (usedKeys.has(item.key)) continue;
    usedKeys.add(item.key);
    keywords.push({ label: item.label, isTerm: false });
  }
  const extraTermCount = Math.max(0, brainTerms.length - 6);

  const keyItems = histItems.filter(it => getMark(it.id).key);
  const qItems = histItems.filter(it => isQuestionItem(it));

  // Extractive TF-IDF salience for each 5-sentence chapter
  const termLower = brainTerms.map(x => x.key);
  const chapters = [];
  for (let i = 0; i < histItems.length; i += 5) {
    const slice = histItems.slice(i, i + 5);
    let best = slice[0], bestScore = -1e9;
    for (const it of slice) {
      const mtText = String(it.translation || '');
      const fullText = `${it.refined_source || it.source_text || ''} ${mtText}`;
      const toks = tokenizeClean(mtText);
      let tfidfSum = 0;
      for (const w of new Set(toks)) {
        const idf = Math.log((docCount + 1) / ((df.get(w) || 1) + 0.5)) + 1;
        tfidfSum += idf + (entityBoost.has(w) ? 1.5 : 0);
      }
      let sc = toks.length ? (tfidfSum / Math.sqrt(toks.length)) : 0;
      if (mtText.length < 28) sc -= 4;
      if (mtText.length >= 45 && mtText.length <= 220) sc += 2.5;
      if (getMark(it.id).key) sc += 30;
      if (/\d/.test(fullText)) sc += 2.2;
      if (it.is_refined && it.refine_changed) sc += 3.5;
      for (const tl of termLower) {
        if (tl && fullText.toLowerCase().includes(tl)) sc += 5;
      }
      if (sc > bestScore) { bestScore = sc; best = it; }
    }
    const tStart = slice[0].timestamp || '';
    const tEnd = slice[slice.length - 1].timestamp || '';
    chapters.push({
      idx: chapters.length + 1,
      range: tStart && tEnd && tStart !== tEnd ? `${tStart} – ${tEnd}` : (tStart || `${i + 1}–${i + slice.length}`),
      pick: best,
      count: slice.length,
    });
  }
  return { dom, keywords, extraTermCount, keyItems, qItems, chapters };
}

function buildSummaryMarkdown() {
  const { dom, keywords, keyItems, qItems, chapters } = buildSummaryData();
  const lines = [
    '# Tóm tắt phiên họp — DAU Voice',
    `- Phương thức: Trích xuất ngoại tuyến trên máy (TF-IDF + Thuật ngữ chuyên ngành · 0đ)`,
    `- Tổng số câu: ${histItems.length}`,
    `- Lĩnh vực: ${dom}`,
    '',
  ];
  if (keywords.length) {
    lines.push('## Từ khóa & Thuật ngữ', keywords.map(k => `- ${k.label}`).join('\n'), '');
  }
  if (keyItems.length) {
    lines.push('## Ý chính đã đánh dấu', ...keyItems.map(it => `- [${it.timestamp || ''}] ${it.translation} _(Gốc: ${it.refined_source || it.source_text})_`), '');
  }
  if (qItems.length) {
    lines.push('## Câu hỏi nổi bật', ...qItems.map(it => `- [${it.timestamp || ''}] ${it.translation} _(Gốc: ${it.refined_source || it.source_text})_`), '');
  }
  if (chapters.length) {
    lines.push('## Tóm lược theo từng mốc', ...chapters.map(c => `- **Phần ${c.idx} (${c.range}, ${c.count} câu):** ${c.pick.translation}`), '');
  }
  return lines.join('\n');
}

function copySummaryMd() {
  const md = buildSummaryMarkdown();
  if (navigator.clipboard && navigator.clipboard.writeText) {
    navigator.clipboard.writeText(md).then(() => {
      const btn = document.getElementById('btn-copy-sum');
      if (btn) {
        btn.innerHTML = `${IC.check}<span>Đã chép</span>`;
        setTimeout(() => { btn.innerHTML = `${IC.copy}<span>Sao chép</span>`; }, 1600);
      }
    }).catch(() => {});
  }
}

function downloadSummaryMd() {
  const blob = new Blob([buildSummaryMarkdown()], { type: 'text/markdown;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = 'dau-voice-tom-tat.md';
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function renderSummary() {
  const box = document.getElementById('sum-view');
  if (!box) return;
  const explainHtml = `
    <div class="sum-explain">
      ${IC.cpu}
      <span>Chạy 100% cục bộ bằng trích xuất TF-IDF, nhận diện câu hỏi &amp; từ điển chuyên ngành — không gửi dữ liệu ra Internet.</span>
    </div>`;
  if (!histItems.length) {
    box.innerHTML = explainHtml + '<div class="hist-empty">Chưa có dữ liệu phiên dịch.<br>Khi cuộc họp bắt đầu, từ khóa nổi bật, câu hỏi và câu tiêu biểu theo từng mốc sẽ tự động trích xuất tại đây.</div>';
    return;
  }
  const { dom, keywords, extraTermCount, keyItems, qItems, chapters } = buildSummaryData();
  const moreChip = extraTermCount > 0
    ? `<button class="sum-chip" style="cursor:pointer;" onclick="openModal('terms-modal')">+${extraTermCount} thuật ngữ khác</button>`
    : '';
  const chipsHtml = keywords.length
    ? `<div class="sum-chips">${keywords.map(k => `<span class="sum-chip${k.isTerm ? ' term' : ''}">${k.isTerm ? formatTermHtml(k.label) : esc(k.label)}</span>`).join('')}${moreChip}</div>`
    : '<div class="sum-empty">Từ khóa chuyên ngành sẽ tự nổi lên khi có nhiều câu hơn.</div>';
  const keyHtml = keyItems.length
    ? keyItems.map(it => `<div class="sum-card"><div class="sum-card-head">${IC.star}<span>${esc(it.timestamp || '')}</span></div><div class="sum-card-src">${esc(it.refined_source || it.source_text)}</div><div class="sum-card-mt">${esc(it.translation)}</div></div>`).join('')
    : '<div class="sum-empty">Bấm nút <b>Ý chính</b> trên bất kỳ câu nào ở khung Bản dịch để ghim vào đây.</div>';
  const qHtml = qItems.length
    ? qItems.slice(-8).map(it => `<div class="sum-card"><div class="sum-card-head">${IC.helpCircle}<span>${esc(it.timestamp || '')}</span></div><div class="sum-card-src">${esc(it.refined_source || it.source_text)}</div><div class="sum-card-mt">${esc(it.translation)}</div></div>`).join('')
    : '<div class="sum-empty">Chưa phát hiện câu hỏi nào.</div>';
  const chapHtml = chapters.map(c => `
    <div class="sum-card">
      <div class="sum-card-head">${IC.clock}<span>Phần ${c.idx} · ${esc(c.range)} (${c.count} câu)</span></div>
      <div class="sum-card-src">${esc(c.pick.refined_source || c.pick.source_text)}</div>
      <div class="sum-card-mt">${esc(c.pick.translation)}</div>
    </div>`).join('');

  box.innerHTML = `
    ${explainHtml}
    <div class="sum-section">
      <div class="sum-title">
        <span class="sum-title-l">${IC.hash}<span>Từ khóa &amp; Chuyên ngành</span></span>
        <span class="sum-meta">${histItems.length} câu</span>
      </div>
      <div style="font-size:11.5px;color:var(--muted);margin-bottom:8px;">Lĩnh vực: <strong style="color:var(--text-2);">${esc(dom)}</strong></div>
      ${chipsHtml}
      <div class="sum-actions" style="margin-top:11px;">
        <button id="btn-copy-sum" class="btn btn-ghost" onclick="copySummaryMd()">${IC.copy}<span>Sao chép</span></button>
        <button class="btn btn-ghost" onclick="downloadSummaryMd()">${IC.download}<span>Tải (.md)</span></button>
      </div>
    </div>
    <div class="sum-section">
      <div class="sum-title"><span class="sum-title-l">${IC.star}<span>Ý chính đã ghim</span></span><span class="sum-meta">${keyItems.length}</span></div>
      ${keyHtml}
    </div>
    <div class="sum-section">
      <div class="sum-title"><span class="sum-title-l">${IC.helpCircle}<span>Câu hỏi phát hiện</span></span><span class="sum-meta">${qItems.length}</span></div>
      ${qHtml}
    </div>
    <div class="sum-section">
      <div class="sum-title"><span class="sum-title-l">${IC.clock}<span>Ý tiêu biểu theo mốc</span></span><span class="sum-meta">${chapters.length} phần</span></div>
      ${chapHtml}
    </div>`;
}

function paintHistory() {
  document.getElementById('hist-count').textContent = String(histItems.length);
  const keyCount = histItems.filter(it => getMark(it.id).key).length;
  const qCount = histItems.filter(it => isQuestionItem(it)).length;
  const ca = document.getElementById('cnt-all');
  const ck = document.getElementById('cnt-key');
  const cq = document.getElementById('cnt-q');
  if (ca) ca.textContent = String(histItems.length);
  if (ck) ck.textContent = String(keyCount);
  if (cq) cq.textContent = String(qCount);

  const list = document.getElementById('hist-list');
  const filtered = histItems.filter(it => {
    if (histFilter === 'key') return getMark(it.id).key;
    if (histFilter === 'q') return isQuestionItem(it);
    return true;
  });

  if (!filtered.length) {
    list.innerHTML = histItems.length
      ? '<div class="hist-empty">Chưa có câu nào khớp bộ lọc đang chọn.</div>'
      : '<div class="hist-empty">Các câu đã dịch sẽ hiển thị gọn gàng tại đây.<br>Bạn có thể xuất thành biên bản, phụ đề hoặc bảng tính bất cứ lúc nào.</div>';
  } else {
    list.innerHTML = filtered.slice().reverse().map(it => {
      const showSrc = it.refined_source || it.source_text;
      const upgraded = it.is_refined && it.refine_changed;
      const mk = getMark(it.id);
      const cls = ['hist-item', upgraded ? 'polished' : '', mk.key ? 'marked-key' : '', mk.q ? 'marked-q' : ''].filter(Boolean).join(' ');
      const termPills = upgraded && (it.applied_terms || []).length
        ? `<div class="term-row" style="margin-top:8px;">${it.applied_terms.map(t => `<span class="term-pill">${formatTermHtml(t)}</span>`).join('')}</div>`
        : '';
      return `
        <div class="${cls}">
          <div class="h-top">
            <span class="h-top-left">
              <span class="h-avatar" aria-hidden="true">${IC.speech}</span>
              <span class="h-speaker">Diễn giả</span>
              <span>${esc(it.timestamp || '')} · ${esc(langName(it.source_lang))} → ${esc(langName(it.target_lang))}</span>
              ${upgraded ? `<span class="h-badge">${IC.sparkles}<span>Chuẩn hóa thuật ngữ</span></span>` : ''}
            </span>
            <span class="h-marks">
              <button class="mark-btn ${mk.key ? 'on-key' : ''}" onclick="toggleMark('${esc(it.id)}', 'key')" title="Đánh dấu ý chính">${IC.star}<span>Ý chính</span></button>
              <button class="mark-btn ${mk.q ? 'on-q' : ''}" onclick="toggleMark('${esc(it.id)}', 'q')" title="Đánh dấu câu hỏi">${IC.helpCircle}<span>Câu hỏi</span></button>
            </span>
          </div>
          <div class="h-src">${esc(showSrc)}</div>
          <div class="h-divider"></div>
          <div class="h-mt">${esc(it.translation)}</div>
          ${termPills}
        </div>`;
    }).join('');
  }
  renderSummary();
}

const isLocalHostClient = ['127.0.0.1', 'localhost', '::1', '[::1]'].includes(location.hostname);
let activeDeviceInfo = '';
let activeBrowserDevVal = '';

function formatCaptureStatusText() {
  if (!isRunning) return 'Sẵn sàng';
  const localWsOpen = !!(browserAudioWs && browserAudioWs.readyState === WebSocket.OPEN);
  if (localWsOpen) {
    return activeBrowserDevVal === '1002'
      ? 'Đang thu Tab / YouTube máy này'
      : 'Đang thu Micro máy này';
  }
  if (!isLocalHostClient) {
    if (activeDeviceInfo && /trình duyệt/i.test(activeDeviceInfo)) {
      return 'Đang thu từ trình duyệt khác';
    }
    return 'Đang thu từ PC chủ';
  }
  return 'Đang thu & dịch';
}

function updateToggleUi() {
  const btn = document.getElementById('btn-toggle');
  const takeBtn = document.getElementById('btn-takeover');
  const dot = document.getElementById('live-dot');
  const meter = document.getElementById('voice-meter');
  const localWsOpen = !!(browserAudioWs && browserAudioWs.readyState === WebSocket.OPEN);
  btn.innerHTML = isRunning
    ? `${IC.square}<span>Dừng phiên dịch</span>`
    : `${IC.play}<span>Bắt đầu dịch</span>`;
  btn.classList.toggle('live', isRunning);
  if (takeBtn) {
    const showTakeover = !isLocalHostClient && isRunning && !localWsOpen;
    takeBtn.style.display = showTakeover ? 'inline-flex' : 'none';
  }
  dot.classList.toggle('on', isRunning);
  if (meter) meter.classList.toggle('active', isRunning);
  if (!isRunning) updateVoiceWave(0);
}

async function init() {
  applyStudioTheme();
  // Wire room-aware navigation & export links immediately
  const rq = roomQs('?');
  const navOv = document.getElementById('nav-overlay');
  if (navOv) navOv.href = '/overlay' + rq;
  const navAud = document.getElementById('nav-audience');
  if (navAud) navAud.href = '/audience' + rq;
  const qrImg = document.getElementById('qr-img');
  if (qrImg) qrImg.src = roomUrl('/api/qr.svg');
  const expMd = document.getElementById('exp-md');
  if (expMd) expMd.href = roomUrl('/api/export?format=md');
  const expSrt = document.getElementById('exp-srt');
  if (expSrt) expSrt.href = roomUrl('/api/export?format=srt');
  const expCsv = document.getElementById('exp-csv');
  if (expCsv) expCsv.href = roomUrl('/api/export?format=csv');

  const [healthRes, devs, langs] = await Promise.all([
    roomFetch('/api/health'),
    fetch('/api/devices').then(r => r.json()),
    fetch('/api/languages').then(r => r.json()),
  ]);
  const health = await healthRes.json();
  if (!healthRes.ok || health.room_not_found) {
    document.getElementById('cap-status').textContent = 'Phòng không tồn tại hoặc đã đóng';
    if (confirm('Phòng hội nghị này không tồn tại hoặc đã được đóng.\nQuay lại trang Quản lý Phòng họp?')) {
      location.href = '/rooms';
    }
    return;
  }
  if (health.rooms_total !== undefined) {
    const badge = document.getElementById('nav-rooms-count');
    if (badge) badge.textContent = String(health.rooms_total);
  }
  if (health.room_name) {
    const sub = document.getElementById('brand-subtitle');
    if (sub) {
      sub.textContent = health.is_default_room
        ? 'Phiên dịch Hội nghị · ĐH Kiến trúc Đà Nẵng'
        : `Phòng: ${health.room_name}${health.has_pin ? ' · 🔒 PIN' : ''} (#${health.room_id})`;
    }
    if (!health.is_default_room) {
      document.title = `${health.room_name} — DAU Voice`;
    }
  }
  langList = langs.languages || [];

  document.getElementById('m-cold').textContent = `${health.cold_start_ms} ms`;
  document.getElementById('m-bin').textContent = `${health.binary_size_mb} MB`;
  document.getElementById('m-rss').textContent = `${Math.round(health.rss_mb)} MB`;
  document.getElementById('m-metal').textContent = health.metal_mt_model || (health.metal_mt_loaded ? 'Sẵn sàng' : 'Chưa cài');
  const missBanner = document.getElementById('missing-models-banner');
  if (missBanner) missBanner.classList.toggle('show', health.has_any_tinyasr === false);

  document.getElementById('qr-url').href = health.audience_url;
  renderAudienceStats(health.audience_total || 0);
  renderBrain(health.brain);
  renderUsage(health.usage);

  const selDom = document.getElementById('sel-domain');
  selDom.innerHTML = (health.domains || []).map(d => {
    const cleanLabel = String(d.label_vi || '').replace(/\s*\(0% Slide\)/gi, '');
    return `<option value="${d.id}">${esc(cleanLabel)}</option>`;
  }).join('');
  selDom.value = (health.settings && health.settings.domain_override) || 'auto';

  const isLocalHost = isLocalHostClient;
  const selDev = document.getElementById('sel-dev');
  const browserOpts = [
    `<option value="1002">Âm thanh Tab / YouTube (Trình duyệt)</option>`,
    `<option value="1001">Micro máy này (Trình duyệt)</option>`,
  ];
  const serverOpts = (devs.devices || []).map(d => {
    const clean = cleanDeviceName(d.name);
    const lbl = Number(d.index) === 999 ? 'Âm thanh trên Server (PC chủ)' : `${clean} (Server)`;
    return `<option value="${d.index}">${esc(lbl)}</option>`;
  });
  selDev.innerHTML = [...browserOpts, ...serverOpts].join('');
  const canCaptureTab = !!(navigator.mediaDevices && navigator.mediaDevices.getDisplayMedia);
  selDev.value = isLocalHost
    ? (serverOpts.length ? String(devs.devices[0].index) : '1002')
    : (canCaptureTab ? '1002' : '1001');

  const selSrc = document.getElementById('sel-src');
  const selTgt = document.getElementById('sel-tgt');
  selSrc.innerHTML = `<option value="auto">Tự động nhận diện (Đa ngôn ngữ)</option>` + langList.map(l =>
    `<option value="${l.code}">${esc(l.label_vi)}</option>`).join('');
  selTgt.innerHTML = langList.map(l =>
    `<option value="${l.code}">${esc(l.label_vi)}</option>`).join('');

  if (health.settings) {
    selSrc.value = health.settings.source_lang || 'vie_Latn';
    selTgt.value = health.settings.target_lang || 'eng_Latn';
    const rawAsr = health.settings.asr_model || 'tinyasr';
    document.getElementById('sel-asr').value =
      (rawAsr === 'google-cloud-stt' || rawAsr === 'soniox-cloud') ? rawAsr : 'tinyasr';
    document.getElementById('sel-mt').value = health.settings.mt_mode || 'offline-metal';
    document.getElementById('chk-p2').checked = health.settings.pass2_scientific !== false;
    document.getElementById('chk-led').checked = health.settings.refine_update_led !== false;
    isRunning = !!health.settings.running;
    activeDeviceInfo = health.settings.device_info || '';
    updateToggleUi();
    document.getElementById('cap-status').textContent = formatCaptureStatusText();
  }
  updatePairLabel();
  updateModePill();
  refreshAllCustomSelects();

  if (health.has_google_key) {
    const gs = document.getElementById('google-key-status');
    if (gs) gs.textContent = 'Đã kết nối khóa Google Cloud (Translate v2 & STT sẵn sàng)';
  }
  if (health.has_gemini_key) {
    document.getElementById('gemini-status').textContent = 'Đang dùng Gemini mở rộng từ vựng';
  }

  for (const e of (health.history || [])) histItems.push(e);
  paintHistory();
  if (histItems.length) {
    const last = histItems[histItems.length - 1];
    lastSpotId = last.id;
    if (last.is_refined && last.refine_changed) setSpotState('sparkles', 'Đã chuẩn hóa thuật ngữ');
    else setSpotState('checkCircle', 'Đã dịch');
    document.getElementById('spot-src').textContent = last.refined_source || last.source_text;
    document.getElementById('spot-mt').textContent = last.translation;
  }

  ['sel-src','sel-tgt','sel-asr','sel-mt','chk-p2','chk-led','sel-domain'].forEach(id => {
    document.getElementById(id).addEventListener('change', () => {
      updatePairLabel();
      updateModePill();
      syncSettings();
    });
  });

  connectWS();
}

async function syncSettings() {
  await roomFetch('/api/settings', {
    method: 'POST',
    headers: {'Content-Type':'application/json'},
    body: JSON.stringify({
      source_lang: document.getElementById('sel-src').value,
      target_lang: document.getElementById('sel-tgt').value,
      asr_model: document.getElementById('sel-asr').value,
      mt_mode: document.getElementById('sel-mt').value,
      pass2_scientific: document.getElementById('chk-p2').checked,
      refine_update_led: document.getElementById('chk-led').checked,
      domain_override: document.getElementById('sel-domain').value,
    })
  });
}

let browserAudioStream = null;
let browserAudioCtx = null;
let browserAudioProc = null;
let browserAudioWorklet = null;
let browserAudioWs = null;
let browserAudioPing = null;
const BROWSER_DEVICE_IDS = new Set(['1001', '1002']);

// Dedicated AudioWorkletProcessor (inline Blob, 100% offline):
// Runs on Chrome's real-time audio rendering thread — NEVER throttled when user switches to YouTube tab!
const DAU_PCM_WORKLET_SRC = `
class DauPcmCaptureProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.ratio = sampleRate / 16000;
    this.phase = 0;
    this.outBuf = new Int16Array(1600);
    this.outLen = 0;
  }
  process(inputs) {
    const input = inputs[0];
    if (!input || !input.length || !input[0]) return true;
    const ch0 = input[0];
    const ch1 = input.length > 1 ? input[1] : null;
    const n = ch0.length;
    let sumSq = 0;
    for (let i = 0; i < n; i++) {
      const s = ch1 ? (ch0[i] + ch1[i]) * 0.5 : ch0[i];
      sumSq += s * s;
    }
    const rms = Math.sqrt(sumSq / Math.max(1, n));
    let pos = this.phase;
    while (pos < n) {
      const i0 = Math.floor(pos);
      const i1 = Math.min(n - 1, i0 + 1);
      const frac = pos - i0;
      const v0 = ch1 ? (ch0[i0] + ch1[i0]) * 0.5 : ch0[i0];
      const v1 = ch1 ? (ch0[i1] + ch1[i1]) * 0.5 : ch0[i1];
      const sample = v0 + (v1 - v0) * frac;
      const clamped = Math.max(-1, Math.min(1, sample));
      this.outBuf[this.outLen++] = clamped < 0 ? Math.round(clamped * 32768) : Math.round(clamped * 32767);
      if (this.outLen >= 1600) {
        const sendBuf = this.outBuf;
        this.port.postMessage({ pcm: sendBuf.buffer, rms }, [sendBuf.buffer]);
        this.outBuf = new Int16Array(1600);
        this.outLen = 0;
      }
      pos += this.ratio;
    }
    this.phase = pos - n;
    return true;
  }
}
registerProcessor('dau-pcm-capture', DauPcmCaptureProcessor);
`;

function stopBrowserAudioCapture() {
  activeBrowserDevVal = '';
  if (browserAudioPing) { clearInterval(browserAudioPing); browserAudioPing = null; }
  if (browserAudioWorklet) {
    try { browserAudioWorklet.port.onmessage = null; } catch (_) {}
    try { browserAudioWorklet.disconnect(); } catch (_) {}
    browserAudioWorklet = null;
  }
  if (browserAudioProc) {
    try { browserAudioProc.disconnect(); } catch (_) {}
    browserAudioProc.onaudioprocess = null;
    browserAudioProc = null;
  }
  if (browserAudioCtx) {
    try { browserAudioCtx.close(); } catch (_) {}
    browserAudioCtx = null;
  }
  if (browserAudioStream) {
    try { browserAudioStream.getTracks().forEach(t => t.stop()); } catch (_) {}
    browserAudioStream = null;
  }
  if (browserAudioWs) {
    try { browserAudioWs.close(); } catch (_) {}
    browserAudioWs = null;
  }
}

async function acquireBrowserStream(devVal) {
  if (!navigator.mediaDevices) {
    throw new Error('Trình duyệt cần mở qua HTTPS (link Cloudflare) để thu micro hoặc âm thanh tab.');
  }
  if (devVal === '1002') {
    if (!navigator.mediaDevices.getDisplayMedia) {
      throw new Error('Trình duyệt này chưa hỗ trợ chia sẻ âm thanh Tab.');
    }
    const stream = await navigator.mediaDevices.getDisplayMedia({
      video: { width: { ideal: 1 }, height: { ideal: 1 }, frameRate: { ideal: 1 } },
      audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
      preferCurrentTab: false,
    });
    const audioTracks = stream.getAudioTracks();
    if (!audioTracks.length) {
      stream.getTracks().forEach(t => t.stop());
      throw new Error('Bạn chưa bật mục "Chia sẻ âm thanh thẻ / hệ thống" khi chọn YouTube hoặc màn hình!');
    }
    // Keep dummy video track muted so Chrome keeps the tab audio track alive
    stream.getVideoTracks().forEach(t => { t.enabled = false; });
    return stream;
  }
  return await navigator.mediaDevices.getUserMedia({
    audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true },
  });
}

async function startBrowserAudioStream(stream, devVal) {
  const proto = location.protocol === 'https:' ? 'wss' : 'ws';
  const qs = new URLSearchParams();
  if (ROOM_ID !== 'default') qs.set('room', ROOM_ID);
  const pin = getRoomPin();
  if (pin) qs.set('pin', pin);
  const qStr = qs.toString() ? `?${qs.toString()}` : '';
  const ws = new WebSocket(`${proto}://${location.host}/ws/audio${qStr}`);
  ws.binaryType = 'arraybuffer';
  await new Promise((resolve, reject) => {
    const t = setTimeout(() => reject(new Error('Không kết nối được luồng âm thanh tới server')), 8000);
    ws.onopen = () => { clearTimeout(t); resolve(); };
    ws.onerror = () => { clearTimeout(t); reject(new Error('Lỗi kết nối WebSocket âm thanh')); };
  });
  browserAudioWs = ws;
  browserAudioStream = stream;
  activeBrowserDevVal = String(devVal || '1002');
  browserAudioPing = setInterval(() => {
    if (browserAudioWs && browserAudioWs.readyState === WebSocket.OPEN) {
      browserAudioWs.send('ping');
    }
    if (browserAudioCtx && browserAudioCtx.state === 'suspended') {
      browserAudioCtx.resume().catch(() => {});
    }
  }, 15000);

  const AudioCtx = window.AudioContext || window.webkitAudioContext;
  const ctx = new AudioCtx();
  if (ctx.state === 'suspended') await ctx.resume();
  browserAudioCtx = ctx;

  const audioOnlyStream = new MediaStream(stream.getAudioTracks());
  const src = ctx.createMediaStreamSource(audioOnlyStream);
  const zeroGain = ctx.createGain();
  zeroGain.gain.value = 0;

  let usedWorklet = false;
  if (ctx.audioWorklet && typeof AudioWorkletNode !== 'undefined') {
    try {
      const blob = new Blob([DAU_PCM_WORKLET_SRC], { type: 'application/javascript' });
      const workletUrl = URL.createObjectURL(blob);
      try {
        await ctx.audioWorklet.addModule(workletUrl);
      } finally {
        URL.revokeObjectURL(workletUrl);
      }
      const workletNode = new AudioWorkletNode(ctx, 'dau-pcm-capture', {
        numberOfInputs: 1,
        numberOfOutputs: 1,
        channelCount: 2,
      });
      workletNode.port.onmessage = (ev) => {
        if (!browserAudioWs || browserAudioWs.readyState !== WebSocket.OPEN) return;
        const d = ev.data;
        if (d && d.pcm) {
          updateVoiceWave(d.rms || 0);
          browserAudioWs.send(d.pcm);
        }
      };
      src.connect(workletNode);
      workletNode.connect(zeroGain);
      zeroGain.connect(ctx.destination);
      browserAudioWorklet = workletNode;
      usedWorklet = true;
    } catch (_) {
      usedWorklet = false;
    }
  }

  if (!usedWorklet) {
    // Graceful fallback when running over non-secure HTTP where AudioWorklet is unavailable
    const proc = ctx.createScriptProcessor(4096, 2, 1);
    src.connect(proc);
    proc.connect(zeroGain);
    zeroGain.connect(ctx.destination);
    browserAudioProc = proc;

    const targetRate = 16000;
    const ratio = ctx.sampleRate / targetRate;
    let phase = 0;
    let outBuf = new Int16Array(1600); // 100ms @ 16kHz
    let outLen = 0;

    proc.onaudioprocess = (ev) => {
      if (!browserAudioWs || browserAudioWs.readyState !== WebSocket.OPEN) return;
      const ch0 = ev.inputBuffer.getChannelData(0);
      const ch1 = ev.inputBuffer.numberOfChannels > 1 ? ev.inputBuffer.getChannelData(1) : null;
      let sumSq = 0;
      for (let i = 0; i < ch0.length; i++) {
        const s = ch1 ? (ch0[i] + ch1[i]) * 0.5 : ch0[i];
        sumSq += s * s;
      }
      updateVoiceWave(Math.sqrt(sumSq / Math.max(1, ch0.length)));

      let pos = phase;
      while (pos < ch0.length) {
        const i0 = Math.floor(pos);
        const i1 = Math.min(ch0.length - 1, i0 + 1);
        const frac = pos - i0;
        const v0 = ch1 ? (ch0[i0] + ch1[i0]) * 0.5 : ch0[i0];
        const v1 = ch1 ? (ch0[i1] + ch1[i1]) * 0.5 : ch0[i1];
        const sample = v0 + (v1 - v0) * frac;
        const clamped = Math.max(-1, Math.min(1, sample));
        outBuf[outLen++] = clamped < 0 ? Math.round(clamped * 32768) : Math.round(clamped * 32767);
        if (outLen >= 1600) {
          browserAudioWs.send(outBuf.buffer.slice(0));
          outBuf = new Int16Array(1600);
          outLen = 0;
        }
        pos += ratio;
      }
      phase = pos - ch0.length;
    };
  }

  stream.getAudioTracks().forEach(track => {
    track.onended = () => {
      if (isRunning) {
        stopBrowserAudioCapture();
        roomFetch('/api/stop', { method: 'POST' }).catch(() => {});
        isRunning = false;
        updateVoiceWave(0);
        document.getElementById('cap-status').textContent = 'Đã dừng chia sẻ âm thanh';
        updateToggleUi();
      }
    };
  });
}

async function startCaptureFlow(devVal) {
  const isBrowserDev = BROWSER_DEVICE_IDS.has(devVal);
  let capturedStream = null;
  if (isBrowserDev) {
    document.getElementById('cap-status').textContent = devVal === '1002'
      ? 'Chọn tab YouTube & bật "Chia sẻ âm thanh"...'
      : 'Đang xin quyền micro trình duyệt...';
    try {
      capturedStream = await acquireBrowserStream(devVal);
    } catch (err) {
      document.getElementById('cap-status').textContent = err && err.message
        ? err.message
        : 'Chưa được cấp quyền âm thanh trình duyệt';
      return false;
    }
  } else {
    document.getElementById('cap-status').textContent = 'Đang kết nối nguồn âm thanh...';
  }

  const r = await roomFetch('/api/start', {
    method: 'POST',
    headers: {'Content-Type':'application/json'},
    body: JSON.stringify({
      device_index: devVal === '' ? null : Number(devVal),
      asr_model: document.getElementById('sel-asr').value,
      mt_mode: document.getElementById('sel-mt').value,
      source_lang: document.getElementById('sel-src').value,
      target_lang: document.getElementById('sel-tgt').value,
    })
  }).then(x => x.json());
  if (!r.ok) {
    if (capturedStream) capturedStream.getTracks().forEach(t => t.stop());
    document.getElementById('cap-status').textContent = r.error || 'Không thể bật thu âm';
    return false;
  }
  if (isBrowserDev && capturedStream) {
    try {
      await startBrowserAudioStream(capturedStream, devVal);
    } catch (err) {
      capturedStream.getTracks().forEach(t => t.stop());
      await roomFetch('/api/stop', { method: 'POST' }).catch(() => {});
      document.getElementById('cap-status').textContent = err && err.message
        ? err.message
        : 'Lỗi truyền âm thanh tới server';
      return false;
    }
  }
  isRunning = true;
  if (r.settings && r.settings.device_info) activeDeviceInfo = r.settings.device_info;
  document.getElementById('cap-status').textContent = formatCaptureStatusText();
  updateToggleUi();
  return true;
}

async function takeoverBrowserCapture() {
  const btn = document.getElementById('btn-toggle');
  const takeBtn = document.getElementById('btn-takeover');
  btn.disabled = true;
  if (takeBtn) takeBtn.disabled = true;
  try {
    let devVal = String(document.getElementById('sel-dev').value || '1002');
    if (!BROWSER_DEVICE_IDS.has(devVal)) {
      devVal = (navigator.mediaDevices && navigator.mediaDevices.getDisplayMedia) ? '1002' : '1001';
      document.getElementById('sel-dev').value = devVal;
      refreshAllCustomSelects();
    }
    await startCaptureFlow(devVal);
  } finally {
    btn.disabled = false;
    if (takeBtn) takeBtn.disabled = false;
  }
}

async function toggleCapture() {
  const btn = document.getElementById('btn-toggle');
  btn.disabled = true;
  try {
    if (!isRunning) {
      const devVal = String(document.getElementById('sel-dev').value || '');
      await startCaptureFlow(devVal);
    } else {
      stopBrowserAudioCapture();
      await roomFetch('/api/stop', { method: 'POST' });
      isRunning = false;
      activeDeviceInfo = '';
      updateVoiceWave(0);
      document.getElementById('cap-status').textContent = 'Đã dừng';
      updateToggleUi();
    }
  } finally {
    btn.disabled = false;
  }
}

function fillTestLang(src, tgt, text) {
  document.getElementById('sel-src').value = src;
  document.getElementById('sel-tgt').value = tgt;
  document.getElementById('txt-test').value = text;
  refreshAllCustomSelects();
  updatePairLabel();
  syncSettings();
}

async function runTestTranslate() {
  const txt = document.getElementById('txt-test').value.trim();
  if (!txt) return;
  const btn = document.getElementById('btn-test');
  btn.disabled = true;
  closeModal('settings-modal');
  try {
    await roomFetch('/api/translate', {
      method: 'POST',
      headers: {'Content-Type':'application/json'},
      body: JSON.stringify({
        text: txt,
        source_lang: document.getElementById('sel-src').value,
        target_lang: document.getElementById('sel-tgt').value,
        mt_mode: document.getElementById('sel-mt').value,
      })
    });
  } finally {
    btn.disabled = false;
  }
}

async function runScientificDemo() {
  const btn = document.getElementById('btn-demo-sci');
  btn.disabled = true;
  closeModal('settings-modal');
  try {
    await roomFetch('/api/demo_scientific', { method: 'POST' });
  } finally {
    btn.disabled = false;
  }
}

async function addCustomTerm() {
  const s = document.getElementById('inp-term-src').value.trim();
  const t = document.getElementById('inp-term-tgt').value.trim();
  if (!s || !t) return;
  const r = await roomFetch('/api/brain/term', {
    method: 'POST',
    headers: {'Content-Type':'application/json'},
    body: JSON.stringify({ source: s, target: t })
  }).then(x => x.json());
  if (r.ok) {
    renderBrain(r.brain);
    document.getElementById('inp-term-src').value = '';
    document.getElementById('inp-term-tgt').value = '';
  }
}

async function resetBrain() {
  const r = await roomFetch('/api/brain/reset', { method: 'POST' }).then(x => x.json());
  if (r.brain) renderBrain(r.brain);
}

async function saveGoogleKey() {
  const key = document.getElementById('inp-google-key').value.trim();
  const r = await fetch('/api/cloud/google_key', {
    method: 'POST',
    headers: {'Content-Type':'application/json'},
    body: JSON.stringify({ api_key: key })
  }).then(x => x.json());
  const gs = document.getElementById('google-key-status');
  if (gs) {
    gs.textContent = r.has_google_key
      ? 'Đã lưu & kết nối khóa Google Cloud (Translate v2 & STT sẵn sàng)'
      : 'Đã gỡ khóa Google Cloud (chỉ dùng chế độ ngoại tuyến 0đ)';
  }
  document.getElementById('inp-google-key').value = '';
}

async function saveGeminiKey() {
  const key = document.getElementById('inp-gemini-key').value.trim();
  const r = await fetch('/api/pass2/gemini_key', {
    method: 'POST',
    headers: {'Content-Type':'application/json'},
    body: JSON.stringify({ api_key: key })
  }).then(x => x.json());
  document.getElementById('gemini-status').textContent = r.has_gemini_key
    ? 'Đã bật Gemini mở rộng từ vựng'
    : 'Đang dùng chế độ chuẩn hóa miễn phí trên máy';
}

let spotPaceMode = localStorage.getItem('av_spot_pace') || 'normal'; // 'normal' (20 CPS) | 'slow' (16 CPS) | 'fast'
let spotPaceQueue = [];
let spotPaceBusy = false;
let spotPaceTimer = null;
let spotGlideCancel = null;
let lastDisplayedMt = '';

function updateSpotPaceBtn() {
  const b = document.getElementById('btn-spot-pace');
  if (!b) return;
  const labels = { normal: 'Nhịp: Chuẩn 20 CPS', slow: 'Nhịp: Chậm êm 16 CPS', fast: 'Nhịp: Tức thì' };
  b.innerHTML = `${IC.gauge}<span>${labels[spotPaceMode] || 'Nhịp: Chuẩn 20 CPS'}</span>`;
}

function cycleSpotPace() {
  spotPaceMode = spotPaceMode === 'normal' ? 'slow' : (spotPaceMode === 'slow' ? 'fast' : 'normal');
  localStorage.setItem('av_spot_pace', spotPaceMode);
  updateSpotPaceBtn();
  if (spotPaceMode === 'fast' && spotPaceQueue.length) {
    if (spotPaceTimer) { clearTimeout(spotPaceTimer); spotPaceTimer = null; }
    spotPaceBusy = false;
    while (spotPaceQueue.length) {
      const nxt = spotPaceQueue.shift();
      commitHistEntry(nxt);
      showSpotFinalNow(nxt, false);
    }
  }
}

function commitHistEntry(e) {
  const idx = histItems.findIndex(x => x.id === e.id);
  if (idx >= 0) histItems[idx] = e;
  else {
    histItems.push(e);
    if (histItems.length > 60) histItems.shift();
  }
  paintHistory();
}

function cancelSpotGlide() {
  if (spotGlideCancel) { try { spotGlideCancel(); } catch (_) {} spotGlideCancel = null; }
}

function spotGlideInto(el, fullText, onDone) {
  cancelSpotGlide();
  const str = String(fullText || '');
  const hasCjk = /[\u3040-\u30ff\u4e00-\u9fff\uac00-\ud7af]/.test(str);
  const units = hasCjk && !str.includes(' ')
    ? Array.from(str).reduce((acc, ch, i) => { if (i % 3 === 0) acc.push(ch); else acc[acc.length - 1] += ch; return acc; }, [])
    : str.split(/\s+/).filter(Boolean);
  if (units.length <= 2 || spotPaceMode === 'fast') {
    el.textContent = str;
    if (onDone) onDone();
    return;
  }
  // True calm human reading pace: 1 word per ~180ms (~22 CPS) or ~240ms (~16 CPS)
  const baseMs = spotPaceMode === 'slow' ? 240 : 180;
  const backlog = spotPaceQueue.length;
  const factor = backlog >= 4 ? 0.72 : (backlog >= 2 ? 0.86 : 1.0);
  const stepMs = Math.round(baseMs * factor);
  const chunkSize = 1;
  let cancelled = false, shown = 0, timer = null;
  el.textContent = '';
  spotGlideCancel = () => { cancelled = true; if (timer) clearTimeout(timer); el.textContent = str; };
  function tick() {
    if (cancelled) return;
    const end = Math.min(units.length, shown + chunkSize);
    const sp = document.createElement('span');
    sp.className = 'w-glide';
    const piece = hasCjk ? units.slice(shown, end).join('') : units.slice(shown, end).join(' ');
    sp.textContent = (!hasCjk && shown > 0 ? ' ' : '') + piece;
    el.appendChild(sp);
    shown = end;
    if (shown < units.length) {
      timer = setTimeout(() => requestAnimationFrame(tick), stepMs);
    } else {
      spotGlideCancel = null;
      if (onDone) onDone();
    }
  }
  requestAnimationFrame(tick);
}

function enqueueSpotFinal(e) {
  if (spotPaceMode === 'fast') {
    commitHistEntry(e);
    showSpotFinalNow(e, false);
    return;
  }
  spotPaceQueue.push(e);
  if (!spotPaceBusy) drainSpotQueue();
}

function drainSpotQueue() {
  if (!spotPaceQueue.length) {
    spotPaceBusy = false;
    return;
  }
  spotPaceBusy = true;
  const next = spotPaceQueue.shift();
  const baseDwell = spotPaceMode === 'slow' ? 2000 : 1450;
  const backlog = spotPaceQueue.length;
  const dwell = Math.round(baseDwell * (backlog >= 4 ? 0.65 : (backlog >= 2 ? 0.82 : 1.0)));
  commitHistEntry(next);
  showSpotFinalNow(next, true, () => {
    spotPaceTimer = setTimeout(() => {
      spotPaceTimer = null;
      drainSpotQueue();
    }, dwell);
  });
}

function showSpotFinalNow(e, animate, onDone) {
  const prevEl = document.getElementById('spot-prev');
  if (prevEl && lastDisplayedMt && lastDisplayedMt !== e.translation) {
    prevEl.textContent = lastDisplayedMt;
    prevEl.classList.add('show');
  }
  lastSpotId = e.id;
  lastDisplayedMt = e.translation || '';
  clearSpotLive();
  const sp = document.getElementById('spotlight');
  sp.classList.remove('live', 'polished');
  setSpotState('checkCircle', 'Câu mới nhất');
  document.getElementById('spot-src').textContent = e.refined_source || e.source_text;
  document.getElementById('spot-terms').innerHTML = '';
  const mt = document.getElementById('spot-mt');
  mt.classList.remove('streaming');
  if (animate) {
    spotGlideInto(mt, e.translation || '', onDone);
  } else {
    mt.textContent = e.translation || '';
    if (onDone) onDone();
  }
}

function clearSpotLive() {
  const live = document.getElementById('spot-live');
  if (!live) return;
  live.classList.remove('show');
  document.getElementById('spot-live-src').innerHTML = '';
  document.getElementById('spot-live-mt').innerHTML = '';
}

async function clearAll() {
  await roomFetch('/api/history/clear', { method: 'POST' });
  spotPaceQueue = [];
  spotPaceBusy = false;
  if (spotPaceTimer) { clearTimeout(spotPaceTimer); spotPaceTimer = null; }
  cancelSpotGlide();
  lastDisplayedMt = '';
  const prevEl = document.getElementById('spot-prev');
  if (prevEl) { prevEl.textContent = ''; prevEl.classList.remove('show'); }
  histItems.length = 0;
  entryMarks = {};
  saveMarks();
  paintHistory();
  clearSpotLive();
  const sp = document.getElementById('spotlight');
  sp.classList.remove('live', 'polished');
  setSpotState('audioLines', 'Sẵn sàng phiên dịch');
  document.getElementById('spot-src').textContent = 'Chọn nguồn âm thanh bên trái rồi bấm "Bắt đầu dịch" để phiên dịch trực tiếp.';
  document.getElementById('spot-mt').textContent = '';
  document.getElementById('spot-terms').innerHTML = '';
}

let studioWs = null;
let studioPingTimer = null;
let studioPongWatchdog = null;

function clearStudioPongWatchdog() {
  if (studioPongWatchdog) { clearTimeout(studioPongWatchdog); studioPongWatchdog = null; }
}

function sendStudioPing(timeoutMs) {
  if (!studioWs || studioWs.readyState !== WebSocket.OPEN) return;
  try {
    studioWs.send('ping');
    clearStudioPongWatchdog();
    const sock = studioWs;
    studioPongWatchdog = setTimeout(() => {
      if (studioWs === sock && sock.readyState === WebSocket.OPEN) {
        try { sock.close(); } catch (_) {}
      }
    }, timeoutMs || 8000);
  } catch (_) {}
}

function connectWS() {
  clearStudioPongWatchdog();
  const proto = location.protocol === 'https:' ? 'wss' : 'ws';
  const ws = new WebSocket(`${proto}://${location.host}/ws/studio${roomQs('?')}`);
  studioWs = ws;
  ws.onopen = () => {
    clearInterval(studioPingTimer);
    studioPingTimer = setInterval(() => sendStudioPing(8000), 25000);
  };
  ws.onmessage = (ev) => {
    clearStudioPongWatchdog();
    if (ev.data === 'pong') return;
    const msg = JSON.parse(ev.data);
    if (msg.type === 'room_closed') {
      stopBrowserAudioCapture();
      isRunning = false;
      updateToggleUi();
      document.getElementById('cap-status').textContent = msg.message || 'Phòng hội nghị đã được đóng';
      return;
    }
    if (msg.type === 'rms') {
      updateVoiceWave(msg.level ?? msg.rms ?? 0);
    } else if (msg.type === 'asr_lang_detected') {
      lastDetectedLang = msg.lang || '';
      const detName = langName(lastDetectedLang);
      const pct = Math.round(Number(msg.confidence || 1) * 100);
      document.getElementById('cap-status').textContent = `Tự nhận diện: ${detName} (${pct}%)`;
      updatePairLabel();
    } else if (msg.type === 'audience_stats') {
      renderAudienceStats(msg.total || 0, msg.counts || {});
    } else if (msg.type === 'usage' && msg.usage) {
      renderUsage(msg.usage);
    } else if (msg.type === 'brain' && msg.brain) {
      renderBrain(msg.brain);
    } else if (msg.type === 'cleared') {
      spotPaceQueue = [];
      spotPaceBusy = false;
      if (spotPaceTimer) { clearTimeout(spotPaceTimer); spotPaceTimer = null; }
      cancelSpotGlide();
      lastDisplayedMt = '';
      const prevEl = document.getElementById('spot-prev');
      if (prevEl) { prevEl.textContent = ''; prevEl.classList.remove('show'); }
      histItems.length = 0;
      entryMarks = {};
      saveMarks();
      paintHistory();
      clearSpotLive();
      if (msg.brain) renderBrain(msg.brain);
    } else if (msg.type === 'status' && msg.settings) {
      updateModePill();
      isRunning = !!msg.settings.running;
      if (!isRunning || msg.settings.source_lang !== 'auto') lastDetectedLang = '';
      activeDeviceInfo = msg.settings.device_info || '';
      updatePairLabel();
      updateToggleUi();
      document.getElementById('cap-status').textContent = formatCaptureStatusText();
      if (isRunning) {
        const sp = document.getElementById('spotlight');
        sp.classList.add('live');
        setSpotState('radio', 'Đang nghe trực tiếp');
      } else {
        stopBrowserAudioCapture();
        clearSpotLive();
        const sp = document.getElementById('spotlight');
        sp.classList.remove('live');
        if (!histItems.length) {
          sp.classList.remove('polished');
          setSpotState('audioLines', 'Sẵn sàng phiên dịch');
          document.getElementById('spot-src').textContent = 'Chọn nguồn âm thanh bên trái rồi bấm "Bắt đầu dịch" để phiên dịch trực tiếp.';
          document.getElementById('spot-mt').textContent = '';
          document.getElementById('spot-terms').innerHTML = '';
        } else {
          setSpotState('checkCircle', 'Đã dừng phiên dịch');
        }
      }
    } else if (msg.type === 'asr_partial') {
      if (msg.detected_lang && msg.detected_lang !== 'auto' && document.getElementById('sel-src').value === 'auto' && lastDetectedLang !== msg.detected_lang) {
        lastDetectedLang = msg.detected_lang;
        updatePairLabel();
      }
      const sp = document.getElementById('spotlight');
      sp.classList.add('live');
      if (!histItems.length) {
        sp.classList.remove('polished');
        setSpotState('radio', 'Đang nghe giọng nói...');
        document.getElementById('spot-src').textContent = 'Đang lắng nghe câu đầu tiên...';
      }
      document.getElementById('spot-live').classList.add('show');
      const conf = msg.confirmed || '';
      const tent = msg.tentative !== undefined ? msg.tentative : (conf ? '' : (msg.text || ''));
      document.getElementById('spot-live-src').innerHTML =
        (conf ? `<span class="txt-confirmed">${esc(conf)}</span>` : '') +
        (conf && tent ? ' ' : '') +
        (tent ? `<span class="txt-tentative">${esc(tent)}</span>` : '') +
        '<span class="pulse-dot"></span>';
    } else if (msg.type === 'mt_start') {
      if (spotPaceMode !== 'fast' && histItems.length > 0) return;
      lastSpotId = msg.id;
      const sp = document.getElementById('spotlight');
      sp.classList.add('live');
      sp.classList.remove('polished');
      document.getElementById('spot-live').classList.add('show');
      document.getElementById('spot-live-src').textContent = msg.source_text || '';
      if (histItems.length > 0) {
        document.getElementById('spot-live-mt').innerHTML = '<span class="txt-tentative">Đang dịch...</span><span class="pulse-dot"></span>';
      } else {
        setSpotState('radio', 'Đang dịch...');
        document.getElementById('spot-src').textContent = msg.source_text;
        document.getElementById('spot-terms').innerHTML = '';
        const mt = document.getElementById('spot-mt');
        mt.innerHTML = '<span class="txt-tentative">Đang dịch...</span><span class="pulse-dot"></span>';
        mt.classList.add('streaming');
      }
    } else if (msg.type === 'mt_error') {
      const sp = document.getElementById('spotlight');
      sp.classList.remove('live');
      const liveMt = document.getElementById('spot-live-mt');
      if (liveMt) {
        liveMt.innerHTML = `<span class="txt-tentative" style="display:inline-flex;align-items:center;gap:5px;">${IC.alertTriangle}<span>${esc(msg.error || 'Lỗi dịch thuật')}</span></span>`;
      }
      const mt = document.getElementById('spot-mt');
      if (mt) mt.classList.remove('streaming');
    } else if (msg.type === 'mt_stream') {
      if (spotPaceMode !== 'fast') return;
      const sp = document.getElementById('spotlight');
      sp.classList.add('live');
      if (!histItems.length) {
        sp.classList.remove('polished');
        setSpotState('radio', 'Đang dịch trực tiếp');
      }
      document.getElementById('spot-live').classList.add('show');
      const liveMt = document.getElementById('spot-live-mt');
      const conf = msg.confirmed || '';
      const tent = msg.tentative !== undefined ? msg.tentative : (conf ? '' : (msg.translation || ''));
      liveMt.innerHTML =
        (conf ? `<span class="txt-confirmed">${esc(conf)}</span>` : '') +
        (conf && tent ? ' ' : '') +
        (tent ? `<span class="txt-tentative">${esc(tent)}</span>` : '') +
        '<span class="pulse-dot"></span>';
    } else if (msg.type === 'final') {
      const e = msg.entry;
      enqueueSpotFinal(e);
    } else if (msg.type === 'refined') {
      const e = msg.entry;
      if (msg.brain) renderBrain(msg.brain);
      document.getElementById('m-metal').textContent = 'Sẵn sàng';
      const idx = histItems.findIndex(x => x.id === e.id);
      if (idx >= 0) {
        histItems[idx] = e;
        paintHistory();
      }
      const qIdx = spotPaceQueue.findIndex(x => x.id === e.id);
      if (qIdx >= 0) spotPaceQueue[qIdx] = e;
      if (e.id === lastSpotId && e.refine_changed) {
        cancelSpotGlide();
        lastDisplayedMt = e.translation || lastDisplayedMt;
        const sp = document.getElementById('spotlight');
        sp.classList.remove('live');
        sp.classList.add('polished');
        setSpotState('sparkles', 'Đã chuẩn hóa thuật ngữ');
        document.getElementById('spot-src').textContent = e.refined_source || e.source_text;
        document.getElementById('spot-mt').textContent = e.translation;
        const pills = (e.applied_terms || []).map(t => `<span class="term-pill">${formatTermHtml(t)}</span>`);
        document.getElementById('spot-terms').innerHTML = pills.join('');
      }
    }
  };
  ws.onclose = () => {
    clearInterval(studioPingTimer);
    clearStudioPongWatchdog();
    setTimeout(connectWS, 1500);
  };
}

document.addEventListener('visibilitychange', () => {
  if (document.hidden) return;
  if (!studioWs || studioWs.readyState === WebSocket.CLOSED) connectWS();
  else if (studioWs.readyState === WebSocket.OPEN) sendStudioPing(3000);
});

window.addEventListener('beforeunload', () => stopBrowserAudioCapture());
initCustomSelects();
updateSpotPaceBtn();
init();
</script>
</body>
</html>
"##;

pub const OVERLAY_HTML: &str = include_str!("overlay.html");

pub const AUDIENCE_HTML: &str = include_str!("audience.html");

pub const ROOMS_HTML: &str = include_str!("rooms.html");
