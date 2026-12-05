pub const STUDIO_HTML: &str = r##"<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>AuraVoice — Phiên Dịch Trực Tiếp</title>
<style>
  :root {
    --bg: #0b0d12;
    --surface: #12151e;
    --surface-2: #181c27;
    --border: rgba(255, 255, 255, 0.08);
    --border-strong: rgba(255, 255, 255, 0.14);
    --text: #f3f5f8;
    --text-2: #a2aab8;
    --muted: #6f7889;
    --accent: #f97316;
    --accent-hover: #ea580c;
    --emerald: #34d399;
    --danger: #ef4444;
    --gold: #fde047;
  }
  body.light {
    --bg: #f3f4fc;
    --surface: #ffffff;
    --surface-2: #f6f7fd;
    --border: #e8eaf2;
    --border-strong: #d5d9ea;
    --text: #1f2329;
    --text-2: #4e5969;
    --muted: #86909c;
    --accent: #615ced;
    --accent-hover: #5046e5;
    --emerald: #059669;
    --gold: #d97706;
  }
  body.light header { background: rgba(255, 255, 255, 0.94); }
  body.light .logo { background: linear-gradient(135deg, #615ced, #7b61ff); }
  body.light .btn-primary {
    background: linear-gradient(135deg, #615ced, #7357f5);
    box-shadow: 0 6px 16px rgba(97, 92, 237, 0.24);
  }
  body.light .btn-primary:hover { background: linear-gradient(135deg, #5046e5, #615ced); }
  body.light .btn-primary.live { background: var(--danger); box-shadow: 0 6px 16px rgba(239, 68, 68, 0.22); }
  body.light .card { box-shadow: 0 2px 12px rgba(31, 35, 41, 0.04); }
  body.light .spotlight {
    background: #ffffff;
    box-shadow: 0 4px 20px rgba(31, 35, 41, 0.05);
  }
  body.light .spot-mt { color: var(--text); }
  body.light .spotlight.live { border-color: rgba(97, 92, 237, 0.48); }
  body.light .spotlight.live .spot-status,
  body.light .spot-live-tag { color: var(--accent); }
  body.light .term-pill {
    color: var(--emerald);
    background: rgba(5, 150, 105, 0.09);
    border-color: rgba(5, 150, 105, 0.28);
  }
  body.light .qr-center img { border: 1px solid var(--border); }
  body.light .modal-backdrop { background: rgba(31, 35, 41, 0.36); }
  * { box-sizing: border-box; margin: 0; padding: 0; }
  html, body { max-width: 100%; overflow-x: hidden; }
  body {
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Inter", system-ui, sans-serif;
    background: var(--bg);
    color: var(--text);
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    -webkit-font-smoothing: antialiased;
    text-rendering: optimizeLegibility;
  }

  /* Single-row calm top bar */
  header {
    height: 58px;
    padding: 0 22px;
    border-bottom: 1px solid var(--border);
    background: rgba(11, 13, 18, 0.92);
    backdrop-filter: blur(14px);
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 11px;
    min-width: 0;
  }
  .logo {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    background: linear-gradient(135deg, #f97316, #fb923c);
    display: grid;
    place-items: center;
    font-weight: 800;
    font-size: 14px;
    color: #fff;
    flex-shrink: 0;
  }
  .brand-text { display: flex; align-items: baseline; gap: 9px; min-width: 0; }
  .brand h1 { font-size: 16px; font-weight: 700; letter-spacing: -0.02em; }
  .brand span { font-size: 12px; color: var(--muted); white-space: nowrap; }

  .nav-actions { display: flex; align-items: center; gap: 8px; flex-wrap: nowrap; }
  .nav-btn {
    height: 34px;
    padding: 0 12px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 13px;
    font-weight: 500;
    text-decoration: none;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    cursor: pointer;
    white-space: nowrap;
    transition: border-color .15s, background .15s;
  }
  .nav-btn:hover { border-color: var(--border-strong); background: var(--surface-2); }
  .nav-badge {
    font-size: 11px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 999px;
    background: rgba(52, 211, 153, 0.16);
    color: var(--emerald);
    font-variant-numeric: tabular-nums;
  }
  .nav-badge.empty { display: none; }

  /* Three-column Tongyi Tingwu workspace on desktop */
  main {
    width: 100%;
    max-width: 1480px;
    margin: 0 auto;
    padding: 18px 22px 28px;
    display: grid;
    grid-template-columns: 280px minmax(0, 1fr) 336px;
    gap: 18px;
    flex: 1;
    align-items: start;
  }
  .mode-pill {
    font-size: 11.5px;
    font-weight: 700;
    padding: 4px 10px;
    border-radius: 999px;
    background: rgba(5, 150, 105, 0.12);
    color: var(--emerald);
    border: 1px solid rgba(5, 150, 105, 0.28);
    white-space: nowrap;
  }
  .mode-pill.cloud {
    background: rgba(97, 92, 237, 0.12);
    color: var(--accent);
    border-color: rgba(97, 92, 237, 0.28);
  }
  .summary-rail {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
    position: sticky;
    top: 76px;
  }
  .mobile-sum-tab { display: none; }
  @media (max-width: 1180px) {
    main { grid-template-columns: 280px minmax(0, 1fr); }
    .summary-rail { display: none; position: static; }
    .mobile-sum-tab { display: inline-flex; }
    body.narrow-sum .summary-rail { display: flex; grid-column: 2; }
    body.narrow-sum .workspace { display: none; }
  }
  @media (max-width: 900px) {
    main { grid-template-columns: 1fr; padding: 14px; }
    .brand span, .mode-pill { display: none; }
    body.narrow-sum .summary-rail { grid-column: 1; }
  }

  .sidebar { display: flex; flex-direction: column; gap: 16px; min-width: 0; }
  .workspace { display: flex; flex-direction: column; gap: 16px; min-width: 0; }

  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 16px;
    min-width: 0;
  }
  .card-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
    margin-bottom: 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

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
    height: 38px;
    padding: 0 11px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    font-size: 13px;
    outline: none;
    transition: border-color .15s;
  }
  select:focus, input:focus { border-color: var(--accent); }

  /* Language pair with clean swap button */
  .lang-pair {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    gap: 6px;
    align-items: end;
    margin-top: 12px;
  }
  .lang-pair label { margin-top: 0; }
  .swap-btn {
    height: 38px;
    width: 34px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text-2);
    font-size: 15px;
    cursor: pointer;
    display: grid;
    place-items: center;
    transition: color .15s, border-color .15s;
  }
  .swap-btn:hover { color: var(--text); border-color: var(--border-strong); }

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

  /* Subtle audio meter */
  .vu-wrap {
    margin-top: 12px;
    height: 5px;
    border-radius: 999px;
    background: var(--surface-2);
    overflow: hidden;
  }
  .vu-bar {
    height: 100%;
    width: 0%;
    border-radius: 999px;
    background: linear-gradient(90deg, #34d399, #f97316);
    transition: width 70ms linear;
  }
  .cap-hint {
    margin-top: 8px;
    font-size: 12px;
    color: var(--muted);
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 18px;
  }
  .live-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--muted);
    flex-shrink: 0;
  }
  .live-dot.on { background: #22c55e; box-shadow: 0 0 8px rgba(34, 197, 94, 0.7); }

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
    cursor: pointer;
    padding: 2px 4px;
  }
  .link-reset:hover { color: var(--text); }

  /* HERO LIVE TRANSLATION CARD */
  .spotlight {
    background: linear-gradient(180deg, rgba(24, 28, 39, 0.96), rgba(18, 21, 30, 0.96));
    border: 1px solid var(--border-strong);
    border-radius: 16px;
    padding: 22px 24px;
    min-height: 200px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    transition: border-color .25s ease;
  }
  .spotlight.live { border-color: rgba(249, 115, 22, 0.45); }
  .spotlight.polished { border-color: rgba(52, 211, 153, 0.4); }
  .spot-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-bottom: 14px;
  }
  .spot-status {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }
  .spotlight.live .spot-status { color: #fb923c; }
  .spotlight.polished .spot-status { color: var(--emerald); }
  .spot-pair { font-size: 12px; color: var(--muted); }

  .spot-src {
    font-size: 16px;
    color: var(--text-2);
    line-height: 1.5;
    min-height: 24px;
  }
  .spot-divider { height: 1px; background: var(--border); margin: 11px 0; }
  .spot-mt {
    font-size: 27px;
    font-weight: 700;
    color: #ffffff;
    line-height: 1.38;
    letter-spacing: -0.018em;
    margin-top: 0;
    min-height: 38px;
  }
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
    font-size: 11px;
    font-weight: 500;
    padding: 3px 9px;
    border-radius: 999px;
    background: rgba(52, 211, 153, 0.12);
    color: #6ee7b7;
    border: 1px solid rgba(52, 211, 153, 0.25);
  }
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
    color: #fb923c;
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
    padding: 4px 10px;
    border-radius: 999px;
    cursor: pointer;
    transition: border-color .15s, background .15s, color .15s;
  }
  .filter-pill.active {
    border-color: var(--accent);
    background: rgba(97, 92, 237, 0.14);
    color: var(--text);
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
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: rgba(97, 92, 237, 0.14);
    color: var(--accent);
    font-size: 10.5px;
    font-weight: 800;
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
  }
  .h-marks { display: inline-flex; align-items: center; gap: 5px; flex-shrink: 0; }
  .mark-btn {
    border: 1px solid var(--border);
    background: transparent;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 999px;
    cursor: pointer;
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
    background: rgba(97, 92, 237, 0.14);
    color: var(--accent);
  }
  .h-src { font-size: 13.5px; color: var(--text-2); line-height: 1.6; }
  .h-divider { height: 1px; background: var(--border); margin: 9px 0; }
  .h-mt { font-size: 17px; font-weight: 600; color: var(--text); line-height: 1.58; margin-top: 0; }

  /* ZERO-TOKEN QUICK SUMMARY VIEW (TINGWU RIGHT AI DOCK) */
  .sum-view { display: flex; flex-direction: column; gap: 12px; max-height: calc(100vh - 170px); overflow-y: auto; padding-right: 2px; }
  .sum-badge-free {
    font-size: 11px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 999px;
    background: rgba(5, 150, 105, 0.12);
    color: var(--emerald);
  }
  .sum-section {
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 13px 15px;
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
  .sum-meta { font-size: 11.5px; color: var(--muted); font-weight: 500; }
  .sum-chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .sum-chip {
    font-size: 11.5px;
    font-weight: 600;
    padding: 3px 9px;
    border-radius: 999px;
    background: rgba(97, 92, 237, 0.12);
    color: var(--accent);
    border: 1px solid rgba(97, 92, 237, 0.28);
  }
  .sum-card {
    padding: 9px 0;
    border-top: 1px solid var(--border);
    font-size: 13px;
    line-height: 1.56;
  }
  .sum-card:first-of-type { border-top: none; padding-top: 2px; }
  .sum-card-head { font-size: 11px; color: var(--muted); margin-bottom: 3px; font-variant-numeric: tabular-nums; }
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
    max-width: 560px;
    max-height: 88vh;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--border-strong);
    border-radius: 16px;
    padding: 20px 22px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.6);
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
    <div class="logo">AV</div>
    <div class="brand-text">
      <h1>AuraVoice</h1>
      <span>Phiên dịch hội nghị kiểu Tingwu</span>
    </div>
    <span id="mode-pill" class="mode-pill">✦ 100% Ngoại tuyến · 0đ</span>
  </div>
  <nav class="nav-actions">
    <a class="nav-btn" href="/overlay" target="_blank">Màn hình chiếu</a>
    <a class="nav-btn" href="/audience" target="_blank">Trang khán giả</a>
    <button id="btn-studio-theme" class="nav-btn" onclick="toggleStudioTheme()" title="Chuyển giao diện sáng / tối">Nền tối</button>
    <button class="nav-btn" onclick="openModal('terms-modal')">
      <span>Thuật ngữ</span>
      <span id="nav-term-count" class="nav-badge empty">0</span>
    </button>
    <button class="nav-btn" onclick="openModal('settings-modal')">Cài đặt</button>
  </nav>
