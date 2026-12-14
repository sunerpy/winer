// winer 统计: reads the server's own /api and draws admin.html's dashboard from it. Every value is
// set as text, never as markup. The one write is the deletion by a full install id.
"use strict";

const CSRF = document.querySelector('meta[name="csrf-token"]').content;
const NS = "http://www.w3.org/2000/svg";
const fmt = (n) => Number(n).toLocaleString("en-US");
const pad = (n) => String(n).padStart(2, "0");
const $ = (id) => document.getElementById(id);

const REASONS = {
  rate_ip: ["超出频率", "429"],
  clock: ["时间戳过期", "401"],
  signature: ["签名不符", "401"],
  schema: ["格式不符", "400"],
  replay: ["重复请求（重放）", "409"],
  too_large: ["请求体过大", "413"],
  client_ip: ["缺少客户端地址", "400"],
  not_proxied: ["未经 Caddy", "403"],
  quarantined: ["隔离的版本", "不存"],
  device_rate: ["单台设备频率", "丢弃"],
  new_device_limit: ["新设备超限", "记为可疑"],
};
const LANGS = { "zh-CN": "简体中文", "zh-TW": "繁體中文", en: "English", other: "其他" };
const BUILDS = {
  26200: "Win11 25H2",
  26100: "Win11 24H2",
  22631: "Win11 23H2",
  22621: "Win11 22H2",
  22000: "Win11 21H2",
  19045: "Win10 22H2",
  19044: "Win10 21H2",
};

/** Beijing time of a unix second. */
function beijing(ts) {
  const d = new Date((ts + 8 * 3600) * 1000);
  return {
    day: `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}`,
    clock: `${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}`,
  };
}
let today = "";
function when(ts) {
  const b = beijing(ts);
  return b.day === today ? `今天 ${b.clock}` : `${b.day} ${b.clock}`;
}
function osName(os) {
  const build = Number(String(os).split(".")[2]);
  return BUILDS[build] || os;
}

async function api(path, init) {
  const response = await fetch(path, { credentials: "same-origin", ...init });
  if (response.status === 401) {
    location.href = "/login";
    throw new Error("signed out");
  }
  return response;
}
const json = async (path) => (await api(path)).json();

function el(tag, attrs, parent) {
  const node = document.createElementNS(NS, tag);
  for (const key in attrs) node.setAttribute(key, attrs[key]);
  if (parent) parent.appendChild(node);
  return node;
}
function label(svg, x, y, text, cls, anchor) {
  const node = el("text", { x, y, "text-anchor": anchor || "start" }, svg);
  if (cls) node.setAttribute("class", cls);
  node.textContent = text;
}
function niceMax(max) {
  if (max <= 4) return 4;
  const step = 10 ** Math.floor(Math.log10(max));
  return Math.ceil(max / step) * step;
}
function clear(node) {
  while (node.firstChild) node.removeChild(node.firstChild);
}
function empty(svg, text) {
  clear(svg);
  label(svg, +svg.viewBox.baseVal.width / 2, +svg.viewBox.baseVal.height / 2, text, null, "middle");
}

function lineChart(svg, points, { xlabel, xtick, end }) {
  clear(svg);
  if (points.length < 2) return empty(svg, "还没有数据");
  const W = +svg.viewBox.baseVal.width,
    H = +svg.viewBox.baseVal.height;
  const L = 44,
    R = 72,
    T = 12,
    B = 24;
  const max = niceMax(Math.max(...points.map((p) => p.v)));
  const x = (i) => L + (i / (points.length - 1)) * (W - L - R);
  const y = (v) => T + (1 - v / max) * (H - T - B);
  for (let k = 0; k <= 4; k++) {
    const v = (max / 4) * k;
    el("line", { x1: L, x2: W - R, y1: y(v), y2: y(v), class: k === 0 ? "base" : "grid" }, svg);
    label(svg, L - 8, y(v) + 3.5, fmt(Math.round(v)), null, "end");
  }
  points.forEach((p, i) => {
    if (xtick(p, i)) label(svg, x(i), H - 6, xlabel(p), null, "middle");
  });
  const d = points
    .map((p, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(p.v).toFixed(1)}`)
    .join(" ");
  el("path", { d: `${d} L${x(points.length - 1)} ${y(0)} L${x(0)} ${y(0)} Z`, class: "area" }, svg);
  el("path", { d, class: "line" }, svg);
  const last = points.length - 1;
  el("circle", { cx: x(last), cy: y(points[last].v), r: 4, class: "dot" }, svg);
  label(svg, x(last) + 8, y(points[last].v) + 4, end, "val");
  points.forEach((p, i) => {
    const hit = el(
      "rect",
      { x: x(i) - 3, y: T, width: 6, height: H - T - B, fill: "transparent" },
      svg,
    );
    const title = el("title", {}, hit);
    title.textContent = `${p.tip} · ${fmt(p.v)} 台`;
  });
}

function barChart(svg, points) {
  clear(svg);
  if (points.length === 0) return empty(svg, "还没有数据");
  const W = 600,
    H = 200,
    L = 44,
    R = 16,
    T = 16,
    B = 24;
  const max = niceMax(Math.max(...points.map((p) => p.v)));
  const y = (v) => T + (1 - v / max) * (H - T - B);
  for (let k = 0; k <= 4; k++) {
    const v = (max / 4) * k;
    el("line", { x1: L, x2: W - R, y1: y(v), y2: y(v), class: k === 0 ? "base" : "grid" }, svg);
    label(svg, L - 8, y(v) + 3.5, fmt(Math.round(v)), null, "end");
  }
  const band = (W - L - R) / points.length,
    bw = Math.max(2, Math.min(12, band - 4));
  const step = Math.max(1, Math.round(points.length / 5));
  points.forEach((p, i) => {
    const cx = L + band * (i + 0.5);
    const bar = el(
      "rect",
      {
        x: cx - bw / 2,
        y: y(p.v),
        width: bw,
        height: y(0) - y(p.v),
        rx: 2,
        class: i === points.length - 1 ? "bar dim" : "bar",
      },
      svg,
    );
    const title = el("title", {}, bar);
    title.textContent = `${p.tip} · ${fmt(p.v)} 台`;
    if (i % step === 0 || i === points.length - 1)
      label(svg, cx, H - 6, i === points.length - 1 ? "今天" : p.label, null, "middle");
  });
}

function ranked(box, rows, total, opts = {}) {
  clear(box);
  if (rows.length === 0) {
    const none = document.createElement("span");
    none.className = "empty";
    none.textContent = "还没有数据";
    box.appendChild(none);
    return;
  }
  const max = Math.max(...rows.map((r) => r.n));
  for (const row of rows) {
    const name = document.createElement("span");
    name.className = "n";
    name.textContent = row.name;
    if (row.tag) {
      const tag = document.createElement("small");
      tag.textContent = row.tag;
      name.appendChild(tag);
    }
    const track = document.createElement("span");
    track.className = "track";
    const bar = document.createElement("i");
    bar.style.width = `${(row.n / max) * 100}%`;
    track.appendChild(bar);
    track.title = `${row.name}：${fmt(row.n)}`;
    const value = document.createElement("span");
    value.className = "v";
    if (opts.count) value.textContent = fmt(row.n);
    else {
      value.textContent = `${total ? ((row.n / total) * 100).toFixed(1) : "0.0"}%`;
      const small = document.createElement("small");
      small.textContent = fmt(row.n);
      value.appendChild(small);
    }
    box.append(name, track, value);
  }
}

function kv(box, pairs) {
  clear(box);
  for (const [k, v] of pairs) {
    const dt = document.createElement("dt");
    dt.textContent = k;
    const dd = document.createElement("dd");
    dd.textContent = v;
    box.append(dt, dd);
  }
}

function setText(id, text) {
  $(id).textContent = text;
}

function fillSelect(select, values, labelOf) {
  const current = select.value;
  while (select.options.length > 1) select.remove(1);
  for (const value of values) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = labelOf ? labelOf(value) : value;
    select.appendChild(option);
  }
  select.value = values.includes(current) ? current : "";
}

// ---- 现在 ----

async function loadSummary() {
  const { summary: s, quarantined, today: day } = await json("/api/summary");
  today = day;
  setText("updated", `${day} ${beijing(s.now).clock}`);
  setText("k-reg", fmt(s.registered));
  setText("k-online", fmt(s.online));
  setText(
    "k-peak",
    s.peakToday
      ? `今天峰值 ${fmt(s.peakToday.online)}（${beijing(s.peakToday.ts).clock}）`
      : "今天还没有采样",
  );
  setText("k-dau", fmt(s.dau));
  const change = s.dauWeekAgo ? Math.round(((s.dau - s.dauWeekAgo) / s.dauWeekAgo) * 100) : null;
  setText(
    "k-dau-sub",
    change === null ? "上周同一天没有数据" : `${change >= 0 ? "+" : ""}${change}% 比上周同一天`,
  );
  setText("k-wau", fmt(s.wau));
  setText("k-mau", fmt(s.mau));
  setText("k-new", fmt(s.newToday));
  setText("k-new-sub", `昨天 ${fmt(s.newYesterday)}`);
  setText("online-n", `共 ${fmt(s.online)} 台`);
  const without = s.online - s.onlineWithClient;
  setText("with-client", fmt(s.onlineWithClient));
  setText("without-client", fmt(without));
  const bar = $("segbar");
  clear(bar);
  bar.setAttribute(
    "aria-label",
    `在线设备中 ${s.onlineWithClient} 台连着客户端，${without} 台只开着 winer`,
  );
  if (s.online > 0) {
    for (const [cls, n] of [
      ["a", s.onlineWithClient],
      ["b", without],
    ]) {
      if (!n) continue;
      const part = document.createElement("div");
      part.className = cls;
      part.style.flex = String(n);
      part.textContent = `${Math.round((n / s.online) * 100)}%`;
      bar.appendChild(part);
    }
  }
  ranked(
    $("d-reject"),
    s.rejects.map((r) => ({
      name: (REASONS[r.key] || [r.key])[0],
      tag: (REASONS[r.key] || [])[1],
      n: r.n,
    })),
    0,
    { count: true },
  );
  const st = s.storage;
  kv($("storage"), [
    ["数据库", `${(st.dbBytes / 1048576).toFixed(1)} MB · WAL`],
    ["devices 表", `${fmt(st.devices)} 行`],
    [
      "上次清理",
      st.lastDaily ? `${when(st.lastDaily)} · 删除 ${fmt(st.lastDeleted)} 台` : "还没运行过",
    ],
    ["下次清理", "每天 03:00"],
    ["备份", st.backups ? `${st.backups} 份 · 最新 ${st.newestBackup}` : "还没有"],
    ["隔离的版本", quarantined.length ? quarantined.join("、") : "无"],
    ["被记为可疑的设备", `${fmt(s.suspect)} 台（新设备超限）`],
  ]);
}

async function loadOnline() {
  const samples = await json("/api/online?hours=24");
  const points = samples.map((s) => {
    const b = beijing(s.ts);
    return {
      v: s.online,
      tip: `${b.day === today ? "今天" : "昨天"} ${b.clock}`,
      clock: b.clock,
      m: s.ts % 10800,
    };
  });
  lineChart($("c-online"), points, {
    xtick: (p) => p.m === 0,
    xlabel: (p) => p.clock,
    end: points.length ? `现在 ${fmt(points[points.length - 1].v)}` : "",
  });
  const table = $("t-online");
  clear(table);
  const head = document.createElement("tr");
  for (const name of ["时刻", "在线", "连着客户端"]) {
    const th = document.createElement("th");
    th.textContent = name;
    head.appendChild(th);
  }
  table.appendChild(head);
  for (const s of samples.filter((s) => s.ts % 3600 === 0)) {
    const tr = document.createElement("tr");
    for (const text of [when(s.ts), fmt(s.online), fmt(s.withClient)]) {
      const td = document.createElement("td");
      td.className = "m";
      td.textContent = text;
      tr.appendChild(td);
    }
    table.appendChild(tr);
  }
}

// ---- 趋势与分布 ----

const trend = { days: 30, version: "", os: "" };

function trendQuery(extra) {
  const q = new URLSearchParams({
    days: String(trend.days),
    version: trend.version,
    os: trend.os,
    ...extra,
  });
  return q.toString();
}

async function loadTrends() {
  const [series, versions, oses, regions, langs, allVersions, allOs] = await Promise.all([
    json(`/api/daily?${trendQuery({})}`),
    json(`/api/dist?${trendQuery({ by: "version" })}`),
    json(`/api/dist?${trendQuery({ by: "os" })}`),
    json(`/api/dist?${trendQuery({ by: "region" })}`),
    json(`/api/dist?${new URLSearchParams({ days: "30", by: "lang" })}`),
    json(`/api/dist?${new URLSearchParams({ days: "90", by: "version" })}`),
    json(`/api/dist?${new URLSearchParams({ days: "90", by: "os" })}`),
  ]);
  const days = series.map((d) => ({ v: d.dau, label: d.day.slice(5), tip: d.day }));
  lineChart($("c-dau"), days, {
    xtick: (p, i) => i % Math.max(1, Math.round(days.length / 5)) === 0 && i < days.length - 2,
    xlabel: (p) => p.label,
    end: days.length ? `今天 ${fmt(days[days.length - 1].v)}` : "",
  });
  barChart(
    $("c-new"),
    series.map((d) => ({ v: d.newDevices, label: d.day.slice(5), tip: d.day })),
  );
  const first = series.length ? series[0].day.slice(5) : "";
  setText("dist-hint", `分布按 ${first} 至今天出现过的 ${fmt(versions.total)} 台设备计算`);
  ranked(
    $("d-version"),
    versions.rows.map((r) => ({ name: r.key, n: r.n })),
    versions.total,
  );
  ranked(
    $("d-os"),
    oses.rows.map((r) => ({ name: osName(r.key), tag: r.key.split(".")[2], n: r.n })),
    oses.total,
  );
  ranked(
    $("d-region"),
    regions.rows.map((r) => ({ name: r.key || "未知", n: r.n })),
    regions.total,
  );
  ranked(
    $("d-lang"),
    langs.rows.map((r) => ({ name: LANGS[r.key] || r.key, n: r.n })),
    langs.total,
  );
  fillSelect(
    $("f-version"),
    allVersions.rows.map((r) => r.key),
  );
  fillSelect(
    $("f-os"),
    allOs.rows.map((r) => r.key),
    (os) => `${osName(os)}（${os}）`,
  );
  fillSelect(
    $("q-version"),
    allVersions.rows.map((r) => r.key),
  );
  fillSelect(
    $("q-os"),
    allOs.rows.map((r) => r.key),
    (os) => `${osName(os)}（${os}）`,
  );
  const regionsAll = await json(`/api/dist?${new URLSearchParams({ days: "180", by: "region" })}`);
  fillSelect($("q-region"), regionsAll.rows.map((r) => r.key).filter(Boolean));
}

// ---- 设备 ----

const list = { prefix: "", status: "", version: "", os: "", region: "", since: "", page: 1 };

function listQuery(withPage) {
  const q = new URLSearchParams();
  for (const key of ["prefix", "status", "version", "os", "region", "since"])
    if (list[key]) q.set(key, list[key]);
  if (withPage) q.set("page", String(list.page));
  return q.toString();
}

function statusCell(row) {
  const st = document.createElement("span");
  st.className = "st";
  if (row.suspect) {
    const badge = document.createElement("span");
    badge.className = "badge warning";
    badge.textContent = "可疑";
    st.append(badge, "写入时同一 IP 的新设备超限");
    return st;
  }
  const lamp = document.createElement("span");
  if (row.online) {
    lamp.className = "lamp ok";
    st.append(lamp, row.client ? "在线 · 连着客户端" : "在线");
    if (beijing(row.firstSeen).day === today) {
      const badge = document.createElement("span");
      badge.className = "badge info";
      badge.textContent = "今天新增";
      st.append(badge);
    }
  } else {
    lamp.className = "lamp off";
    st.append(
      lamp,
      row.lastEvent === "stop" ? `已退出 · ${when(row.lastSeen)}` : `离线 · ${when(row.lastSeen)}`,
    );
  }
  return st;
}

async function loadDevices() {
  const query = listQuery(true);
  $("csv").href = `/api/devices.csv?${listQuery(false)}`;
  const response = await api(`/api/devices?${query}`);
  if (!response.ok) {
    setText("devices-range", "筛选条件不对：安装 ID 前缀只能是 8 位以内的十六进制数字");
    return;
  }
  const page = await response.json();
  const body = $("devices");
  clear(body);
  for (const row of page.rows) {
    const tr = document.createElement("tr");
    const cells = [
      [row.id, true],
      [row.version, true],
      [osName(row.os), false],
      [row.region || "未知", false],
      [LANGS[row.lang] || row.lang, false],
      [beijing(row.firstSeen).day, true],
      [when(row.lastSeen), true],
      [fmt(row.beats), true],
    ];
    for (const [text, mono] of cells) {
      const td = document.createElement("td");
      td.textContent = text;
      if (mono) td.className = "m";
      tr.appendChild(td);
    }
    const td = document.createElement("td");
    td.appendChild(statusCell(row));
    tr.appendChild(td);
    body.appendChild(tr);
  }
  const from = page.total ? (page.page - 1) * page.pageSize + 1 : 0;
  const to = Math.min(page.total, page.page * page.pageSize);
  setText(
    "devices-range",
    `第 ${fmt(from)}–${fmt(to)} 台 · 共 ${fmt(page.total)} 台 · 按最近一次排序`,
  );
  const pages = Math.max(1, Math.ceil(page.total / page.pageSize));
  const pager = $("pager");
  clear(pager);
  const button = (text, target, disabled, current) => {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = text;
    b.disabled = disabled;
    if (current) b.setAttribute("aria-current", "page");
    b.addEventListener("click", () => {
      list.page = target;
      void loadDevices();
    });
    pager.appendChild(b);
  };
  button("‹", page.page - 1, page.page <= 1, false);
  const shown = new Set([1, pages, page.page - 1, page.page, page.page + 1]);
  let last = 0;
  for (const n of [...shown].filter((n) => n >= 1 && n <= pages).sort((a, b) => a - b)) {
    if (n - last > 1) {
      const gap = document.createElement("span");
      gap.textContent = "…";
      pager.appendChild(gap);
    }
    button(String(n), n, false, n === page.page);
    last = n;
  }
  button("›", page.page + 1, page.page >= pages, false);
}

// ---- Wiring ----

function segmented(box, attr, onPick) {
  box.addEventListener("click", (event) => {
    const target = event.target.closest("button");
    if (!target) return;
    for (const b of box.querySelectorAll("button"))
      b.setAttribute("aria-pressed", String(b === target));
    onPick(target.dataset[attr]);
  });
}

async function loadAll() {
  await loadSummary();
  await Promise.all([loadOnline(), loadTrends(), loadDevices()]);
}

document.addEventListener("DOMContentLoaded", () => {
  segmented($("range"), "days", (days) => {
    trend.days = Number(days);
    void loadTrends();
  });
  $("f-version").addEventListener("change", (e) => {
    trend.version = e.target.value;
    void loadTrends();
  });
  $("f-os").addEventListener("change", (e) => {
    trend.os = e.target.value;
    void loadTrends();
  });
  segmented($("q-status"), "status", (status) => {
    list.status = status;
    list.page = 1;
    void loadDevices();
  });
  for (const [id, key] of [
    ["q-version", "version"],
    ["q-os", "os"],
    ["q-region", "region"],
    ["q-since", "since"],
  ]) {
    $(id).addEventListener("change", (e) => {
      list[key] = e.target.value;
      list.page = 1;
      void loadDevices();
    });
  }
  let typing;
  $("q-prefix").addEventListener("input", (e) => {
    clearTimeout(typing);
    typing = setTimeout(() => {
      list.prefix = e.target.value.trim().toLowerCase();
      list.page = 1;
      void loadDevices();
    }, 250);
  });
  $("refresh").addEventListener("click", () => void loadAll());
  $("logout").addEventListener("click", async () => {
    await fetch("/logout", {
      method: "POST",
      credentials: "same-origin",
      headers: { "X-CSRF-Token": CSRF },
    });
    location.href = "/login";
  });
  $("delete").addEventListener("submit", async (event) => {
    event.preventDefault();
    const id = $("delete-id").value.trim().toLowerCase();
    if (!/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id)) {
      setText("delete-status", "这不是一个完整的安装 ID（36 位，带连字符）");
      return;
    }
    if (!confirm(`删除安装 ID ${id} 的全部记录？删除后无法恢复。`)) return;
    const response = await api(`/api/devices/${id}/delete`, {
      method: "POST",
      headers: { "X-CSRF-Token": CSRF },
    });
    setText(
      "delete-status",
      response.status === 204
        ? "已删除。"
        : response.status === 404
          ? "没有这台设备的记录（可能已经过期删除）。"
          : `没有删除（HTTP ${response.status}）。`,
    );
    if (response.status === 204) {
      $("delete-id").value = "";
      void loadAll();
    }
  });
  void loadAll();
});