</header>

<main>
  <!-- LEFT CONTROL RAIL: ONLY ESSENTIAL EVERYDAY CONTROLS -->
  <aside class="sidebar">
    <section class="card">
      <div class="card-title">
        <span>Điều khiển phiên dịch</span>
      </div>

      <label for="sel-dev">Nguồn âm thanh</label>
      <select id="sel-dev"></select>

      <div class="lang-pair">
        <div>
          <label for="sel-src">Ngôn ngữ nói</label>
          <select id="sel-src"></select>
        </div>
        <button class="swap-btn" onclick="swapLanguages()" title="Đảo chiều ngôn ngữ">⇄</button>
        <div>
          <label for="sel-tgt">Dịch sang</label>
          <select id="sel-tgt"></select>
        </div>
      </div>

      <button id="btn-toggle" class="btn btn-primary" onclick="toggleCapture()">Bắt đầu dịch</button>

      <div class="vu-wrap"><div id="vu-bar" class="vu-bar"></div></div>
      <div class="cap-hint">
        <span id="live-dot" class="live-dot"></span>
        <span id="cap-status">Sẵn sàng</span>
      </div>
    </section>

    <section class="card">
      <div class="card-title">
        <span>Mã QR khán giả</span>
        <span id="qr-total" style="color:var(--emerald);font-weight:600;">0 đang tham gia</span>
      </div>
      <div class="qr-center">
        <a id="qr-url" href="/audience" target="_blank" title="Mở trang khán giả">
          <img src="/api/qr.svg" alt="Mã QR khán giả" />
        </a>
      </div>
    </section>

    <section class="card">
      <div class="card-title">
        <span>Chi phí API phiên này</span>
        <button class="link-reset" onclick="resetUsage()" title="Đặt lại bộ đếm chi phí">Đặt lại</button>
      </div>
      <div class="usage-grid">
        <div class="usage-kpi">
          <div class="usage-kpi-lbl">Chi phí ước tính</div>
          <div id="u-usd" class="usage-kpi-val cost">$0.0000</div>
          <div id="u-vnd" class="usage-kpi-sub">~0 đ</div>
        </div>
        <div class="usage-kpi">
          <div class="usage-kpi-lbl">Token đang đốt</div>
          <div id="u-tok" class="usage-kpi-val">0</div>
          <div id="u-chars" class="usage-kpi-sub">0 ký tự dịch</div>
        </div>
      </div>
      <div class="usage-rows">
        <div class="usage-row"><span>Nghe giọng nói</span><strong id="u-stt">00:00 · $0.0000</strong></div>
        <div class="usage-row"><span>Dịch trực tiếp</span><strong id="u-tr">0 lượt · $0.0000</strong></div>
        <div class="usage-row"><span>Chuẩn hóa AI</span><strong id="u-ai">Miễn phí trên máy</strong></div>
      </div>
    </section>
  </aside>

  <!-- RIGHT MAIN CANVAS: ONLY LIVE TRANSLATION + CLEAN TRANSCRIPT -->
  <section class="workspace">
    <div id="spotlight" class="spotlight">
      <div>
        <div class="spot-head">
          <span id="spot-state" class="spot-status">Sẵn sàng phiên dịch</span>
          <span id="spot-pair" class="spot-pair">Tiếng Việt → Tiếng Anh</span>
        </div>
        <div id="spot-src" class="spot-src">Chọn nguồn âm thanh bên trái rồi bấm "Bắt đầu dịch" để phiên dịch trực tiếp.</div>
        <div class="spot-divider"></div>
        <div id="spot-mt" class="spot-mt"></div>
        <div id="spot-terms" class="term-row"></div>
      </div>
      <div id="spot-live" class="spot-live">
        <div class="spot-live-tag"><span class="pulse-dot" style="margin:0"></span> Đang nghe câu tiếp theo</div>
        <div id="spot-live-src" class="spot-live-src"></div>
        <div id="spot-live-mt" class="spot-live-mt"></div>
      </div>
    </div>

    <section class="card">
      <div class="hist-bar">
        <div class="tab-strip" role="tablist" aria-label="Chế độ xem phiên dịch">
          <button id="tab-transcript" class="tab-btn active" onclick="setHistTab('transcript')">Bản dịch (<span id="hist-count">0</span>)</button>
          <button id="tab-summary" class="tab-btn mobile-sum-tab" onclick="setHistTab('summary')">✦ Tóm tắt AI</button>
        </div>
        <div class="hist-actions">
          <a class="btn btn-ghost" href="/api/export?format=md" download>Xuất biên bản</a>
          <a class="btn btn-ghost" href="/api/export?format=srt" download>Xuất phụ đề</a>
          <a class="btn btn-ghost" href="/api/export?format=csv" download>Xuất Excel</a>
          <button class="btn btn-ghost" onclick="clearAll()">Xóa</button>
        </div>
      </div>
      <div id="filter-row" class="filter-row">
        <button id="flt-all" class="filter-pill active" onclick="setHistFilter('all')">Tất cả (<span id="cnt-all">0</span>)</button>
        <button id="flt-key" class="filter-pill" onclick="setHistFilter('key')">★ Ý chính (<span id="cnt-key">0</span>)</button>
        <button id="flt-q" class="filter-pill" onclick="setHistFilter('q')">? Câu hỏi (<span id="cnt-q">0</span>)</button>
      </div>
      <div id="hist-list" class="hist-list"></div>
    </section>
  </section>

  <!-- RIGHT AI WORKSPACE RAIL (TINGWU STYLE LIVE SUMMARY) -->
  <aside id="summary-rail" class="summary-rail">
    <section class="card">
      <div class="card-title" style="margin-bottom:10px;">
        <span>✦ Tóm tắt nhanh AI</span>
        <div style="display:flex;align-items:center;gap:6px;">
          <span class="sum-badge-free">0đ Offline</span>
          <button class="btn btn-ghost mobile-sum-tab" style="height:24px;padding:0 8px;font-size:11px;" onclick="setHistTab('transcript')">Quay lại</button>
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
      <h3>Thuật ngữ chuyên ngành</h3>
      <button class="btn btn-ghost" onclick="closeModal('terms-modal')">Đóng</button>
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
        <button class="btn btn-ghost" style="height:38px;" onclick="addCustomTerm()">Thêm</button>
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
      <h3>Cài đặt phiên dịch</h3>
      <button class="btn btn-ghost" onclick="closeModal('settings-modal')">Đóng</button>
    </div>

    <label for="sel-asr" style="margin-top:0;">Chế độ nhận dạng giọng nói</label>
    <select id="sel-asr">
      <option value="zipformer-vi">Ngoại tuyến Tiếng Việt 2-Pass (70,000h — 0đ, Khuyên dùng)</option>
      <option value="zipformer-vi-30m">Ngoại tuyến Tiếng Việt 30M (Siêu nhẹ — 0đ)</option>
      <option value="whisper-turbo">Ngoại tuyến 99 ngôn ngữ (Whisper — 0đ)</option>
      <option value="zipformer-multi">Ngoại tuyến 8 ngôn ngữ (0đ)</option>
      <option value="moonshine-en">Ngoại tuyến Tiếng Anh (0đ)</option>
      <option value="moonshine-ja">Ngoại tuyến Tiếng Nhật (0đ)</option>
      <option value="moonshine-ko">Ngoại tuyến Tiếng Hàn (0đ)</option>
      <option value="google-cloud-stt">Trực tuyến nhanh (Google — Có phí API)</option>
      <option value="soniox-cloud">Trực tuyến đa ngôn ngữ (Soniox — Có phí API)</option>
    </select>

    <label for="sel-mt">Chế độ dịch</label>
    <select id="sel-mt">
      <option value="offline-metal">Ngoại tuyến Thông minh — Hy-MT2 + Lào GemmaX2 (0đ, Khuyên dùng)</option>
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
        <summary>Tùy chọn nâng cao (Khóa Gemini & Thông tin hệ thống)</summary>
        <label for="inp-gemini-key">Khóa API Gemini (tùy chọn mở rộng thêm từ vựng)</label>
        <div style="display:flex;gap:8px;">
          <input id="inp-gemini-key" type="password" placeholder="Để trống để dùng chế độ chuẩn hóa cục bộ miễn phí" />
          <button class="btn btn-ghost" style="height:38px;white-space:nowrap;" onclick="saveGeminiKey()">Lưu</button>
        </div>
        <div id="gemini-status" style="font-size:11px;color:var(--muted);margin-top:6px;">Đang dùng chế độ chuẩn hóa miễn phí trên máy</div>
        <div class="sys-grid">
          <div class="sys-cell">Khởi động<strong id="m-cold">...</strong></div>
          <div class="sys-cell">Bộ nhớ sử dụng<strong id="m-rss">...</strong></div>
          <div class="sys-cell">Dung lượng app<strong id="m-bin">...</strong></div>
          <div class="sys-cell">Bộ xử lý AI<strong id="m-metal">...</strong></div>
        </div>
      </details>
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
let studioLight = localStorage.getItem('auravoice_studio_theme_v2') !== 'dark';
let activeHistTab = 'transcript';
let histFilter = 'all';
const histItems = [];
const esc = (s) => String(s || '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

function applyStudioTheme() {
  document.body.classList.toggle('light', studioLight);
  const btn = document.getElementById('btn-studio-theme');
  if (btn) btn.textContent = studioLight ? 'Nền tối' : 'Nền sáng';
}
function toggleStudioTheme() {
  studioLight = !studioLight;
  localStorage.setItem('auravoice_studio_theme_v2', studioLight ? 'light' : 'dark');
  applyStudioTheme();
}
function updateModePill() {
  const pill = document.getElementById('mode-pill');
  const asr = document.getElementById('sel-asr') ? document.getElementById('sel-asr').value : 'zipformer-vi';
  const mt = document.getElementById('sel-mt') ? document.getElementById('sel-mt').value : 'offline-metal';
  if (!pill) return;
  const isAllOffline = (asr !== 'google-cloud-stt' && asr !== 'soniox-cloud') && mt === 'offline-metal';
  pill.classList.toggle('cloud', !isAllOffline);
  pill.textContent = isAllOffline ? '✦ 100% Ngoại tuyến · 0đ' : '● Chế độ Cloud API';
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
function closeModal(id) { document.getElementById(id).classList.remove('open'); }
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { closeModal('terms-modal'); closeModal('settings-modal'); }
});

function langName(code) {
  if (code === 'auto') return 'Tự nhận diện';
  const f = langList.find(l => l.code === code);
  return f ? f.label_vi : code;
}
function updatePairLabel() {
  document.getElementById('spot-pair').textContent =
    `${langName(document.getElementById('sel-src').value)} → ${langName(document.getElementById('sel-tgt').value)}`;
}

function swapLanguages() {
  const srcEl = document.getElementById('sel-src');
  const tgtEl = document.getElementById('sel-tgt');
  if (srcEl.value === 'auto') return;
  const tmp = srcEl.value;
  srcEl.value = tgtEl.value;
  tgtEl.value = tmp;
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
    ? terms.map(([s, t]) => `<span class="term-pill">${esc(s)} → ${esc(t)}</span>`).join('')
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
  document.getElementById('u-usd').textContent = '$' + Number(u.total_usd || 0).toFixed(4);
  document.getElementById('u-vnd').textContent = '~' + Number(u.total_vnd || 0).toLocaleString('vi-VN') + ' đ';
  document.getElementById('u-tok').textContent = Number(u.total_tokens || 0).toLocaleString('vi-VN');
  document.getElementById('u-chars').textContent = Number(u.translate_chars || 0).toLocaleString('vi-VN') + ' ký tự dịch';
  document.getElementById('u-stt').textContent = `${fmtDur(u.stt_seconds)} · $${Number(u.stt_usd || 0).toFixed(4)}`;
  document.getElementById('u-tr').textContent = `${Number(u.translate_calls || 0)} lượt · $${Number(u.translate_usd || 0).toFixed(4)}`;
  const gemTok = Number(u.gemini_tokens || 0);
  const metalTok = Number(u.local_metal_tokens || 0);
  if (gemTok > 0) {
    document.getElementById('u-ai').textContent = `${gemTok.toLocaleString('vi-VN')} tok · $${Number(u.gemini_usd || 0).toFixed(4)}`;
  } else if (metalTok > 0) {
    document.getElementById('u-ai').textContent = `${metalTok.toLocaleString('vi-VN')} tok (0đ máy)`;
  } else {
    document.getElementById('u-ai').textContent = 'Miễn phí trên máy';
  }
}

async function resetUsage() {
  const r = await fetch('/api/usage/reset', { method: 'POST' }).then(x => x.json());
  if (r.usage) renderUsage(r.usage);
}

function isQuestionItem(it) {
  if (getMark(it.id).q) return true;
  const txt = ((it.refined_source || it.source_text || '') + ' ' + (it.translation || '')).trim();
  if (!txt) return false;
  if (/[?？]$/.test(txt) || /[?？]/.test(it.source_text || '') || /[?？]/.test(it.translation || '')) return true;
  return /\b(tại sao|vì sao|như thế nào|làm sao|bao nhiêu|khi nào|có phải|liệu|how|why|what|when|where|which|could we|should we|can we)\b/i.test(txt);
}

function buildSummaryData() {
  const dom = (lastBrain && lastBrain.detected_domain)
    ? String(lastBrain.detected_domain).replace(/\s*\(0% Slide\)\.{0,3}/gi, '')
    : 'Chưa xác định chuyên ngành';
  const brainTerms = lastBrain
    ? [...(lastBrain.custom_terms || []), ...(lastBrain.auto_terms || [])].map(([s, t]) => `${s} → ${t}`)
    : [];
  const stopWords = new Set(['của','và','các','những','trong','cho','với','như','này','khi','một','được','để','là','từ','trên','theo','về','đã','sẽ','thì','rằng','the','and','for','that','this','with','from','are','was','were','into','have','has','not','but','can','will','you','they','our','their']);
  const freq = new Map();
  for (const it of histItems) {
    const words = String(it.translation || '').toLowerCase().replace(/[^\p{L}\p{N}\s-]/gu, ' ').split(/\s+/);
    for (const w of words) {
      if (w.length < 4 || stopWords.has(w) || /^\d+$/.test(w)) continue;
      freq.set(w, (freq.get(w) || 0) + 1);
    }
  }
  const topWords = [...freq.entries()]
    .filter(([, c]) => c >= 2)
    .sort((a, b) => b[1] - a[1])
    .slice(0, 8)
    .map(([w]) => w);
  const keywords = [...new Set([...brainTerms, ...topWords])].slice(0, 14);
  const keyItems = histItems.filter(it => getMark(it.id).key);
  const qItems = histItems.filter(it => isQuestionItem(it));

  const termLower = brainTerms.map(x => x.split(' → ')[0].toLowerCase());
  const chapters = [];
  for (let i = 0; i < histItems.length; i += 5) {
    const slice = histItems.slice(i, i + 5);
    let best = slice[0], bestScore = -1;
    for (const it of slice) {
      const text = (it.refined_source || it.source_text || '') + ' ' + (it.translation || '');
      let sc = Math.min(text.length, 260) / 40;
      if (getMark(it.id).key) sc += 25;
      if (/\d/.test(text)) sc += 3;
      if (it.is_refined && it.refine_changed) sc += 4;
      for (const tl of termLower) {
        if (tl && text.toLowerCase().includes(tl)) sc += 5;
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
  return { dom, keywords, keyItems, qItems, chapters };
}

function buildSummaryMarkdown() {
  const { dom, keywords, keyItems, qItems, chapters } = buildSummaryData();
  const lines = [
    '# Tóm tắt nhanh hội nghị (AuraVoice-RS)',
    `- Tổng số câu: ${histItems.length}`,
    `- Lĩnh vực: ${dom}`,
    '',
  ];
  if (keywords.length) {
    lines.push('## Từ khóa & Thuật ngữ', keywords.map(k => `- ${k}`).join('\n'), '');
  }
  if (keyItems.length) {
    lines.push('## Ý chính đã đánh dấu (★)', ...keyItems.map(it => `- [${it.timestamp || ''}] ${it.translation} _(Gốc: ${it.refined_source || it.source_text})_`), '');
  }
  if (qItems.length) {
    lines.push('## Câu hỏi nổi bật (?)', ...qItems.map(it => `- [${it.timestamp || ''}] ${it.translation} _(Gốc: ${it.refined_source || it.source_text})_`), '');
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
      if (btn) { btn.textContent = 'Đã chép ✓'; setTimeout(() => { btn.textContent = 'Sao chép tóm tắt'; }, 1600); }
    }).catch(() => {});
  }
}

function downloadSummaryMd() {
  const blob = new Blob([buildSummaryMarkdown()], { type: 'text/markdown;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = 'auravoice-tom-tat-nhanh.md';
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function renderSummary() {
  const box = document.getElementById('sum-view');
  if (!box) return;
  if (!histItems.length) {
    box.innerHTML = '<div class="hist-empty">Chưa có dữ liệu phiên dịch.<br>Khi cuộc họp bắt đầu, bảng tóm tắt ý chính, từ khóa và câu hỏi sẽ tự động tổng hợp miễn phí ($0 token) tại đây.</div>';
    return;
  }
  const { dom, keywords, keyItems, qItems, chapters } = buildSummaryData();
  const chipsHtml = keywords.length
    ? `<div class="sum-chips">${keywords.map(k => `<span class="sum-chip">${esc(k)}</span>`).join('')}</div>`
    : '<div class="sum-empty">Từ khóa chuyên ngành sẽ tự nổi lên khi có nhiều câu hơn.</div>';
  const keyHtml = keyItems.length
    ? keyItems.map(it => `<div class="sum-card"><div class="sum-card-head">★ ${esc(it.timestamp || '')}</div><div class="sum-card-src">${esc(it.refined_source || it.source_text)}</div><div class="sum-card-mt">${esc(it.translation)}</div></div>`).join('')
    : '<div class="sum-empty">Bấm nút <b>★ Ý chính</b> trên bất kỳ câu nào ở tab Bản dịch để ghim vào đây.</div>';
  const qHtml = qItems.length
    ? qItems.slice(-8).map(it => `<div class="sum-card"><div class="sum-card-head">? ${esc(it.timestamp || '')}</div><div class="sum-card-src">${esc(it.refined_source || it.source_text)}</div><div class="sum-card-mt">${esc(it.translation)}</div></div>`).join('')
    : '<div class="sum-empty">Chưa phát hiện câu hỏi nào.</div>';
  const chapHtml = chapters.map(c => `
    <div class="sum-card">
      <div class="sum-card-head">Phần ${c.idx} · ${esc(c.range)} (${c.count} câu)</div>
      <div class="sum-card-src">${esc(c.pick.refined_source || c.pick.source_text)}</div>
      <div class="sum-card-mt">${esc(c.pick.translation)}</div>
    </div>`).join('');

  box.innerHTML = `
    <div class="sum-section">
      <div class="sum-title">
        <span>Tổng quan & Từ khóa chuyên ngành</span>
        <span class="sum-meta">${histItems.length} câu · ${esc(dom)} · $0 AI</span>
      </div>
      ${chipsHtml}
      <div class="sum-actions" style="margin-top:11px;">
        <button id="btn-copy-sum" class="btn btn-ghost" onclick="copySummaryMd()">Sao chép tóm tắt</button>
        <button class="btn btn-ghost" onclick="downloadSummaryMd()">Tải tóm tắt (.md)</button>
      </div>
    </div>
    <div class="sum-section">
      <div class="sum-title"><span>★ Ý chính đã đánh dấu</span><span class="sum-meta">${keyItems.length}</span></div>
      ${keyHtml}
    </div>
    <div class="sum-section">
      <div class="sum-title"><span>? Câu hỏi nổi bật</span><span class="sum-meta">${qItems.length}</span></div>
      ${qHtml}
    </div>
    <div class="sum-section">
      <div class="sum-title"><span>Tóm lược theo từng mốc thời gian</span><span class="sum-meta">${chapters.length} phần</span></div>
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
        ? `<div class="term-row" style="margin-top:8px;">${it.applied_terms.map(t => `<span class="term-pill">${esc(t)}</span>`).join('')}</div>`
        : '';
      return `
        <div class="${cls}">
          <div class="h-top">
            <span class="h-top-left">
              <span class="h-avatar">D</span>
              <span class="h-speaker">Diễn giả</span>
              <span>${esc(it.timestamp || '')} · ${esc(langName(it.source_lang))} → ${esc(langName(it.target_lang))}</span>
              ${upgraded ? '<span class="h-badge">✦ Chuẩn hóa thuật ngữ</span>' : ''}
            </span>
            <span class="h-marks">
              <button class="mark-btn ${mk.key ? 'on-key' : ''}" onclick="toggleMark('${esc(it.id)}', 'key')" title="Đánh dấu ý chính">★ Ý chính</button>
              <button class="mark-btn ${mk.q ? 'on-q' : ''}" onclick="toggleMark('${esc(it.id)}', 'q')" title="Đánh dấu câu hỏi">? Câu hỏi</button>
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

function updateToggleUi() {
  const btn = document.getElementById('btn-toggle');
  const dot = document.getElementById('live-dot');
  btn.textContent = isRunning ? 'Dừng lại' : 'Bắt đầu dịch';
  btn.classList.toggle('live', isRunning);
  dot.classList.toggle('on', isRunning);
}

async function init() {
  applyStudioTheme();
  const [health, devs, langs] = await Promise.all([
    fetch('/api/health').then(r => r.json()),
    fetch('/api/devices').then(r => r.json()),
    fetch('/api/languages').then(r => r.json()),
  ]);
  langList = langs.languages || [];

  document.getElementById('m-cold').textContent = `${health.cold_start_ms} ms`;
  document.getElementById('m-bin').textContent = `${health.binary_size_mb} MB`;
  document.getElementById('m-rss').textContent = `${Math.round(health.rss_mb)} MB`;
  document.getElementById('m-metal').textContent = health.metal_mt_loaded ? 'Sẵn sàng' : 'Chờ kích hoạt';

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

  const selDev = document.getElementById('sel-dev');
  selDev.innerHTML = (devs.devices || []).map(d =>
    `<option value="${d.index}">${esc(cleanDeviceName(d.name))}</option>`
  ).join('');

  const selSrc = document.getElementById('sel-src');
  const selTgt = document.getElementById('sel-tgt');
  selSrc.innerHTML = `<option value="auto">Tự nhận diện</option>` + langList.map(l =>
    `<option value="${l.code}">${esc(l.label_vi)}</option>`).join('');
  selTgt.innerHTML = langList.map(l =>
    `<option value="${l.code}">${esc(l.label_vi)}</option>`).join('');

  if (health.settings) {
    selSrc.value = health.settings.source_lang || 'vie_Latn';
    selTgt.value = health.settings.target_lang || 'eng_Latn';
    document.getElementById('sel-asr').value = health.settings.asr_model || 'zipformer-vi';
    document.getElementById('sel-mt').value = health.settings.mt_mode || 'offline-metal';
    document.getElementById('chk-p2').checked = health.settings.pass2_scientific !== false;
    document.getElementById('chk-led').checked = health.settings.refine_update_led !== false;
    isRunning = !!health.settings.running;
    updateToggleUi();
    document.getElementById('cap-status').textContent = isRunning ? 'Đang nghe và dịch trực tiếp' : 'Sẵn sàng';
  }
  updatePairLabel();
  updateModePill();

  if (health.has_gemini_key) {
    document.getElementById('gemini-status').textContent = 'Đang dùng Gemini mở rộng từ vựng';
  }

  for (const e of (health.history || [])) histItems.push(e);
  paintHistory();
  if (histItems.length) {
    const last = histItems[histItems.length - 1];
    lastSpotId = last.id;
    document.getElementById('spot-state').textContent = (last.is_refined && last.refine_changed)
      ? '✦ Đã chuẩn hóa thuật ngữ' : '✓ Đã dịch';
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
  await fetch('/api/settings', {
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

async function toggleCapture() {
  const btn = document.getElementById('btn-toggle');
  btn.disabled = true;
  try {
    if (!isRunning) {
      const devVal = document.getElementById('sel-dev').value;
      document.getElementById('cap-status').textContent = 'Đang kết nối nguồn âm thanh...';
      const r = await fetch('/api/start', {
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
        document.getElementById('cap-status').textContent = r.error || 'Không thể bật thu âm';
        return;
      }
      isRunning = true;
      document.getElementById('cap-status').textContent = 'Đang nghe và dịch trực tiếp';
    } else {
      await fetch('/api/stop', { method: 'POST' });
      isRunning = false;
      document.getElementById('vu-bar').style.width = '0%';
      document.getElementById('cap-status').textContent = 'Đã dừng';
    }
    updateToggleUi();
  } finally {
    btn.disabled = false;
  }
}

function fillTestLang(src, tgt, text) {
  document.getElementById('sel-src').value = src;
  document.getElementById('sel-tgt').value = tgt;
  document.getElementById('txt-test').value = text;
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
    await fetch('/api/translate', {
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
    await fetch('/api/demo_scientific', { method: 'POST' });
  } finally {
    btn.disabled = false;
  }
}

async function addCustomTerm() {
  const s = document.getElementById('inp-term-src').value.trim();
  const t = document.getElementById('inp-term-tgt').value.trim();
  if (!s || !t) return;
  const r = await fetch('/api/brain/term', {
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
  const r = await fetch('/api/brain/reset', { method: 'POST' }).then(x => x.json());
  if (r.brain) renderBrain(r.brain);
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

function clearSpotLive() {
  const live = document.getElementById('spot-live');
  if (!live) return;
  live.classList.remove('show');
  document.getElementById('spot-live-src').innerHTML = '';
  document.getElementById('spot-live-mt').innerHTML = '';
}

async function clearAll() {
  await fetch('/api/history/clear', { method: 'POST' });
  histItems.length = 0;
  entryMarks = {};
  saveMarks();
  paintHistory();
  clearSpotLive();
  const sp = document.getElementById('spotlight');
  sp.classList.remove('live', 'polished');
  document.getElementById('spot-state').textContent = 'Sẵn sàng phiên dịch';
  document.getElementById('spot-src').textContent = 'Chọn nguồn âm thanh bên trái rồi bấm "Bắt đầu dịch" để phiên dịch trực tiếp.';
  document.getElementById('spot-mt').textContent = '';
  document.getElementById('spot-terms').innerHTML = '';
}

function connectWS() {
  const proto = location.protocol === 'https:' ? 'wss' : 'ws';
  const ws = new WebSocket(`${proto}://${location.host}/ws/studio`);
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.type === 'rms') {
      const pct = Math.min(100, Math.round(msg.rms * 380));
      document.getElementById('vu-bar').style.width = pct + '%';
    } else if (msg.type === 'audience_stats') {
      renderAudienceStats(msg.total || 0, msg.counts || {});
    } else if (msg.type === 'usage' && msg.usage) {
      renderUsage(msg.usage);
    } else if (msg.type === 'brain' && msg.brain) {
      renderBrain(msg.brain);
    } else if (msg.type === 'cleared') {
      histItems.length = 0;
      entryMarks = {};
      saveMarks();
      paintHistory();
      clearSpotLive();
      if (msg.brain) renderBrain(msg.brain);
    } else if (msg.type === 'status' && msg.settings) {
      updateModePill();
      isRunning = !!msg.settings.running;
      updateToggleUi();
      document.getElementById('cap-status').textContent = isRunning ? 'Đang nghe và dịch trực tiếp' : 'Sẵn sàng';
      if (!isRunning) {
        clearSpotLive();
        const sp = document.getElementById('spotlight');
        sp.classList.remove('live');
        if (!histItems.length) {
          sp.classList.remove('polished');
          document.getElementById('spot-state').textContent = 'Sẵn sàng phiên dịch';
          document.getElementById('spot-src').textContent = 'Chọn nguồn âm thanh bên trái rồi bấm "Bắt đầu dịch" để phiên dịch trực tiếp.';
          document.getElementById('spot-mt').textContent = '';
          document.getElementById('spot-terms').innerHTML = '';
        } else {
          document.getElementById('spot-state').textContent = 'Đã dừng phiên dịch';
        }
      }
    } else if (msg.type === 'asr_partial') {
      const sp = document.getElementById('spotlight');
      sp.classList.add('live');
      if (!histItems.length) {
        sp.classList.remove('polished');
        document.getElementById('spot-state').textContent = '● Đang nghe...';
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
      lastSpotId = msg.id;
      const sp = document.getElementById('spotlight');
      sp.classList.add('live');
      sp.classList.remove('polished');
      document.getElementById('spot-live').classList.add('show');
      document.getElementById('spot-live-src').textContent = msg.source_text || '';
      if (histItems.length > 0) {
        document.getElementById('spot-live-mt').innerHTML = '<span class="txt-tentative">Đang dịch...</span><span class="pulse-dot"></span>';
      } else {
        document.getElementById('spot-state').textContent = '● Đang dịch...';
        document.getElementById('spot-src').textContent = msg.source_text;
        document.getElementById('spot-terms').innerHTML = '';
        const mt = document.getElementById('spot-mt');
        mt.innerHTML = '<span class="txt-tentative">Đang dịch...</span><span class="pulse-dot"></span>';
        mt.classList.add('streaming');
      }
    } else if (msg.type === 'mt_stream') {
      const sp = document.getElementById('spotlight');
      sp.classList.add('live');
      if (!histItems.length) {
        sp.classList.remove('polished');
        document.getElementById('spot-state').textContent = '● Đang dịch trực tiếp';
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
      lastSpotId = e.id;
      clearSpotLive();
      const sp = document.getElementById('spotlight');
      sp.classList.remove('live', 'polished');
      document.getElementById('spot-state').textContent = '✓ Câu mới nhất';
      document.getElementById('spot-src').textContent = e.source_text;
      document.getElementById('spot-terms').innerHTML = '';
      const mt = document.getElementById('spot-mt');
      mt.textContent = e.translation;
      mt.classList.remove('streaming');
      histItems.push(e);
      if (histItems.length > 60) histItems.shift();
      paintHistory();
    } else if (msg.type === 'refined') {
      const e = msg.entry;
      if (msg.brain) renderBrain(msg.brain);
      document.getElementById('m-metal').textContent = 'Sẵn sàng';
      const idx = histItems.findIndex(x => x.id === e.id);
      if (idx >= 0) histItems[idx] = e;
      paintHistory();
      if (e.id === lastSpotId && e.refine_changed) {
        const sp = document.getElementById('spotlight');
        sp.classList.remove('live');
        sp.classList.add('polished');
        document.getElementById('spot-state').textContent = '✦ Đã chuẩn hóa thuật ngữ';
        document.getElementById('spot-src').textContent = e.refined_source || e.source_text;
        document.getElementById('spot-mt').textContent = e.translation;
        const pills = (e.applied_terms || []).map(t => `<span class="term-pill">${esc(t)}</span>`);
        document.getElementById('spot-terms').innerHTML = pills.join('');
      }
    }
  };
  ws.onclose = () => setTimeout(connectWS, 1500);
}

init();
</script>
</body>
</html>
"##;

pub const OVERLAY_HTML: &str = include_str!("overlay.html");

pub const AUDIENCE_HTML: &str = include_str!("audience.html");
